//! One question to a server at a time, and nothing that is known is held back while it is asked.

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use crate::source::lock;

/// Whoever wants to know something that is being asked for waits for that answer, also when it is a failure: a server that
/// hangs would keep them waiting as long again, one after the other. What is known has a lock of its own, for a moment only.
pub(crate) struct Asking<E = String> {
    /// Held while somebody asks: when the last question failed, and why.
    failed: Mutex<Option<(Instant, E)>>,
    turn: AtomicU64,
}

impl<E> Default for Asking<E> {
    fn default() -> Asking<E> {
        Asking { failed: Mutex::new(None), turn: AtomicU64::new(0) }
    }
}

impl<E: Clone> Asking<E> {
    /// What is known, or else what `ask` brings. `ask` also puts it where `known` finds it.
    pub(crate) fn once<T>(&self, known: impl Fn() -> Option<T>, ask: impl FnOnce() -> Result<T, E>) -> Result<T, E> {
        if let Some(it) = known() {
            return Ok(it);
        }
        let came = Instant::now();
        let mut failed = lock(&self.failed);
        if let Some(it) = known() {
            return Ok(it);
        }
        if let Some((_, why)) = failed.as_ref().filter(|(when, _)| *when >= came) {
            return Err(why.clone());
        }
        let asked = ask();
        *failed = asked.as_ref().err().map(|why| (Instant::now(), why.clone()));
        asked
    }

    /// Something was changed: what was asked for before that is old, also what is still on its way.
    pub(crate) fn anew(&self) {
        self.turn.fetch_add(1, Ordering::SeqCst);
    }

    /// The turn something is asked in. Once it is another one that is old.
    pub(crate) fn turn(&self) -> u64 {
        self.turn.load(Ordering::SeqCst)
    }
}
