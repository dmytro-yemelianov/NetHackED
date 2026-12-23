//! The lines the shops' last card found missing (Q4): the keeper who minds his weapon or
//! gives his name, the watch that sees a crime, the way out of a new statue.

use nethacked_types::Locale;

use crate::monnam::{pronoun_gender, MonsterView};
use crate::objnam::{xname, ObjView};
use crate::Messages;

impl Messages {
    /// C `ready_weapon` (wield.c:265): `who` is `shkname`.
    pub fn be_careful_with_my(who: &str, wep: &ObjView, locale: Locale) -> String {
        let wep = xname(wep, locale);
        match locale {
            Locale::En => format!("{who} says \"You be careful with my {wep}!\""),
            Locale::Uk => format!("{who} каже: «Обережніше з моїм товаром ({wep})!»"),
        }
    }

    /// C `ready_weapon` (wield.c:270): the keeper cannot be heard, or cannot
    /// speak; `shk` is he for `mhis`.
    pub fn apprehensive_about_wielding(
        who: &str,
        shk: &MonsterView,
        wep: &ObjView,
        locale: Locale,
    ) -> String {
        let wep = xname(wep, locale);
        match locale {
            Locale::En => {
                let his = pronoun_gender(shk, false).his(locale);
                format!("{who} looks apprehensive about your wielding {his} {wep}.")
            }
            Locale::Uk => {
                format!("{who} занепокоєно дивиться на свій товар у ваших руках ({wep}).")
            }
        }
    }

    /// C `do_mgivenname` (do_name.c:273), with the quotes of `verbalize`.
    pub fn shk_im_not(who: &str, name: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("\"I'm {who}, not {name}.\""),
            Locale::Uk => format!("«Моє ім'я {who}, а не {name}.»"),
        }
    }

    /// C `peacefuls_respond` (mon.c:4184), with the quotes of `verbalize`.
    pub fn watch_halt(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "\"Halt!  You're under arrest!\"",
            Locale::Uk => "«Стій! Тебе заарештовано!»",
        }
    }

    /// C `monstone` (mon.c:3369): the hero leaves a digester turned to stone; `jump` is
    /// `u_locomotion("jump")`.
    pub fn through_an_opening(jump: &str, statue: &ObjView, locale: Locale) -> String {
        let statue = xname(statue, locale);
        match locale {
            Locale::En => format!("You {jump} through an opening in the new {statue}."),
            Locale::Uk => format!("Ви вибираєтеся назовні крізь отвір ({statue})."),
        }
    }
}
