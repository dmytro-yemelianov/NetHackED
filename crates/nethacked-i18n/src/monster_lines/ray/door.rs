//! The lines of a door that a ray, a blast or a wand of striking breaks: C zap.c
//! `zap_over_floor` and lock.c `doorlock`.

use nethacked_types::Locale;

use crate::Messages;

/// How a closed door goes (zap.c:5415-5450; lock.c:1236).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DoorLoss {
    Burns,
    Freezes,
    Disintegrates,
    Splinters,
    CrashesOpen,
}

impl Messages {
    /// C `zap_over_floor`'s `see_txt`; `doorlock`'s "The door crashes open!".
    pub fn door_seen_to_break(loss: DoorLoss, locale: Locale) -> &'static str {
        match (locale, loss) {
            (Locale::En, DoorLoss::Burns) => "The door is consumed in flames!",
            (Locale::En, DoorLoss::Freezes) => "The door freezes and shatters!",
            (Locale::En, DoorLoss::Disintegrates) => "The door disintegrates!",
            (Locale::En, DoorLoss::Splinters) => "The door splinters!",
            (Locale::En, DoorLoss::CrashesOpen) => "The door crashes open!",
            (Locale::Uk, DoorLoss::Burns) => "Двері зникають у полум'ї!",
            (Locale::Uk, DoorLoss::Freezes) => "Двері замерзають і розсипаються!",
            (Locale::Uk, DoorLoss::Disintegrates) => "Двері розпадаються на порох!",
            (Locale::Uk, DoorLoss::Splinters) => "Двері розлітаються на друзки!",
            (Locale::Uk, DoorLoss::CrashesOpen) => "Двері з тріском розчиняються!",
        }
    }

    /// C `zap_over_floor`'s `sense_txt`, of a door out of sight; `None` when it has none.
    pub fn door_sensed_to_break(loss: DoorLoss, locale: Locale) -> Option<&'static str> {
        match (locale, loss) {
            (Locale::En, DoorLoss::Burns) => Some("You smell smoke."),
            (Locale::En, DoorLoss::CrashesOpen) => Some("You feel a burst of cool air."),
            (Locale::Uk, DoorLoss::Burns) => Some("Ви чуєте запах диму."),
            (Locale::Uk, DoorLoss::CrashesOpen) => {
                Some("Ви відчуваєте порив прохолодного повітря.")
            }
            _ => None,
        }
    }

    /// C `zap_over_floor`'s `hear_txt`, and `doorlock`'s "You hear a crashing sound.".
    /// `you` is [`Messages::you_sense`].
    pub fn door_heard_to_break(you: &str, loss: DoorLoss, locale: Locale) -> String {
        let sound = match (locale, loss) {
            (Locale::En, DoorLoss::Freezes) => "a deep cracking sound",
            (Locale::En, DoorLoss::Disintegrates) => "crashing wood",
            (Locale::En, DoorLoss::Splinters) => "crackling",
            (Locale::En, DoorLoss::Burns | DoorLoss::CrashesOpen) => "a crashing sound",
            (Locale::Uk, DoorLoss::Freezes) => "глухий тріск",
            (Locale::Uk, DoorLoss::Disintegrates) => "тріск деревини",
            (Locale::Uk, DoorLoss::Splinters) => "потріскування",
            (Locale::Uk, DoorLoss::Burns | DoorLoss::CrashesOpen) => "гуркіт",
        };
        format!("{you} {sound}.")
    }

    /// C `doorlock` (lock.c:1123): a wand of striking finds a secret door.
    pub fn door_appears_in_wall(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "A door appears in the wall!",
            Locale::Uk => "У стіні з'являються двері!",
        }
    }
}
