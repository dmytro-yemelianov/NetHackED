//! Hero progression and endings messages. Owned by the sim lane (M2).
use crate::Messages;
use nethacked_types::{DoorState, Locale};

impl Messages {
    /// C `lock.c doopen_indir`: the door did not give way.
    pub fn door_resists(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "The door resists!",
            Locale::Uk => "Двері не піддаються!",
        }
    }

    /// C `lock.c doopen_indir` `pline("This door%s.", mesg)` for a door
    /// that is not closed; `Closed` reads as locked (C's `default` arm).
    pub fn this_door(state: DoorState, locale: Locale) -> &'static str {
        match (state, locale) {
            (DoorState::Broken, Locale::En) => "This door is broken.",
            (DoorState::Broken, Locale::Uk) => "Ці двері зламані.",
            (DoorState::NoDoor, Locale::En) => "This doorway has no door.",
            (DoorState::NoDoor, Locale::Uk) => "У цьому проході немає дверей.",
            (DoorState::Open, Locale::En) => "This door is already open.",
            (DoorState::Open, Locale::Uk) => "Ці двері вже відчинені.",
            (DoorState::Closed | DoorState::Locked, Locale::En) => "This door is locked.",
            (DoorState::Closed | DoorState::Locked, Locale::Uk) => "Ці двері замкнені.",
        }
    }

    /// C `lock.c doopen_indir`: `You("%s no door there.", "see")`.
    pub fn no_door_there(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You see no door there.",
            Locale::Uk => "Ви не бачите там дверей.",
        }
    }
}
