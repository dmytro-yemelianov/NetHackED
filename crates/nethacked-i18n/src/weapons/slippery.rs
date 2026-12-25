//! What slides out of slippery fingers (C do_wear.c `glibr`).

use nethacked_types::{Locale, RingHand};

use crate::Messages;

/// `glibr`'s words for the part something slides from, in the genitive.
fn from_uk(part: &str) -> &'static str {
    match part {
        "finger" => "пальця",
        "fingers" => "пальців",
        "hand" => "руки",
        "hands" => "рук",
        _ => "кінцівок",
    }
}

/// The weapon of `glibr`'s two lines about weapons.
#[derive(Debug, Clone, Copy)]
pub struct Slipping<'a> {
    /// English: "Your other daggers"; else the name of the weapon.
    pub what: &'a str,
    /// Something slid off before it.
    pub also: bool,
    /// English: `otense(otmp, "slip")`.
    pub slip: &'a str,
    /// The hand it was in, where the line tells it.
    pub which: Option<RingHand>,
    /// `body_part(HAND)`, one or both.
    pub hand: &'a str,
}

impl Messages {
    /// C `glibr`: one ring or both, off `fingers`.
    pub fn rings_slip_off(both: bool, fingers: &str, locale: Locale) -> String {
        match (locale, both) {
            (Locale::En, true) => format!("Your rings slip off your {fingers}."),
            (Locale::En, false) => format!("Your ring slips off your {fingers}."),
            (Locale::Uk, true) => format!("Ваші каблучки зісковзують з {}.", from_uk(fingers)),
            (Locale::Uk, false) => format!("Ваша каблучка зісковзує з {}.", from_uk(fingers)),
        }
    }

    /// C `glibr`: a weapon, or whatever is wielded, from the hand.
    pub fn slips_from_hand(s: &Slipping, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let also = if s.also { "also " } else { "" };
                let which = match s.which {
                    Some(RingHand::Left) => "left ",
                    Some(RingHand::Right) => "right ",
                    None => "",
                };
                format!("{} {also}{} from your {which}{}.", s.what, s.slip, s.hand)
            }
            Locale::Uk => {
                let also = if s.also { "також " } else { "" };
                let which = match (s.which, s.hand) {
                    (Some(RingHand::Left), "hand") => "лівої ",
                    (Some(RingHand::Right), "hand") => "правої ",
                    _ => "",
                };
                format!("З {which}{} {also}вислизає: {}.", from_uk(s.hand), s.what)
            }
        }
    }
}
