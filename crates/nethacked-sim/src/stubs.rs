//! The seams of M5a (X1): what a stub does on entry. With feature `oracle` it
//! records its name, so that a replay can count the calls that enter a stub of
//! another card; without it, nothing.

use crate::world::SimulationWorld;

/// The names of the stubs entered, in order (feature `oracle`).
#[cfg(feature = "oracle")]
#[derive(Debug, Default)]
pub(crate) struct StubLog(std::sync::Mutex<Vec<&'static str>>);

#[cfg(feature = "oracle")]
impl Clone for StubLog {
    fn clone(&self) -> Self {
        Self(std::sync::Mutex::new(self.0.lock().unwrap().clone()))
    }
}

impl SimulationWorld {
    /// The first line of every stub's body. `name` is the C function.
    #[cfg(feature = "oracle")]
    #[inline]
    pub(crate) fn entered_stub(&self, name: &'static str) {
        self.replay.entered.0.lock().unwrap().push(name);
    }

    /// The first line of every stub's body. `name` is the C function.
    #[cfg(not(feature = "oracle"))]
    #[inline(always)]
    pub(crate) fn entered_stub(&self, _name: &'static str) {}

    /// The stubs entered since the last call, oldest first (feature `oracle`).
    #[cfg(feature = "oracle")]
    pub fn take_entered_stubs(&mut self) -> Vec<&'static str> {
        std::mem::take(&mut *self.replay.entered.0.lock().unwrap())
    }
}
