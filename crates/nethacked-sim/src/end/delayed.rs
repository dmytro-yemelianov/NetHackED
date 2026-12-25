//! C's chain of delayed killers (`svk.killer.next`): what will have killed
//! the hero when a slow death (stoning, sliming, sickness) is done.

use nethacked_data::Prop;

use super::{DelayedKiller, Killer};
use crate::world::{KillerFormat, SimulationWorld};

/// C `KILLED_BY_AN` (hack.h:602) as `make_stoned` takes it.
pub(crate) const KILLED_BY_AN: i32 = 0;
/// C `KILLED_BY` (hack.h:603).
pub(crate) const KILLED_BY: i32 = 1;
/// C `NO_KILLER_PREFIX` (hack.h:604).
const NO_KILLER_PREFIX: i32 = 2;

impl KillerFormat {
    /// C's number of a killer format (hack.h:602-604).
    pub(crate) fn from_c(format: i32) -> Self {
        match format {
            KILLED_BY_AN => Self::KilledByAn,
            KILLED_BY => Self::KilledBy,
            _ => Self::NoKillerPrefix,
        }
    }

    /// C's number of this format, as `delayed_killer` takes it.
    pub(crate) fn to_c(self) -> i32 {
        match self {
            Self::KilledByAn => KILLED_BY_AN,
            Self::KilledBy => KILLED_BY,
            Self::NoKillerPrefix => NO_KILLER_PREFIX,
        }
    }
}

impl SimulationWorld {
    /// C `delayed_killer(id, format, killername)`: the death by the property
    /// `id` will name this killer. C also clears `svk.killer.name`; the
    /// engine has no killer between deaths, [`Self::end_game`] is given one.
    // C: end.c delayed_killer
    pub(crate) fn delayed_killer(&mut self, id: Prop, format: i32, killername: Option<&str>) {
        let killer = Killer {
            format: KillerFormat::from_c(format),
            name: killername.unwrap_or_default().into(),
        };
        let id = id as i32;
        let chain = &mut self.ending.delayed_killers;
        match chain.iter_mut().find(|k| k.id == id) {
            Some(k) => k.killer = killer,
            None => chain.insert(0, DelayedKiller { id, killer }),
        }
    }

    /// C `find_delayed_killer(id)`.
    // C: end.c find_delayed_killer
    pub(crate) fn find_delayed_killer(&self, id: Prop) -> Option<&DelayedKiller> {
        let mut chain = self.ending.delayed_killers.iter();
        chain.find(|k| k.id == id as i32)
    }

    /// C `dealloc_killer(find_delayed_killer(id))`: the killer that waited is
    /// forgotten; what it was.
    // C: end.c dealloc_killer
    pub(crate) fn dealloc_killer(&mut self, id: Prop) -> Option<Killer> {
        let chain = &mut self.ending.delayed_killers;
        let at = chain.iter().position(|k| k.id == id as i32)?;
        Some(chain.remove(at).killer)
    }
}
