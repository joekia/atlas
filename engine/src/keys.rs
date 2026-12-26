//! The sign-in stays kept when a new version of the app takes the old one's place.
//!
//! The Mac's keychain lets an app read what that app filed, without a question. "That app" is one exact build,
//! as long as it is not signed with a certificate that Apple sells: Apple's own source says so
//! (`partitionIdForProcess` in securityd). So every new version of ATLAS was a stranger, and the Mac asked for
//! the login password, twice: once for Navidrome's password and once for GitHub's key. "Always Allow" held
//! until the next version, and "Allow" until the next start.
//!
//! What this does about it:
//! - **The old version hands on what it knows** as the new one takes its place (`Keys::hand_on`, `take`): it
//!   takes its entries out, and the new version files them as its own. They go from one to the other through a
//!   pipe, never through a file, a setting or the words of a command.
//! - **An answer counts for good.** When the Mac did have to ask, what was read is filed again as this version's
//!   own (`Keys::password`), so that it is asked once and not at every start.
//!
//! Whatever goes wrong, the sign-in is not lost: what can't be handed on is put back, and the Mac asks as before.
//! The keychain itself is behind `Locker`, so that a pretend one can stand in for it here.

use std::collections::BTreeMap;
use std::io::{Error, Write};
use std::process::{Command, Stdio};
use std::sync::{Mutex, MutexGuard, TryLockError};
use std::time::{Duration, Instant};

use crate::account::Vault;

/// What the system calls the place where the sign-in is kept, for whoever reads about it.
pub const KEPT_IN: &str = if cfg!(target_os = "windows") { "Windows' Credential Manager" } else { "the keychain" };

/// The system's keychain, as this build of the app meets it. An error is why, in words, and never holds a secret.
pub trait Locker {
    /// Reads without asking the person anything. An error when the Mac would have to ask first.
    fn peek(&self, account: &str) -> Result<Option<String>, String>;
    /// Reads, and lets the Mac ask the person when it has to.
    fn read(&self, account: &str) -> Result<Option<String>, String>;
    /// Files it. A new entry is this build's own. One that is there is changed, which the Mac may ask about.
    fn write(&self, account: &str, secret: &str) -> Result<(), String>;
    /// Takes an entry out, whoever filed it, without reading it and without asking. Not an error when there is none.
    fn remove(&self, account: &str) -> Result<(), String>;
}

/// Files a secret as this build's own.
fn file(locker: &impl Locker, account: &str, secret: &str) -> Result<(), String> {
    locker.remove(account)?;
    // Nothing is filed at this moment, so one more try is worth it.
    locker.write(account, secret).or_else(|_| locker.write(account, secret))
}

/// What the app keeps in the keychain, and what of it this run has seen.
pub struct Keys<L> {
    locker: L,
    /// True for an installed app. A run from the source code leaves entries as they are: the installed app would
    /// be the stranger then.
    installed: bool,
    /// By account. Kept to be handed on. One thing at a time is done with the keychain while this is locked.
    seen: Mutex<BTreeMap<String, String>>,
}

impl<L: Locker> Keys<L> {
    pub fn new(locker: L, installed: bool) -> Keys<L> {
        Keys { locker, installed, seen: Mutex::default() }
    }

    fn seen(&self) -> MutexGuard<'_, BTreeMap<String, String>> {
        self.seen.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Hands what this run has seen to the version that takes its place. `give` brings it the words, and says
    /// whether it has filed everything (`take`). When it has not, what is missing is put back.
    pub fn hand_on(&self, give: impl FnOnce(&str) -> Result<(), String>) -> Result<(), String> {
        // The app is closing. A question of the Mac's that is still open is not waited for.
        let seen = match self.seen.try_lock() {
            Ok(seen) => seen,
            Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
            Err(TryLockError::WouldBlock) => return Err("the keychain was busy".to_string()),
        };
        if seen.is_empty() {
            return Ok(());
        }
        let words = serde_json::to_string(&*seen).map_err(|_| "it could not be written down".to_string())?;
        let given = seen.keys().try_for_each(|account| self.locker.remove(account)).and_then(|()| give(&words));
        if given.is_err() {
            for (account, secret) in seen.iter() {
                if matches!(self.locker.peek(account), Ok(None)) {
                    self.locker.write(account, secret).or_else(|_| self.locker.write(account, secret))?;
                }
            }
        }
        given
    }
}

/// Starts the new version's side, writes it the words and waits until it has ended. An error when it says that it
/// did not work, or takes longer than `patience`: then it is stopped.
pub fn give(new: &mut Command, words: &str, patience: Duration) -> Result<(), String> {
    let failed = |why: Error| format!("the new version could not be asked: {}", why.kind());
    let mut new = new.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(failed)?;
    // Closed at the end of the line, which tells the other side that this was all.
    let wrote = new.stdin.take().map_or(Ok(()), |mut input| input.write_all(words.as_bytes()));
    let started = Instant::now();
    loop {
        match new.try_wait().map_err(failed)? {
            Some(ended) if ended.success() && wrote.is_ok() => return Ok(()),
            Some(_) => return Err("the new version could not file it".to_string()),
            None if started.elapsed() < patience => std::thread::sleep(Duration::from_millis(20)),
            None => {
                let _ = new.kill();
                let _ = new.wait();
                return Err("the new version took too long".to_string());
            }
        }
    }
}

/// The new version's side: files what the old one hands on as its own, and makes sure that it can read it.
pub fn take(locker: &impl Locker, words: &str) -> Result<(), String> {
    let handed: BTreeMap<String, String> = serde_json::from_str(words).map_err(|_| "what was handed on could not be read".to_string())?;
    for (account, secret) in &handed {
        file(locker, account, secret)?;
        if locker.peek(account)?.as_ref() != Some(secret) {
            return Err("an entry did not come back as it was filed".to_string());
        }
    }
    Ok(())
}

impl<L: Locker> Vault for Keys<L> {
    fn password(&self, account: &str) -> Result<Option<String>, String> {
        let mut seen = self.seen();
        let found = match self.locker.peek(account) {
            Ok(found) => found,
            Err(_) => {
                let found = self.locker.read(account)?;
                if let (true, Some(secret)) = (self.installed, &found)
                    && let Err(why) = file(&self.locker, account, secret)
                {
                    eprintln!("keys: the Mac may ask again at the next start: {why}");
                }
                found
            }
        };
        match &found {
            Some(secret) => seen.insert(account.to_string(), secret.clone()),
            None => seen.remove(account),
        };
        Ok(found)
    }

    fn keep(&self, account: &str, password: &str) -> Result<(), String> {
        let mut seen = self.seen();
        if !self.installed || file(&self.locker, account, password).is_err() {
            self.locker.write(account, password)?;
        }
        seen.insert(account.to_string(), password.to_string());
        Ok(())
    }

    fn forget(&self, account: &str) -> Result<(), String> {
        let mut seen = self.seen();
        self.locker.remove(account)?;
        seen.remove(account);
        Ok(())
    }
}
