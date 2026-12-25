//! The lines of holding, wrapping and digesting (card E1): C uhitm.c
//! `mhitm_ad_stck`, `mhitm_ad_wrap`, `mhitm_ad_dgst`.

use nethacked_types::Locale;

use crate::grammar::s_suffix;
use crate::monnam::{mon_nam, monnam_cap, some_mon_nam, some_monnam_cap, y_monnam, MonsterView};
use crate::Messages;

impl Messages {
    /// C `mhitm_ad_stck` (uhitm.c:3319): a barbed devil hero.
    pub fn barbs_stick_to(mon: &MonsterView, locale: Locale) -> String {
        let whom = y_monnam(mon, locale);
        match locale {
            Locale::En => format!("Your barbs stick to {whom}!"),
            Locale::Uk => format!("Ваші колючки впиваються в {whom}!"),
        }
    }

    /// C `mhitm_ad_wrap` (uhitm.c:3353): "You coil yourself around the
    /// newt!" (`coil`), else "swing".
    pub fn wrap_yourself_around(mon: &MonsterView, coil: bool, locale: Locale) -> String {
        let whom = mon_nam(mon, locale);
        match (locale, coil) {
            (Locale::En, true) => format!("You coil yourself around {whom}!"),
            (Locale::En, false) => format!("You swing yourself around {whom}!"),
            (Locale::Uk, true) => format!("Ви обвиваєтеся кільцями навколо {whom}!"),
            (Locale::Uk, false) => format!("Ви обкручуєтеся навколо {whom}!"),
        }
    }

    /// C `mhitm_ad_wrap` (uhitm.c:3360).
    pub fn you_drown(mon: &MonsterView, locale: Locale) -> String {
        let whom = mon_nam(mon, locale);
        match locale {
            Locale::En => format!("You drown {whom}..."),
            Locale::Uk => format!("Ви топите {whom}..."),
        }
    }

    /// C `mhitm_ad_wrap` (uhitm.c:3363).
    pub fn mon_being_crushed(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} is being crushed."),
            Locale::Uk => format!("{who}: розчавлюється."),
        }
    }

    /// C `mhitm_ad_wrap` (uhitm.c:3367-3371): "You brush against the newt."
    /// (`part` `None`: a coiling hero who did not miss), else "You brush
    /// against the newt's leg." or "tail" (`Some(true)`). `leg` is its
    /// `mbodypart`.
    pub fn you_brush_against(
        mon: &MonsterView,
        part: Option<bool>,
        leg: &str,
        locale: Locale,
    ) -> String {
        let whom = mon_nam(mon, locale);
        match (locale, part) {
            (Locale::En, None) => format!("You brush against {whom}."),
            (Locale::En, Some(tail)) => {
                let part = if tail { "tail" } else { leg };
                format!("You brush against {} {part}.", s_suffix(&whom))
            }
            (Locale::Uk, None) => format!("Ви зачіпаєте {whom}."),
            (Locale::Uk, Some(tail)) => {
                let part = if tail { "хвіст" } else { "ногу" };
                format!("Ви зачіпаєте {part} ({whom}).")
            }
        }
    }

    /// C `mhitm_ad_wrap` (uhitm.c:3384-3386): "The python coils itself
    /// around you!" (`coil`), else "swings".
    pub fn wraps_itself_around_you(mon: &MonsterView, coil: bool, locale: Locale) -> String {
        let who = some_monnam_cap(mon, locale);
        match (locale, coil) {
            (Locale::En, true) => format!("{who} coils itself around you!"),
            (Locale::En, false) => format!("{who} swings itself around you!"),
            (Locale::Uk, true) => format!("{who} обвивається кільцями навколо вас!"),
            (Locale::Uk, false) => format!("{who} обкручується навколо вас!"),
        }
    }

    /// C `mhitm_ad_wrap` (uhitm.c:3396).
    pub fn drowns_you(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} drowns you..."),
            Locale::Uk => format!("{who} топить вас..."),
        }
    }

    /// C `mhitm_ad_wrap` (uhitm.c:3409, 3412): "The python brushes against
    /// you." (`coil`), else "against your leg".
    // not modelled: body_part(LEG) of a polymorphed form (M7)
    pub fn brushes_against_you(mon: &MonsterView, coil: bool, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match (locale, coil) {
            (Locale::En, true) => format!("{who} brushes against you."),
            (Locale::En, false) => format!("{who} brushes against your leg."),
            (Locale::Uk, true) => format!("{who} зачіпає вас."),
            (Locale::Uk, false) => format!("{who} зачіпає вашу ногу."),
        }
    }

    /// C `mhitm_ad_wrap` (uhitm.c:3424).
    pub fn brushes_against(magr: &MonsterView, mdef: &MonsterView, locale: Locale) -> String {
        let (who, whom) = (some_monnam_cap(magr, locale), some_mon_nam(mdef, locale));
        match locale {
            Locale::En => format!("{who} brushes against {whom}."),
            Locale::Uk => format!("{who} зачіпає {whom}."),
        }
    }

    /// C `mhitm_ad_dgst` (uhitm.c:4513-4518): what swallowing a Rider does;
    /// `rider` 0 Famine, 1 Pestilence, 2 Death.
    pub fn rider_swallowed(mon: &MonsterView, rider: u8, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        let (en, uk) = match rider {
            0 => (
                "belches feebly, shrivels up and dies",
                "кволо відригує, зсихається і гине",
            ),
            1 => (
                "coughs spasmodically and collapses",
                "судомно кашляє і падає",
            ),
            _ => (
                "vomits violently and drops dead",
                "бурхливо блює і падає замертво",
            ),
        };
        match locale {
            Locale::En => format!("{who} {en}!"),
            Locale::Uk => format!("{who} {uk}!"),
        }
    }
}
