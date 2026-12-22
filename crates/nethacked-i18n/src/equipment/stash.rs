//! What C pickup.c `in_container` says when the hero puts an object into a
//! container: its refusals and the bag of holding that blows up.

use nethacked_types::Locale;

use crate::grammar::{cap_the, the};
use crate::Messages;

impl Messages {
    /// C `in_container` (pickup.c:2571): the container into itself.
    pub fn topological_exercise(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "That would be an interesting topological exercise.",
            Locale::Uk => "Це була б цікава топологічна вправа.",
        }
    }

    /// C `in_container` (pickup.c:2579): a cursed loadstone, `plur(quan)`.
    pub fn stone_wont_leave(plural: bool, locale: Locale) -> &'static str {
        match (locale, plural) {
            (Locale::En, false) => "The stone won't leave your person.",
            (Locale::En, true) => "The stones won't leave your person.",
            (Locale::Uk, false) => "Камінь не хоче вас полишати.",
            (Locale::Uk, true) => "Камені не хочуть вас полишати.",
        }
    }

    /// C `in_container` (pickup.c:2589): the Amulet, the Candelabrum, the
    /// Bell or the Book; `xname` is the object's, under `The`.
    pub fn cannot_be_confined(xname: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{} cannot be confined in such trappings.", cap_the(xname)),
            Locale::Uk => format!("{xname}: це не замкнути в такому вмістилищі."),
        }
    }

    /// C `in_container` (pickup.c:2620): "You cannot fit %s into %s." of a
    /// box, a boulder or a big statue; both are `xname`s, under `the`.
    pub fn cannot_fit_into(obj: &str, container: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You cannot fit {} into {}.", the(obj), the(container)),
            Locale::Uk => format!("Ви не можете вмістити {obj} сюди: {container}."),
        }
    }

    /// C `in_container` (pickup.c:2662): a bag of holding blows up; `doname`
    /// is the object put in.
    pub fn blasted_by_magical_explosion(doname: &str, locale: Locale) -> String {
        match locale {
            Locale::En => {
                format!("As you put {doname} inside, you are blasted by a magical explosion!")
            }
            Locale::Uk => {
                format!("Щойно ви кладете {doname} всередину, вас вражає магічний вибух!")
            }
        }
    }
}
