//! The texts of what the hero throws up and gets on her face (C
//! `dothrow.c` `toss_up`), and of the shopkeeper who snatches a pick.

use nethacked_types::Locale;

use crate::grammar::the;
use crate::monnam::{monnam_cap, MonsterView};
use crate::objnam::{xname, ObjView};
use crate::Messages;

impl Messages {
    /// C `throwit` (dothrow.c:1811): "Asidonhopo snatches up the pick-axe."
    pub fn snatches_up(mon: &MonsterView, o: &ObjView, locale: Locale) -> String {
        match locale {
            Locale::En => format!(
                "{} snatches up {}.",
                monnam_cap(mon, locale),
                the(&xname(o, locale))
            ),
            Locale::Uk => format!("{} хапає {}.", monnam_cap(mon, locale), xname(o, locale)),
        }
    }

    /// C `toss_up` (dothrow.c:1319): "You've got it all over your face!"
    pub fn toss_up_face(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You've got it all over your face!",
            Locale::Uk => "Воно у вас по всьому обличчю!",
        }
    }

    /// C `toss_up` (dothrow.c:1322): "It blinds you!"
    pub fn toss_up_blinds(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "It blinds you!",
            Locale::Uk => "Воно вас засліплює!",
        }
    }
}
