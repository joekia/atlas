//! Who is signed in to Navidrome, and how that is kept from one run of the app to the next.
//!
//! - The **address** and the **user name** are kept in a small file among the app's settings. Neither is a secret.
//! - The **password** is kept in the system's keychain and nowhere else. This code reaches the keychain through
//!   the `Vault` trait, so that the tests can stand a pretend one in. The real one is in the app.
//! - While building the app, the three settings the audio test uses (ND_URL, ND_USER, ND_PASS) win when all
//!   three are set: then nothing is read from the file or the keychain, and nothing is written.
//!
//! A sign-in is only kept once Navidrome has accepted it. Every failure is a sentence for the person at the
//! screen, and none of them holds the password.
//!
//! **Navidrome turns sign-ins away after several wrong ones.** From version 0.64.1 it counts the wrong
//! sign-ins for a user name from one address. After five inside twenty seconds (its settings
//! `AuthRequestLimit` and `AuthWindowLength`, as they come) it turns every try away until the twenty seconds
//! are over, the right password too, and it answers such a try exactly as it answers a wrong password. So
//! this code can't tell the two apart. It keeps its own count of refusals (`Tries`), and when Navidrome may
//! be turning tries away it says so, and says to wait.
//!
//! Nothing here knows about Tauri: it is tested on the NAS against a pretend Navidrome.

use std::fs;
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::keys::KEPT_IN;
use crate::subsonic::{Server, SubsonicError};

/// The system's keychain, as far as this code needs it. `account` names one sign-in: "joey@https://music…".
/// An error is why, in words.
pub trait Vault {
    /// The password kept for this account. None when there is none.
    fn password(&self, account: &str) -> Result<Option<String>, String>;
    fn keep(&self, account: &str, password: &str) -> Result<(), String>;
    /// Removes it. Not an error when there was none.
    fn forget(&self, account: &str) -> Result<(), String>;
}

/// Who is signed in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Who {
    /// The server's address, such as "https://music.example.ts.net".
    pub address: String,
    pub user: String,
    /// What the server says it is: "navidrome 0.65.0".
    pub server: String,
    /// True when this sign-in came from ND_URL, ND_USER and ND_PASS, not from the sign-in screen.
    pub from_shell: bool,
    /// Something that went wrong beside the sign-in itself, to tell the person: the keychain would not keep
    /// the password, say.
    pub note: Option<String>,
}

/// What to put on the sign-in screen when nobody is signed in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ask {
    /// The address and user name to fill in already. Empty when none is known.
    pub address: String,
    pub user: String,
    /// Why nobody is signed in, when there is something to say.
    pub why: Option<String>,
    /// True when a sign-in is kept and trying it again could work: the server could not be reached, say.
    pub can_retry: bool,
}

/// How a run of the app starts.
pub enum Start {
    SignedIn(Server, Who),
    Ask(Ask),
}

/// How many wrong sign-ins Navidrome takes before it turns tries away, and for how long it counts them. These
/// are Navidrome's own settings as they come. A server set up otherwise is not known about here.
const WRONG_TRIES: usize = 5;
const COUNTED_FOR: Duration = Duration::from_secs(20);

/// The refusals Navidrome gave of late, for one sign-in. Kept while the app runs.
#[derive(Default)]
pub struct Tries(Mutex<(String, Vec<Instant>)>);

impl Tries {
    /// Notes that Navidrome refused a sign-in at `now`. True when it has refused so many of late that it may
    /// have turned this one away without looking at the password.
    pub fn refused(&self, address: &str, user: &str, now: Instant) -> bool {
        // Navidrome counts by user name without regard to capitals.
        let account = account(address, &user.to_lowercase());
        let mut held = self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if held.0 != account {
            *held = (account, Vec::new());
        }
        held.1.retain(|then| now.saturating_duration_since(*then) < COUNTED_FOR);
        let may_be_turned_away = held.1.len() >= WRONG_TRIES;
        held.1.push(now);
        may_be_turned_away
    }
}

/// The name of the keychain entry for one sign-in.
fn account(address: &str, user: &str) -> String {
    format!("{user}@{address}")
}

/// Makes an address typed by a person into the one that is used: no spaces around it, no slash at its end, and
/// `https://` in front when it names no scheme.
fn tidy(address: &str) -> String {
    let address = address.trim().trim_end_matches('/');
    if address.is_empty() || address.contains("://") { address.to_string() } else { format!("https://{address}") }
}

/// Signs in and checks the sign-in with Navidrome. An error is a sentence without its full stop.
fn check(address: &str, user: &str, password: &str, client: &str) -> Result<(Server, String), SubsonicError> {
    let server = Server::new(address, user, password)?.named(client);
    let said = server_name(server.ping()?);
    Ok((server, said))
}

fn server_name(info: crate::subsonic::ServerInfo) -> String {
    [info.kind.unwrap_or_else(|| "a Subsonic server".to_string()), info.version.unwrap_or_default()].join(" ").trim().to_string()
}

/// Why a sign-in typed into the screen did not work, in words that fit the screen.
fn in_words(why: &SubsonicError) -> String {
    match why {
        SubsonicError::Setup(_) => "the address must start with https://, so the sign-in can't be read on the way".to_string(),
        SubsonicError::Refused { code: 40, .. } => "Navidrome refused that user name and password".to_string(),
        other => other.to_string(),
    }
}

/// Reads the address and user name that were kept. None when there is no such file. An error when it is there
/// and can't be made sense of.
fn kept(file: &Path) -> Result<Option<(String, String)>, String> {
    let text = match fs::read_to_string(file) {
        Ok(text) => text,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(err) => return Err(format!("the saved sign-in could not be read: {}", err.kind())),
    };
    let parsed: Value = serde_json::from_str(&text).map_err(|_| "the saved sign-in could not be read: it is not what the app wrote".to_string())?;
    let field = |name: &str| parsed.get(name).and_then(Value::as_str).map(str::to_string).filter(|value| !value.is_empty());
    match (field("address"), field("user")) {
        (Some(address), Some(user)) => Ok(Some((address, user))),
        _ => Err("the saved sign-in could not be read: it is not what the app wrote".to_string()),
    }
}

/// Writes the address and user name. The file is made beside its place and then moved there, so a run that
/// stops half way never leaves half a file.
fn keep(file: &Path, address: &str, user: &str) -> Result<(), String> {
    let wrote = || -> std::io::Result<()> {
        if let Some(folder) = file.parent() {
            fs::create_dir_all(folder)?;
        }
        let beside = file.with_extension("new");
        fs::write(&beside, format!("{}\n", json!({ "address": address, "user": user })))?;
        fs::rename(&beside, file)
    };
    wrote().map_err(|err| format!("the address and user name could not be saved: {}", err.kind()))
}

/// Works out who is signed in as the app starts. `shell` reads a setting of the shell the app was started
/// from. `file` is where the address and user name are kept. `client` is the app's name for Navidrome.
pub fn start(shell: &dyn Fn(&str) -> Option<String>, file: &Path, vault: &dyn Vault, client: &str) -> Start {
    let set = |name: &str| shell(name).filter(|value| !value.trim().is_empty());
    if let (Some(address), Some(user), Some(password)) = (set("ND_URL"), set("ND_USER"), set("ND_PASS")) {
        let address = tidy(&address);
        return match check(&address, &user, &password, client) {
            Ok((server, said)) => Start::SignedIn(server, Who { address, user, server: said, from_shell: true, note: None }),
            Err(why) => Start::Ask(Ask {
                address,
                user,
                why: Some(format!("The sign-in in ND_URL, ND_USER and ND_PASS did not work: {}.", in_words(&why))),
                can_retry: true,
            }),
        };
    }
    let (address, user) = match kept(file) {
        Ok(Some(found)) => found,
        Ok(None) => return Start::Ask(Ask { address: String::new(), user: String::new(), why: None, can_retry: false }),
        Err(why) => return Start::Ask(Ask { address: String::new(), user: String::new(), why: Some(sentence(&why)), can_retry: false }),
    };
    let ask = |why: Option<String>, can_retry: bool| Start::Ask(Ask { address: address.clone(), user: user.clone(), why, can_retry });
    let password = match vault.password(&account(&address, &user)) {
        Ok(Some(password)) => password,
        // Signed out, or never signed in from this machine.
        Ok(None) => return ask(None, false),
        Err(why) => return ask(Some(format!("The password could not be read from {KEPT_IN}: {}.", why.trim_end_matches('.'))), true),
    };
    // Only this branch has both a kept account and its password in the system keychain.
    // Use the same Server after a failed ping so its connection monitor starts out down.
    let server = match Server::new(&address, &user, &password) {
        Ok(server) => server.named(client),
        Err(why) => return ask(Some(sentence(&in_words(&why))), false),
    };
    match server.saved_ping() {
        Ok(info) => Start::SignedIn(server, Who { address, user, server: info.map(server_name).unwrap_or_default(), from_shell: false, note: None }),
        Err(SubsonicError::Refused { code: 40, .. }) => ask(Some("Navidrome no longer accepts the saved password. Type it again.".to_string()), false),
        Err(why) => ask(Some(sentence(&in_words(&why))), true),
    }
}

/// Signs in with what was typed into the screen. Navidrome is asked first: only a sign-in it accepts is kept.
/// An error is a sentence for the screen.
pub fn sign_in(address: &str, user: &str, password: &str, file: &Path, vault: &dyn Vault, client: &str, tries: &Tries) -> Result<(Server, Who), String> {
    let (address, user) = (tidy(address), user.trim().to_string());
    if address.is_empty() {
        return Err("Type Navidrome's address.".to_string());
    }
    if user.is_empty() || password.is_empty() {
        return Err("Type the user name and the password.".to_string());
    }
    let (server, said) = match check(&address, &user, password, client) {
        Ok(checked) => checked,
        Err(SubsonicError::Refused { code: 40, .. }) if tries.refused(&address, &user, Instant::now()) => {
            return Err(format!(
                "Navidrome refused that. After {WRONG_TRIES} wrong tries it turns every try away for up to {} seconds, \
                 the right password too. Wait {} seconds, then try once.",
                COUNTED_FOR.as_secs(),
                COUNTED_FOR.as_secs()
            ));
        }
        Err(why) => return Err(sentence(&in_words(&why))),
    };
    // A password kept for another sign-in before this one has no more use.
    let before = kept(file).ok().flatten().filter(|(old_address, old_user)| (old_address, old_user) != (&address, &user));
    let saved = vault.keep(&account(&address, &user), password).and_then(|()| keep(file, &address, &user));
    let note = match saved {
        Ok(()) => {
            if let Some((old_address, old_user)) = before {
                // Best effort: an old entry left behind does no harm.
                let _ = vault.forget(&account(&old_address, &old_user));
            }
            None
        }
        Err(why) => Some(format!("You are signed in for now. It could not be kept, so the app will ask again next time: {}.", why.trim_end_matches('.'))),
    };
    Ok((server, Who { address, user, server: said, from_shell: false, note }))
}

/// Signs out: the password is taken out of the keychain. The address and user name stay, to fill in the
/// sign-in screen next time. An error is a sentence for the screen.
pub fn sign_out(file: &Path, vault: &dyn Vault) -> Result<(), String> {
    match kept(file) {
        Ok(Some((address, user))) => vault
            .forget(&account(&address, &user))
            .map_err(|why| format!("The password could not be taken out of {KEPT_IN}: {}.", why.trim_end_matches('.'))),
        // Nothing kept, or nothing readable: there is no password to name.
        Ok(None) | Err(_) => Ok(()),
    }
}

/// Starts a message with a capital and ends it with a full stop, unless it already ends a sentence.
pub(crate) fn sentence(text: &str) -> String {
    let mut text = text.to_string();
    if let Some(first) = text.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    if !text.ends_with(['.', '?', '!']) {
        text.push('.');
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_is_tidied_the_way_a_person_types_it() {
        assert_eq!(tidy("music.example.ts.net"), "https://music.example.ts.net");
        assert_eq!(tidy("  https://music.example.ts.net/  "), "https://music.example.ts.net");
        assert_eq!(tidy("https://music.example.ts.net///"), "https://music.example.ts.net");
        assert_eq!(tidy("http://127.0.0.1:4533"), "http://127.0.0.1:4533");
        assert_eq!(tidy("   "), "");
    }

    #[test]
    fn a_message_is_made_one_sentence() {
        assert_eq!(sentence("couldn't reach Navidrome: no server by that name. Is Tailscale on?"), "Couldn't reach Navidrome: no server by that name. Is Tailscale on?");
        assert_eq!(sentence("Navidrome refused that user name and password"), "Navidrome refused that user name and password.");
        assert_eq!(sentence(""), ".");
    }

    #[test]
    fn a_keychain_entry_is_named_for_the_user_and_the_address() {
        assert_eq!(account("https://music.example.ts.net", "joey"), "joey@https://music.example.ts.net");
    }

    #[test]
    fn refusals_are_counted_the_way_navidrome_counts_them() {
        let (tries, start) = (Tries::default(), Instant::now());
        let at = |seconds: u64| start + Duration::from_secs(seconds);
        // Five wrong tries are each looked at. From the sixth on, Navidrome may not be looking.
        for second in 0..5 {
            assert!(!tries.refused("https://a", "joey", at(second)), "{second}");
        }
        assert!(tries.refused("https://a", "joey", at(5)));
        assert!(tries.refused("https://a", "Joey", at(6)), "capitals in the user name make no difference");
        // Twenty seconds after the last of them, it is looking again.
        assert!(!tries.refused("https://a", "joey", at(26)));
        // One short of twenty seconds after five, it may not be.
        let tries = Tries::default();
        for _ in 0..5 {
            assert!(!tries.refused("https://a", "joey", at(0)));
        }
        assert!(tries.refused("https://a", "joey", at(19)));
        assert!(!tries.refused("https://a", "joey", at(39)));
        // At twenty seconds to the tick, Navidrome looks again.
        let tries = Tries::default();
        for _ in 0..5 {
            assert!(!tries.refused("https://a", "joey", at(0)));
        }
        assert!(!tries.refused("https://a", "joey", at(20)));
        // Another user, or another server, is counted apart and starts the count again.
        let tries = Tries::default();
        for _ in 0..5 {
            assert!(!tries.refused("https://a", "joey", at(0)));
        }
        assert!(!tries.refused("https://a", "someone", at(1)));
        assert!(!tries.refused("https://b", "someone", at(1)));
    }
}
