//! The hero's lines of a blow in melee (C `uhitm.c` `missum`,
//! `hmon_hitmon_msg_hit`).

use nethacked_types::Locale;

use crate::Messages;

/// How the hero strikes in `hmon_hitmon_msg_hit` (uhitm.c:1651-1658).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlowVerb {
    /// A shield or a heavy iron ball.
    Bash,
    /// A whip or a wet towel.
    Lash,
    /// A Barbarian's blow.
    Smite,
    Hit,
}

impl Messages {
    /// C `hmon_hitmon_weapon_melee` (uhitm.c:963): the Rogue's backstab.
    pub fn strike_from_behind(mon: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You strike {mon} from behind!"),
            Locale::Uk => format!("Ви б'єте {mon} у спину!"),
        }
    }
}

impl BlowVerb {
    /// All of them, for a line matched against each.
    pub const ALL: [BlowVerb; 4] = [Self::Bash, Self::Lash, Self::Smite, Self::Hit];
}

impl Messages {
    /// C `hmon_hitmon_msg_hit` (uhitm.c:1651): "You hit the jackal!";
    /// `who` is `mon_nam`, `end` C's `exclam` or ".".
    pub fn you_strike(verb: BlowVerb, who: &str, end: &str, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let verb = match verb {
                    BlowVerb::Bash => "bash",
                    BlowVerb::Lash => "lash",
                    BlowVerb::Smite => "smite",
                    BlowVerb::Hit => "hit",
                };
                format!("You {verb} {who}{end}")
            }
            Locale::Uk => {
                let verb = match verb {
                    BlowVerb::Bash => "гатите",
                    BlowVerb::Lash => "шмагаєте",
                    BlowVerb::Smite => "разите",
                    BlowVerb::Hit => "влучаєте у",
                };
                format!("Ви {verb} {who}{end}")
            }
        }
    }

    /// C `missum` (uhitm.c): a Monk who would have hit without her suit.
    pub fn armor_is_cumbersome(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Your armor is rather cumbersome...",
            Locale::Uk => "Ваш обладунок таки заважкий...",
        }
    }

    /// C `missum` (uhitm.c:5209, 5211): "You miss the jackal.", "You miss
    /// it."; `who` is `mon_nam`, or [`crate::monnam::unseen_monster`].
    pub fn you_miss(who: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You miss {who}."),
            Locale::Uk => format!("Ви промахуєтеся повз {who}."),
        }
    }

    /// C `missum` (uhitm.c:5207): a seducer's miss.
    pub fn you_pretend_friendly(who: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You pretend to be friendly to {who}."),
            Locale::Uk => format!("Ви вдаєте приязнь: {who}."),
        }
    }
}
