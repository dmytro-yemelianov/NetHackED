//! The seams of M5a (X1): what a stub does on entry. With feature `oracle` it
//! records its name, so that a replay can count the calls that enter a stub of
//! another card; without it, nothing.

use crate::world::SimulationWorld;

#[allow(dead_code, clippy::ptr_arg)] // the card that ports a stub calls it
mod a1;
#[allow(dead_code, clippy::ptr_arg)] // the card that ports a stub calls it
mod a2;
#[allow(dead_code, clippy::ptr_arg)] // the card that ports a stub calls it
mod d1;
#[allow(dead_code, clippy::ptr_arg)] // the card that ports a stub calls it
mod d2;
#[allow(dead_code, clippy::ptr_arg)] // the card that ports a stub calls it
mod e1;
#[allow(dead_code, clippy::ptr_arg)] // the card that ports a stub calls it
mod e2;
#[allow(dead_code, clippy::ptr_arg)] // the card that ports a stub calls it
mod k1;
#[allow(dead_code, clippy::ptr_arg)] // the card that ports a stub calls it
mod l1;
#[allow(dead_code, clippy::ptr_arg)] // the card that ports a stub calls it
mod r1;

/// The names of the stubs entered, in order, each with the draws the tape had
/// given when it was entered (feature `oracle`).
#[cfg(feature = "oracle")]
#[derive(Debug, Default)]
pub(crate) struct StubLog(std::sync::Mutex<Vec<(&'static str, usize)>>);

#[cfg(feature = "oracle")]
impl Clone for StubLog {
    fn clone(&self) -> Self {
        Self(std::sync::Mutex::new(self.0.lock().unwrap().clone()))
    }
}

/// What the stubs with no world write to: the draws the replay's tape has
/// given on this thread, and each stub with the draws before it.
#[cfg(feature = "oracle")]
#[derive(Default)]
struct FreeStubs {
    draws: usize,
    entered: Vec<(&'static str, usize)>,
}

#[cfg(feature = "oracle")]
thread_local! {
    static FREE: std::cell::RefCell<FreeStubs> = Default::default();
}

/// The first line of the body of a stub that has no world to report to (a
/// reader of a Lua table, a function of a selection or of a map fragment).
#[cfg(feature = "oracle")]
#[allow(dead_code)] // no such stub is left; a later card may add one
pub(crate) fn entered_stub(name: &'static str) {
    FREE.with_borrow_mut(|f| f.entered.push((name, f.draws)));
}

/// The first line of the body of a stub that has no world to report to.
#[cfg(not(feature = "oracle"))]
#[allow(dead_code)] // as above
#[inline(always)]
pub(crate) fn entered_stub(_name: &'static str) {}

/// The tape has given `taken` draws (feature `oracle`).
#[cfg(feature = "oracle")]
pub(crate) fn tape_gave(taken: usize) {
    FREE.with_borrow_mut(|f| f.draws = taken);
}

impl SimulationWorld {
    /// The first line of every stub's body. `name` is the C function.
    #[cfg(feature = "oracle")]
    #[inline]
    pub(crate) fn entered_stub(&self, name: &'static str) {
        let at = self.replay.tape.taken();
        self.replay.entered.0.lock().unwrap().push((name, at));
    }

    /// The first line of every stub's body. `name` is the C function.
    #[cfg(not(feature = "oracle"))]
    #[inline(always)]
    pub(crate) fn entered_stub(&self, _name: &'static str) {}

    /// How many entries of stubs are in the log (feature `oracle`; else none).
    pub(crate) fn stubs_entered(&self) -> usize {
        #[cfg(feature = "oracle")]
        return self.replay.entered.0.lock().unwrap().len();
        #[cfg(not(feature = "oracle"))]
        0
    }

    /// The stubs entered since the last call, oldest first (feature `oracle`).
    #[cfg(feature = "oracle")]
    pub fn take_entered_stubs(&mut self) -> Vec<&'static str> {
        let log = self.take_entered_stubs_at();
        log.into_iter().map(|(name, _)| name).collect()
    }

    /// [`Self::take_entered_stubs`], each with the draws the tape had given
    /// when the stub was entered (feature `oracle`).
    #[cfg(feature = "oracle")]
    pub fn take_entered_stubs_at(&mut self) -> Vec<(&'static str, usize)> {
        std::mem::take(&mut *self.replay.entered.0.lock().unwrap())
    }

    /// Forgets the stubs of both kinds before a replay runs on this thread.
    #[cfg(feature = "oracle")]
    pub(crate) fn begin_replay_stubs(&mut self) {
        self.take_entered_stubs();
        FREE.with_borrow_mut(|f| *f = FreeStubs::default());
    }

    /// The stubs of a replay, with and without a world, in the order of the
    /// draws before them.
    #[cfg(feature = "oracle")]
    pub(crate) fn take_replay_stubs(&mut self) -> Vec<(&'static str, usize)> {
        let mut all = self.take_entered_stubs_at();
        FREE.with_borrow_mut(|f| all.append(&mut f.entered));
        all.sort_by_key(|s| s.1);
        all
    }
}
