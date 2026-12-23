//! The lines of doors held shut or blocked, and of the lock of a box (lock.c; M6a L1).

use nethacked_types::Locale;

use crate::Messages;

/// What stands in the way of the hands of C `doopen_indir` and `doclose`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DoorHands {
    /// A form without hands.
    None { opening: bool },
    /// A form too small to move the door.
    TooSmall { opening: bool },
    /// The hero stands in a pit.
    InPit,
}

impl Messages {
    /// C `doopen_indir`, `doclose` and `pick_lock`: the hero's body cannot do
    /// it.
    pub fn door_out_of_hands(why: DoorHands, locale: Locale) -> &'static str {
        match (locale, why) {
            (Locale::En, DoorHands::None { opening: true }) => {
                "You can't open anything -- you have no hands!"
            }
            (Locale::En, DoorHands::None { opening: false }) => {
                "You can't close anything -- you have no hands!"
            }
            (Locale::En, DoorHands::TooSmall { opening: true }) => {
                "You're too small to pull the door open."
            }
            (Locale::En, DoorHands::TooSmall { opening: false }) => {
                "You're too small to push the door closed."
            }
            (Locale::En, DoorHands::InPit) => "You can't reach over the edge of the pit.",
            (Locale::Uk, DoorHands::None { opening: true }) => {
                "Ви нічого не можете відчинити: у вас немає рук!"
            }
            (Locale::Uk, DoorHands::None { opening: false }) => {
                "Ви нічого не можете зачинити: у вас немає рук!"
            }
            (Locale::Uk, DoorHands::TooSmall { opening: true }) => {
                "Ви замалі, щоб відчинити двері."
            }
            (Locale::Uk, DoorHands::TooSmall { opening: false }) => {
                "Ви замалі, щоб зачинити двері."
            }
            (Locale::Uk, DoorHands::InPit) => "Вам не дотягтися через край ями.",
        }
    }

    /// C `doopen_indir`: a box where the hero looks for a door.
    pub fn something_lootable(blind: bool, locale: Locale) -> &'static str {
        match (locale, blind) {
            (Locale::En, true) => "Feels like something lootable over there.",
            (Locale::En, false) => "Seems like something lootable over there.",
            (Locale::Uk, true) => "На дотик там є щось, у чому можна пошукати.",
            (Locale::Uk, false) => "Схоже, там є щось, у чому можна пошукати.",
        }
    }

    /// C `obstructed`: `"%s blocks the way!"`, the tail of a long worm
    /// perhaps.
    pub fn blocks_the_way(who: &str, tail: bool, locale: Locale) -> String {
        match (locale, tail) {
            (Locale::En, true) => {
                format!("{} tail blocks the way!", crate::grammar::s_suffix(who))
            }
            (Locale::En, false) => format!("{who} blocks the way!"),
            (Locale::Uk, true) => format!("{who} загороджує шлях хвостом!"),
            (Locale::Uk, false) => format!("{who} загороджує шлях!"),
        }
    }

    /// C `obstructed`: an object in the doorway.
    pub fn something_in_the_way(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Something's in the way.",
            Locale::Uk => "Щось заважає.",
        }
    }

    /// C `boxlock`: a wand or a spell locks the box, or opens its lock.
    pub fn box_lock_sound(locks: bool, locale: Locale) -> &'static str {
        match (locale, locks) {
            (Locale::En, true) => "Klunk!",
            (Locale::En, false) => "Klick!",
            (Locale::Uk, true) => "Клац!",
            (Locale::Uk, false) => "Клік!",
        }
    }

    /// C `watch_on_duty`: the watchman's shout at the hero who picks a lock,
    /// the second time (`halt`) before he arrests her.
    pub fn watch_shouts_at_picker(halt: bool, locale: Locale) -> &'static str {
        match (locale, halt) {
            (Locale::En, true) => "Halt, thief!  You're under arrest!",
            (Locale::En, false) => "Hey, stop picking that lock!",
            (Locale::Uk, true) => "Стій, злодію!  Ти заарештований!",
            (Locale::Uk, false) => "Гей, облиш той замок!",
        }
    }
}
