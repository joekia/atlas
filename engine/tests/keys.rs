#![cfg(feature = "navidrome")]
//! The sign-in over a change of versions, against a pretend Mac keychain that keeps to Apple's rules: an entry
//! belongs to the build that filed it, any other build is a stranger the person is asked about, "Allow" is for
//! that one time and "Always Allow" for that build, and anyone may take an entry out.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::process::Command;
use std::rc::Rc;
use std::time::{Duration, Instant};

use audio_probe::account::Vault;
use audio_probe::keys::{Keys, Locker, give, take};

#[derive(Default)]
struct Mac {
    /// By account: the secret and the builds that may read it.
    held: RefCell<BTreeMap<String, (String, BTreeSet<String>)>>,
    /// How often the person was asked, and what is answered.
    asked: Cell<u32>,
    answer: Cell<Answer>,
    /// Takes nothing out.
    no_removing: Cell<bool>,
    /// Files nothing for this many tries.
    no_writing: Cell<u32>,
}

#[derive(Default, Clone, Copy, PartialEq)]
enum Answer {
    #[default]
    Allow,
    AlwaysAllow,
    Deny,
}

/// The keychain as one build of the app meets it.
struct Build(&'static str, Rc<Mac>);

impl Locker for Build {
    fn peek(&self, account: &str) -> Result<Option<String>, String> {
        match self.1.held.borrow().get(account) {
            None => Ok(None),
            Some((secret, may)) if may.contains(self.0) => Ok(Some(secret.clone())),
            Some(_) => Err("User interaction is not allowed.".to_string()),
        }
    }

    fn read(&self, account: &str) -> Result<Option<String>, String> {
        if let Ok(found) = self.peek(account) {
            return Ok(found);
        }
        self.1.asked.set(self.1.asked.get() + 1);
        let mut held = self.1.held.borrow_mut();
        let (secret, may) = held.get_mut(account).unwrap();
        match self.1.answer.get() {
            Answer::Deny => return Err("The user name or passphrase you entered is not correct.".to_string()),
            Answer::AlwaysAllow => _ = may.insert(self.0.to_string()),
            Answer::Allow => {}
        }
        Ok(Some(secret.clone()))
    }

    fn write(&self, account: &str, secret: &str) -> Result<(), String> {
        if self.1.no_writing.get() > 0 {
            self.1.no_writing.set(self.1.no_writing.get() - 1);
            return Err("The keychain is full.".to_string());
        }
        if self.1.held.borrow().contains_key(account) {
            self.read(account)?;
            self.1.held.borrow_mut().get_mut(account).unwrap().0 = secret.to_string();
        } else {
            self.1.held.borrow_mut().insert(account.to_string(), (secret.to_string(), BTreeSet::from([self.0.to_string()])));
        }
        Ok(())
    }

    fn remove(&self, account: &str) -> Result<(), String> {
        if self.1.no_removing.get() {
            return Err("Not allowed.".to_string());
        }
        self.1.held.borrow_mut().remove(account);
        Ok(())
    }
}

const SIGN_IN: &str = "joey@https://music.example.ts.net";
const KEY: &str = "GitHub updates";

fn installed(build: &'static str, mac: &Rc<Mac>) -> Keys<Build> {
    Keys::new(Build(build, mac.clone()), true)
}

/// A Mac where the build "ten" has filed both.
fn signed_in() -> Rc<Mac> {
    let mac = Rc::new(Mac::default());
    let ten = installed("ten", &mac);
    ten.keep(SIGN_IN, "pretend password").unwrap();
    ten.keep(KEY, "pretend key").unwrap();
    assert_eq!(mac.asked.get(), 0);
    mac
}

fn read_both(keys: &Keys<Build>) -> (Option<String>, Option<String>) {
    (keys.password(SIGN_IN).unwrap(), keys.password(KEY).unwrap())
}

fn both() -> (Option<String>, Option<String>) {
    (Some("pretend password".to_string()), Some("pretend key".to_string()))
}

#[test]
fn a_new_version_reads_what_the_old_one_handed_on_and_nobody_is_asked() {
    let mac = signed_in();
    let ten = installed("ten", &mac);
    assert_eq!(read_both(&ten), both());
    ten.hand_on(|words| take(&Build("eleven", mac.clone()), words)).unwrap();
    let eleven = installed("eleven", &mac);
    assert_eq!(read_both(&eleven), both());
    // And on to the one after that.
    eleven.hand_on(|words| take(&Build("twelve", mac.clone()), words)).unwrap();
    assert_eq!(read_both(&installed("twelve", &mac)), both());
    assert_eq!(mac.asked.get(), 0);
}

#[test]
fn a_version_nobody_handed_anything_is_asked_about_once() {
    for answer in [Answer::Allow, Answer::AlwaysAllow] {
        let mac = signed_in();
        mac.answer.set(answer);
        assert_eq!(read_both(&installed("eleven", &mac)), both());
        assert_eq!(mac.asked.get(), 2, "once for each of the two");
        for _start in 0..3 {
            assert_eq!(read_both(&installed("eleven", &mac)), both());
        }
        assert_eq!(mac.asked.get(), 2);
    }
}

#[test]
fn a_no_is_a_no_and_takes_nothing_away() {
    let mac = signed_in();
    mac.answer.set(Answer::Deny);
    assert!(installed("eleven", &mac).password(SIGN_IN).is_err());
    assert_eq!(mac.asked.get(), 1);
    assert_eq!(read_both(&installed("ten", &mac)), both());
}

#[test]
fn what_the_new_version_does_not_take_is_put_back() {
    let mac = signed_in();
    let ten = installed("ten", &mac);
    read_both(&ten);
    assert_eq!(ten.hand_on(|_| Err("it did not start".to_string())), Err("it did not start".to_string()));
    assert_eq!(read_both(&installed("ten", &mac)), both());
    // It took one and stopped. That one is its own now, and the other is back.
    assert!(ten.hand_on(|_| { take(&Build("eleven", mac.clone()), &format!("{{\"{KEY}\": \"pretend key\"}}")).and(Err("it stopped".to_string())) }).is_err());
    assert_eq!(mac.held.borrow().len(), 2);
    assert_eq!(installed("eleven", &mac).password(KEY).unwrap().as_deref(), Some("pretend key"));
    assert_eq!(installed("ten", &mac).password(SIGN_IN).unwrap().as_deref(), Some("pretend password"));
    assert_eq!(mac.asked.get(), 0);
}

#[test]
fn a_keychain_that_gives_nothing_up_is_as_it_was_before() {
    let mac = signed_in();
    let ten = installed("ten", &mac);
    read_both(&ten);
    mac.no_removing.set(true);
    assert!(ten.hand_on(|_| panic!("nothing is given when nothing can be taken out")).is_err());
    assert_eq!(read_both(&installed("ten", &mac)), both());
    // The Mac asks the next version, and what it reads is right all the same.
    assert_eq!(read_both(&installed("eleven", &mac)), both());
    assert_eq!(mac.held.borrow().len(), 2);
}

#[test]
fn one_failed_try_at_filing_loses_nothing() {
    let mac = signed_in();
    mac.no_writing.set(1);
    assert_eq!(installed("eleven", &mac).password(SIGN_IN).unwrap().as_deref(), Some("pretend password"));
    assert_eq!(mac.held.borrow().len(), 2);
    let ten = installed("ten", &mac);
    ten.password(KEY).unwrap();
    mac.no_writing.set(1);
    ten.hand_on(|_| Err("no".to_string())).unwrap_err();
    assert_eq!(mac.held.borrow().len(), 2);
}

#[test]
fn only_what_this_run_has_seen_is_handed_on() {
    let mac = signed_in();
    let ten = installed("ten", &mac);
    ten.hand_on(|_| panic!("it has seen nothing yet")).unwrap();
    read_both(&ten);
    ten.forget(SIGN_IN).unwrap();
    let mut words = String::new();
    ten.hand_on(|given| {
        words = given.to_string();
        take(&Build("eleven", mac.clone()), given)
    })
    .unwrap();
    assert_eq!(words, "{\"GitHub updates\":\"pretend key\"}", "a sign-out holds");
    assert_eq!(installed("eleven", &mac).password(SIGN_IN).unwrap(), None);
}

#[test]
fn a_run_from_the_source_code_does_not_make_the_entries_its_own() {
    let mac = signed_in();
    let source = Keys::new(Build("source", mac.clone()), false);
    assert_eq!(source.password(SIGN_IN).unwrap().as_deref(), Some("pretend password"));
    assert_eq!(mac.asked.get(), 1);
    assert_eq!(read_both(&installed("ten", &mac)), both());
    assert_eq!(mac.asked.get(), 1, "the installed app is not asked about");
}

#[test]
fn a_new_password_takes_the_place_of_the_old_one() {
    let mac = signed_in();
    let eleven = installed("eleven", &mac);
    eleven.keep(SIGN_IN, "another").unwrap();
    assert_eq!(installed("eleven", &mac).password(SIGN_IN).unwrap().as_deref(), Some("another"));
    assert_eq!(mac.asked.get(), 0);
}

#[test]
fn words_that_make_no_sense_file_nothing_and_are_not_repeated() {
    let mac = signed_in();
    let why = take(&Build("eleven", mac.clone()), "{\"joey\": \"a secret").unwrap_err();
    assert!(!why.contains("secret"), "{why}");
    assert_eq!(read_both(&installed("ten", &mac)), both());
}

/// Something else in the new version's place.
fn shell(script: &str) -> Command {
    let mut command = Command::new("sh");
    command.args(["-c", script]);
    command
}

#[test]
fn the_new_version_gets_the_words_through_a_pipe_and_says_how_it_went() {
    let patience = Duration::from_secs(20);
    assert_eq!(give(&mut shell("test \"$(cat)\" = 'the words'"), "the words", patience), Ok(()));
    assert_eq!(give(&mut shell("cat > /dev/null; exit 1"), "the words", patience), Err("the new version could not file it".to_string()));
    assert!(give(&mut Command::new("/no/such/app"), "the words", patience).unwrap_err().contains("could not be asked"));
}

#[test]
fn a_new_version_that_hangs_does_not_keep_the_old_one_open() {
    let started = Instant::now();
    assert_eq!(give(&mut shell("exec sleep 60"), "the words", Duration::from_millis(200)), Err("the new version took too long".to_string()));
    assert!(started.elapsed() < Duration::from_secs(10));
}
