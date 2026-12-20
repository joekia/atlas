//! Signing in, staying signed in from one run to the next, and signing out: against a pretend Navidrome and a
//! pretend keychain.

// The Navidrome client is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

mod common;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use audio_probe::account::{self, Ask, Start, Tries, Vault, Who};
use common::*;

const USER: &str = "joey";
const PASSWORD: &str = "open-sesame-42";

/// A keychain that is a list in memory. It can be told to fail.
#[derive(Default)]
struct Pretend {
    held: Mutex<HashMap<String, String>>,
    /// Refuses to read, with this reason.
    cannot_read: Option<&'static str>,
    /// Refuses to keep, with this reason.
    cannot_keep: Option<&'static str>,
    /// Refuses to remove, with this reason.
    cannot_forget: Option<&'static str>,
}

impl Pretend {
    fn holding(account: &str, password: &str) -> Pretend {
        let pretend = Pretend::default();
        pretend.held.lock().unwrap().insert(account.to_string(), password.to_string());
        pretend
    }

    fn all(&self) -> Vec<(String, String)> {
        let mut all: Vec<_> = self.held.lock().unwrap().iter().map(|(account, password)| (account.clone(), password.clone())).collect();
        all.sort();
        all
    }
}

impl Vault for Pretend {
    fn password(&self, account: &str) -> Result<Option<String>, String> {
        match self.cannot_read {
            Some(why) => Err(why.to_string()),
            None => Ok(self.held.lock().unwrap().get(account).cloned()),
        }
    }

    fn keep(&self, account: &str, password: &str) -> Result<(), String> {
        match self.cannot_keep {
            Some(why) => Err(why.to_string()),
            None => {
                self.held.lock().unwrap().insert(account.to_string(), password.to_string());
                Ok(())
            }
        }
    }

    fn forget(&self, account: &str) -> Result<(), String> {
        match self.cannot_forget {
            Some(why) => Err(why.to_string()),
            None => {
                self.held.lock().unwrap().remove(account);
                Ok(())
            }
        }
    }
}

/// A folder of its own for one test's settings file, under the system's folder for passing files.
fn settings() -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let folder = std::env::temp_dir().join(format!("atlas-account-test-{}-{}", std::process::id(), NEXT.fetch_add(1, Relaxed)));
    let _ = std::fs::remove_dir_all(&folder);
    folder.join("deeper").join("sign-in.json")
}

/// A Navidrome that accepts one password and refuses any other, the way the real one checks the token.
fn navidrome() -> FakeNavidrome {
    FakeNavidrome::start(|call| {
        let right = call.param("s").is_some_and(|salt| call.param("t") == Some(audio_probe::subsonic::token(PASSWORD, salt).as_str()));
        if right && call.param("u") == Some(USER) { Reply::ok("") } else { Reply::refused(40, "Wrong username or password") }
    })
}

fn no_shell(_: &str) -> Option<String> {
    None
}

fn asked(start: Start) -> Ask {
    match start {
        Start::Ask(ask) => ask,
        Start::SignedIn(_, who) => panic!("signed in as {who:?}"),
    }
}

fn signed_in(start: Start) -> Who {
    match start {
        Start::SignedIn(_, who) => who,
        Start::Ask(ask) => panic!("not signed in: {ask:?}"),
    }
}

#[test]
fn a_first_run_asks_with_nothing_filled_in() {
    let ask = asked(account::start(&no_shell, &settings(), &Pretend::default(), "Atlas"));
    assert_eq!(ask, Ask { address: String::new(), user: String::new(), why: None, can_retry: false });
}

#[test]
fn a_sign_in_that_navidrome_accepts_is_kept_and_the_next_run_needs_no_typing() {
    let (navidrome, file, vault) = (navidrome(), settings(), Pretend::default());
    let (server, who) = account::sign_in(&format!("  {}/ ", navidrome.base), " joey ", PASSWORD, &file, &vault, "Atlas", &Tries::default()).unwrap();
    assert_eq!(who, Who { address: navidrome.base.clone(), user: USER.into(), server: "navidrome 0.65.0".into(), from_shell: false, note: None });
    assert_eq!((server.address(), server.user()), (navidrome.base.as_str(), USER));
    // The password is in the keychain, under a name made of the user and the address, and nowhere else.
    assert_eq!(vault.all(), [(format!("joey@{}", navidrome.base), PASSWORD.to_string())]);
    let written = std::fs::read_to_string(&file).unwrap();
    assert!(written.contains(&navidrome.base) && written.contains("joey"));
    assert!(!written.contains(PASSWORD), "the password must not be in the settings file");
    assert!(!file.with_extension("new").exists(), "the file written beside is moved into place, not left");
    // Navidrome was asked as the app, not as the audio test.
    assert!(navidrome.calls().iter().all(|call| call.path == "/rest/ping" && call.param("c") == Some("Atlas")));

    // The next run: nothing typed.
    let before = navidrome.calls().len();
    let who = signed_in(account::start(&no_shell, &file, &vault, "Atlas"));
    assert_eq!(who, Who { address: navidrome.base.clone(), user: USER.into(), server: "navidrome 0.65.0".into(), from_shell: false, note: None });
    assert_eq!(navidrome.calls().len(), before + 1, "the saved sign-in is checked with Navidrome once");
}

#[test]
fn a_sign_in_that_navidrome_refuses_is_not_kept() {
    let (navidrome, file, vault) = (navidrome(), settings(), Pretend::default());
    let why = account::sign_in(&navidrome.base, USER, "wrong", &file, &vault, "Atlas", &Tries::default()).err().unwrap();
    assert_eq!(why, "Navidrome refused that user name and password.");
    assert!(vault.all().is_empty() && !file.exists());
    // Nothing typed is not sent at all.
    let before = navidrome.calls().len();
    for (address, user, password, said) in [
        ("", USER, PASSWORD, "Type Navidrome's address."),
        ("   ", USER, PASSWORD, "Type Navidrome's address."),
        (navidrome.base.as_str(), "  ", PASSWORD, "Type the user name and the password."),
        (navidrome.base.as_str(), USER, "", "Type the user name and the password."),
    ] {
        assert_eq!(account::sign_in(address, user, password, &file, &vault, "Atlas", &Tries::default()).err().unwrap(), said);
    }
    // An address that would send the sign-in in the clear is refused before any call.
    assert_eq!(
        account::sign_in("http://music.example.net", USER, PASSWORD, &file, &vault, "Atlas", &Tries::default()).err().unwrap(),
        "The address must start with https://, so the sign-in can't be read on the way."
    );
    assert_eq!(navidrome.calls().len(), before);
    assert!(vault.all().is_empty() && !file.exists());
}

#[test]
fn a_server_that_cannot_be_reached_or_is_not_navidrome_is_said_in_a_sentence() {
    let (file, vault) = (settings(), Pretend::default());
    let port = {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap().port()
    };
    let why = account::sign_in(&format!("http://127.0.0.1:{port}"), USER, PASSWORD, &file, &vault, "Atlas", &Tries::default()).err().unwrap();
    assert!(why.starts_with("Couldn't reach Navidrome: ") && why.ends_with('.'), "{why}");
    let web_page = FakeNavidrome::start(|_| Reply::page(200, "text/html", b"<h1>Welcome</h1>"));
    let why = account::sign_in(&web_page.base, USER, PASSWORD, &file, &vault, "Atlas", &Tries::default()).err().unwrap();
    assert_eq!(why, "Navidrome's answer wasn't what was expected: it isn't JSON. Is the address right?");
    assert!(vault.all().is_empty() && !file.exists());
}

#[test]
fn signing_out_takes_the_password_away_and_leaves_the_form_filled_in() {
    let (navidrome, file, vault) = (navidrome(), settings(), Pretend::default());
    account::sign_in(&navidrome.base, USER, PASSWORD, &file, &vault, "Atlas", &Tries::default()).unwrap();
    account::sign_out(&file, &vault).unwrap();
    assert!(vault.all().is_empty());
    let before = navidrome.calls().len();
    let ask = asked(account::start(&no_shell, &file, &vault, "Atlas"));
    assert_eq!(ask, Ask { address: navidrome.base.clone(), user: USER.into(), why: None, can_retry: false });
    assert_eq!(navidrome.calls().len(), before, "with no password there is nothing to ask Navidrome");
    // Signing out twice, or with nothing ever kept, is no error.
    account::sign_out(&file, &vault).unwrap();
    account::sign_out(&settings(), &vault).unwrap();
}

/// A Navidrome that does what the real one does from 0.64.1: after five wrong sign-ins it turns every try
/// away, the right password too, and answers it as it answers a wrong password. `open` lets it look again,
/// as the real one does when twenty seconds are over.
fn navidrome_that_turns_tries_away(open: std::sync::Arc<std::sync::atomic::AtomicBool>) -> FakeNavidrome {
    let wrong = AtomicUsize::new(0);
    FakeNavidrome::start(move |call| {
        if open.swap(false, Relaxed) {
            wrong.store(0, Relaxed);
        }
        let refused = || Reply::refused(40, "Wrong username or password");
        if wrong.load(Relaxed) >= 5 {
            return refused();
        }
        let right = call.param("s").is_some_and(|salt| call.param("t") == Some(audio_probe::subsonic::token(PASSWORD, salt).as_str()));
        if right {
            Reply::ok("")
        } else {
            wrong.fetch_add(1, Relaxed);
            refused()
        }
    })
}

/// What Joey did on Dec 11: signed out, tried a wrong password many times over, then the right one, and was
/// told it was wrong. Navidrome was turning every try away by then. The app can't see that, but it has
/// counted, and says what may be going on and what to do.
#[test]
fn after_many_wrong_tries_the_app_says_that_navidrome_may_be_turning_them_away() {
    const WAIT: &str = "Navidrome refused that. After 5 wrong tries it turns every try away for up to 20 seconds, the right password too. Wait 20 seconds, then try once.";
    let open = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let (navidrome, file, vault, tries) = (navidrome_that_turns_tries_away(open.clone()), settings(), Pretend::default(), Tries::default());
    account::sign_in(&navidrome.base, USER, PASSWORD, &file, &vault, "Atlas", &tries).unwrap();
    account::sign_out(&file, &vault).unwrap();
    // Five wrong tries are told plainly that they are wrong.
    for _ in 0..5 {
        assert_eq!(account::sign_in(&navidrome.base, USER, "nope", &file, &vault, "Atlas", &tries).err().unwrap(), "Navidrome refused that user name and password.");
    }
    // From here Navidrome turns every try away. The wrong ones and the right one are told the same, and
    // what they are told is to wait.
    for password in ["nope", "nope", PASSWORD, PASSWORD] {
        let why = account::sign_in(&navidrome.base, USER, password, &file, &vault, "Atlas", &tries).err().unwrap();
        assert_eq!(why, WAIT);
        assert!(!why.contains(PASSWORD));
    }
    assert!(vault.all().is_empty(), "a password that was refused is never kept");
    // Once Navidrome looks again, the right password signs in, and is kept.
    open.store(true, Relaxed);
    let (_, who) = account::sign_in(&navidrome.base, USER, PASSWORD, &file, &vault, "Atlas", &tries).unwrap();
    assert_eq!((who.user.as_str(), who.note), (USER, None));
    assert_eq!(vault.all(), [(format!("joey@{}", navidrome.base), PASSWORD.to_string())]);
    assert_eq!(signed_in(account::start(&no_shell, &file, &vault, "Atlas")).user, USER);
}

/// Wrong tries stand in the way only as long as Navidrome says. The app itself holds nothing back: a right
/// password that Navidrome takes signs in, however many wrong ones came before.
#[test]
fn the_app_itself_never_holds_a_right_password_back() {
    let (navidrome, file, vault, tries) = (navidrome(), settings(), Pretend::default(), Tries::default());
    for wrong in ["nope", "open-sesame-4", "open-sesame-422", " open-sesame-42", "nopeopen-sesame-42"] {
        for _ in 0..4 {
            assert!(account::sign_in(&navidrome.base, USER, wrong, &file, &vault, "Atlas", &tries).is_err(), "{wrong:?}");
        }
    }
    assert!(vault.all().is_empty());
    account::sign_in(&navidrome.base, USER, PASSWORD, &file, &vault, "Atlas", &tries).unwrap();
    assert_eq!(vault.all().len(), 1);
    // A failure that is not a refusal is not counted as a wrong try.
    let tries = Tries::default();
    let away = FakeNavidrome::start(|_| Reply::page(502, "text/html", b"Bad Gateway"));
    for _ in 0..8 {
        assert_eq!(account::sign_in(&away.base, USER, PASSWORD, &file, &vault, "Atlas", &tries).err().unwrap(), "Navidrome's address answered with HTTP 502.");
    }
}

#[test]
fn signing_in_as_someone_else_drops_the_password_kept_before() {
    let (navidrome, file, vault) = (navidrome(), settings(), Pretend::default());
    // A sign-in kept from before, for another server.
    let other = FakeNavidrome::start(|_| Reply::ok(""));
    account::sign_in(&other.base, "someone", "their-password", &file, &vault, "Atlas", &Tries::default()).unwrap();
    assert_eq!(vault.all().len(), 1);
    account::sign_in(&navidrome.base, USER, PASSWORD, &file, &vault, "Atlas", &Tries::default()).unwrap();
    assert_eq!(vault.all(), [(format!("joey@{}", navidrome.base), PASSWORD.to_string())]);
    // The same sign-in again keeps its one entry.
    account::sign_in(&navidrome.base, USER, PASSWORD, &file, &vault, "Atlas", &Tries::default()).unwrap();
    assert_eq!(vault.all().len(), 1);
    // A refused sign-in leaves the kept one as it was.
    assert!(account::sign_in(&other.base.replace("127.0.0.1", "localhost"), USER, "", &file, &vault, "Atlas", &Tries::default()).is_err());
    assert_eq!(signed_in(account::start(&no_shell, &file, &vault, "Atlas")).user, USER);
}

#[test]
fn a_saved_password_that_navidrome_no_longer_takes_asks_for_it_again() {
    let (navidrome, file) = (navidrome(), settings());
    account::sign_in(&navidrome.base, USER, PASSWORD, &file, &Pretend::default(), "Atlas", &Tries::default()).unwrap();
    let vault = Pretend::holding(&format!("joey@{}", navidrome.base), "the-old-password");
    let ask = asked(account::start(&no_shell, &file, &vault, "Atlas"));
    assert_eq!(
        ask,
        Ask { address: navidrome.base.clone(), user: USER.into(), why: Some("Navidrome no longer accepts the saved password. Type it again.".into()), can_retry: false }
    );
}

#[test]
fn a_saved_account_opens_its_local_queue_when_the_server_is_offline() {
    let address = format!("http://{}", std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap());
    let file = settings();
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, format!(r#"{{"address":"{address}","user":"joey"}}"#)).unwrap();
    let vault = Pretend::holding(&format!("joey@{address}"), PASSWORD);
    let Start::SignedIn(server, who) = account::start(&no_shell, &file, &vault, "Atlas") else { panic!("saved account did not open") };
    assert!(!server.line().up);
    assert_eq!((who.address, who.user), (address.clone(), USER.into()));
    assert_eq!((server.address(), server.user()), (address.as_str(), USER));
    assert_eq!(vault.all().len(), 1);

    // A settings file alone cannot open the queue. A new sign-in still requires a live answer.
    assert!(!asked(account::start(&no_shell, &file, &Pretend::default(), "Atlas")).can_retry);
    assert!(account::sign_in(&address, USER, PASSWORD, &file, &vault, "Atlas", &Tries::default()).is_err());
}

#[test]
fn a_stalled_server_does_not_hold_the_player_at_sign_in() {
    use std::time::{Duration, Instant};
    let slow = FakeNavidrome::start(|_| {
        std::thread::sleep(Duration::from_secs(8));
        Reply::ok("")
    });
    let file = settings();
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, format!(r#"{{"address":"{}","user":"joey"}}"#, slow.base)).unwrap();
    let vault = Pretend::holding(&format!("joey@{}", slow.base), PASSWORD);
    let started = Instant::now();
    let Start::SignedIn(server, _) = account::start(&no_shell, &file, &vault, "Atlas") else { panic!("waiting for sign-in") };
    assert!(!server.line().up);
    assert!(started.elapsed() < Duration::from_secs(6));
}

#[test]
fn a_response_from_a_broken_gateway_still_offers_retry() {
    let file = settings();
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let broken = FakeNavidrome::start(|_| Reply::page(502, "text/html", b"Bad Gateway"));
    std::fs::write(&file, format!(r#"{{"address":"{}","user":"joey"}}"#, broken.base)).unwrap();
    let vault = Pretend::holding(&format!("joey@{}", broken.base), PASSWORD);
    let ask = asked(account::start(&no_shell, &file, &vault, "Atlas"));
    assert_eq!(ask, Ask { address: broken.base.clone(), user: USER.into(), why: Some("Navidrome's address answered with HTTP 502.".into()), can_retry: true });
    assert_eq!(vault.all().len(), 1, "the password is kept for the next try");
}

#[test]
fn a_keychain_that_fails_is_said_and_never_loses_a_good_sign_in() {
    let (navidrome, file) = (navidrome(), settings());
    // It will not keep: signed in for this run, with a note, and nothing written.
    let vault = Pretend { cannot_keep: Some("the keychain is locked."), ..Pretend::default() };
    let (_, who) = account::sign_in(&navidrome.base, USER, PASSWORD, &file, &vault, "Atlas", &Tries::default()).unwrap();
    assert_eq!(who.note.as_deref(), Some("You are signed in for now. It could not be kept, so the app will ask again next time: the keychain is locked."));
    assert!(!file.exists(), "an address is not kept without its password");
    // It will not read: asked, with the reason, and the form filled in.
    account::sign_in(&navidrome.base, USER, PASSWORD, &file, &Pretend::default(), "Atlas", &Tries::default()).unwrap();
    let vault = Pretend { cannot_read: Some("the keychain is locked"), ..Pretend::default() };
    let ask = asked(account::start(&no_shell, &file, &vault, "Atlas"));
    assert_eq!(
        ask,
        Ask { address: navidrome.base.clone(), user: USER.into(), why: Some("The password could not be read from the keychain: the keychain is locked.".into()), can_retry: true }
    );
    // It will not remove: signing out says so.
    let vault = Pretend { cannot_forget: Some("the keychain is locked"), ..Pretend::default() };
    assert_eq!(account::sign_out(&file, &vault).unwrap_err(), "The password could not be taken out of the keychain: the keychain is locked.");
}

#[test]
fn a_settings_file_that_cannot_be_made_sense_of_asks_afresh() {
    let (file, vault) = (settings(), Pretend::default());
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    for broken in ["", "not json", "[1, 2]", r#"{"address":"https://music.example.net"}"#, r#"{"address":"","user":"joey"}"#, r#"{"address":5,"user":"joey"}"#] {
        std::fs::write(&file, broken).unwrap();
        let ask = asked(account::start(&no_shell, &file, &vault, "Atlas"));
        assert_eq!(
            ask,
            Ask { address: String::new(), user: String::new(), why: Some("The saved sign-in could not be read: it is not what the app wrote.".into()), can_retry: false },
            "{broken:?}"
        );
        account::sign_out(&file, &vault).unwrap();
    }
}

#[test]
fn the_three_settings_of_the_shell_win_and_nothing_is_read_or_written() {
    let (navidrome, file) = (navidrome(), settings());
    let base = navidrome.base.clone();
    let shell = move |name: &str| match name {
        "ND_URL" => Some(format!("{base}/")),
        "ND_USER" => Some(USER.to_string()),
        "ND_PASS" => Some(PASSWORD.to_string()),
        _ => None,
    };
    // A keychain that would fail if it were touched.
    let vault = Pretend { cannot_read: Some("it was read"), cannot_keep: Some("it was written"), ..Pretend::default() };
    let who = signed_in(account::start(&shell, &file, &vault, "Atlas"));
    assert_eq!(who, Who { address: navidrome.base.clone(), user: USER.into(), server: "navidrome 0.65.0".into(), from_shell: true, note: None });
    assert!(!file.exists() && vault.all().is_empty());

    // A wrong password there: asked, with what was set filled in, and the reason.
    let base = navidrome.base.clone();
    let wrong = move |name: &str| match name {
        "ND_URL" => Some(base.clone()),
        "ND_USER" => Some(USER.to_string()),
        "ND_PASS" => Some("wrong".to_string()),
        _ => None,
    };
    let ask = asked(account::start(&wrong, &file, &vault, "Atlas"));
    assert_eq!(
        ask,
        Ask {
            address: navidrome.base.clone(),
            user: USER.into(),
            why: Some("The sign-in in ND_URL, ND_USER and ND_PASS did not work: Navidrome refused that user name and password.".into()),
            can_retry: true
        }
    );
    assert!(!ask.why.unwrap().contains("wrong"));

    // Only some of the three set, or set to nothing: they are passed over, and the saved sign-in is used.
    account::sign_in(&navidrome.base, USER, PASSWORD, &file, &Pretend::default(), "Atlas", &Tries::default()).unwrap();
    let kept = Pretend::holding(&format!("joey@{}", navidrome.base), PASSWORD);
    let some = |name: &str| match name {
        "ND_URL" => Some("https://elsewhere.example.net".to_string()),
        "ND_USER" => Some("  ".to_string()),
        _ => None,
    };
    assert!(!signed_in(account::start(&some, &file, &kept, "Atlas")).from_shell);
    // All three there, and one of them only spaces: still passed over.
    let blank = |name: &str| match name {
        "ND_URL" => Some("https://elsewhere.example.net".to_string()),
        "ND_USER" => Some("someone".to_string()),
        "ND_PASS" => Some("   ".to_string()),
        _ => None,
    };
    assert!(!signed_in(account::start(&blank, &file, &kept, "Atlas")).from_shell);
}

#[test]
fn no_message_about_a_sign_in_holds_the_password() {
    let (file, vault) = (settings(), Pretend::default());
    let servers = [
        FakeNavidrome::start(|_| Reply::refused(40, "Wrong username or password")),
        FakeNavidrome::start(|_| Reply::refused(50, "not allowed")),
        FakeNavidrome::start(|_| Reply::page(500, "text/html", b"oops")),
        FakeNavidrome::start(|_| Reply::page(200, "text/html", b"hello")),
    ];
    for server in &servers {
        let why = account::sign_in(&server.base, USER, PASSWORD, &file, &vault, "Atlas", &Tries::default()).err().unwrap();
        assert!(!why.contains(PASSWORD), "{why}");
        for call in server.calls() {
            for key in ["t", "s"] {
                assert!(!why.contains(call.param(key).unwrap()), "{why}");
            }
        }
    }
}
