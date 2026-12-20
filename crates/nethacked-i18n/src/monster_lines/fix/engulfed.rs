//! The lines of a zap from inside an engulfer that card Q2 ported (C
//! zap.c `bhitm` and `release_hold`, dig.c `zap_dig`).

use nethacked_types::Locale;

use crate::monnam::{mon_nam, monnam_cap, MonsterView};
use crate::Inside;
use crate::Messages;

impl Messages {
    /// C `zap_dig` (dig.c:1573): "You pierce the purple worm's stomach
    /// wall!"
    pub fn pierce_engulfer_wall(mon: &MonsterView, inside: Inside, locale: Locale) -> String {
        let inside = Messages::engulfer_inside(mon, inside, locale);
        match locale {
            Locale::En => format!("You pierce {inside} wall!"),
            Locale::Uk => format!("Ви пробиваєте стінку — {inside}!"),
        }
    }

    /// C `bhitm` (zap.c:227-228): a wand of slow monster tears a whirly
    /// engulfer apart.
    pub fn disrupt_engulfer(mon: &MonsterView, locale: Locale) -> [String; 2] {
        let who = mon_nam(mon, locale);
        match locale {
            Locale::En => [
                format!("You disrupt {who}!"),
                "A huge hole opens up...".to_string(),
            ],
            Locale::Uk => [
                format!("Ви розриваєте {who}!"),
                "Відкривається величезна діра...".to_string(),
            ],
        }
    }

    /// C `release_hold` (zap.c:587-589): an engulfer that digests lets
    /// the hero out; blind, she feels it.
    pub fn engulfer_opens_mouth(mon: &MonsterView, blind: bool, locale: Locale) -> String {
        match (locale, blind) {
            (Locale::En, false) => format!("{} opens its mouth!", monnam_cap(mon, locale)),
            (Locale::En, true) => "You feel a sudden rush of air!".to_string(),
            (Locale::Uk, false) => format!("{} розкриває пащу!", monnam_cap(mon, locale)),
            (Locale::Uk, true) => "Ви відчуваєте раптовий порив повітря!".to_string(),
        }
    }
}
