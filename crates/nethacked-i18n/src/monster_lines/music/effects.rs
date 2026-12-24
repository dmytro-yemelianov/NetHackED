//! What the music does to monsters and to the ground (music.c).

use super::pick;
use crate::monnam::{a_monnam, a_monnam_cap, monnam_cap, victim_nam, MonsterView};
use crate::{Alignment, Locale, Messages};

impl Messages {
    /// A snake sways; `noticed` when the hero did not see it before, `quieter`
    /// when it was hostile.
    // C: music.c charm_snakes
    pub fn snake_sways(
        snake: &MonsterView,
        noticed: bool,
        quieter: bool,
        locale: Locale,
    ) -> String {
        if noticed {
            let who = a_monnam(snake, locale);
            return pick(
                locale,
                format!("You notice {who}, swaying with the music."),
                format!("Ви помічаєте, що до музики погойдується {who}."),
            );
        }
        let who = monnam_cap(snake, locale);
        let (now, uk) = match quieter {
            true => (", and now seems quieter", " і тепер здається спокійнішою"),
            false => ("", ""),
        };
        pick(
            locale,
            format!("{who} freezes, then sways with the music{now}."),
            format!("{who} завмирає, а тоді погойдується до музики{uk}."),
        )
    }

    // C: music.c calm_nymphs
    pub fn nymph_listens(nymph: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(nymph, locale);
        pick(
            locale,
            format!("{who} listens cheerfully to the music, then seems quieter."),
            format!("{who} радо слухає музику, а тоді здається спокійнішою."),
        )
    }

    // C: music.c do_pit
    pub fn kadoom_chasm(below_you: bool, locale: Locale) -> &'static str {
        match (locale, below_you) {
            (Locale::En, true) => "KADOOM!  The boulder falls into a chasm below you!",
            (Locale::En, false) => "KADOOM!  The boulder falls into a chasm!",
            (Locale::Uk, true) => "БА-БАХ!  Валун падає в прірву під вами!",
            (Locale::Uk, false) => "БА-БАХ!  Валун падає в прірву!",
        }
    }

    // C: music.c do_pit
    pub fn mon_falls_into_a_chasm(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        pick(
            locale,
            format!("{who} falls into a chasm!"),
            format!("{who} падає в прірву!"),
        )
    }

    /// `you` is the opening of `You_hear`.
    // C: music.c do_pit
    pub fn a_scream(you: &str, locale: Locale) -> String {
        pick(locale, format!("{you} a scream!"), format!("{you} крик!"))
    }

    /// The fall killed it; `None` when the hero does not see it.
    // C: music.c do_pit
    pub fn chasm_destroys(mon: Option<&MonsterView>, locale: Locale) -> String {
        let Some(mon) = mon else {
            return pick(locale, "It is destroyed!", "Його знищено!");
        };
        let who = victim_nam(mon, locale);
        pick(
            locale,
            format!("You destroy {who}!"),
            format!("Ви знищуєте: {who}!"),
        )
    }

    // C: music.c do_pit
    pub fn your_chain_breaks(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Your chain breaks!",
            Locale::Uk => "Ваш ланцюг рветься!",
        }
    }

    // C: music.c do_pit
    pub fn a_chasm_opens_up(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "A chasm opens up under you!",
            Locale::Uk => "Під вами розверзається прірва!",
        }
    }

    // C: music.c do_pit
    pub fn you_fall_into_a_chasm(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You fall into a chasm!",
            Locale::Uk => "Ви падаєте в прірву!",
        }
    }

    // C: music.c do_pit
    pub fn jostled_around(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You are jostled around violently!",
            Locale::Uk => "Вас несамовито трясе на всі боки!",
        }
    }

    // C: music.c do_earthquake
    pub fn shaken_loose(mon: &MonsterView, locale: Locale) -> String {
        let who = a_monnam_cap(mon, locale);
        pick(
            locale,
            format!("{who} is shaken loose from the ceiling!"),
            format!("{who} від струсу зривається зі стелі!"),
        )
    }

    /// `you` is the opening of `You_hear`.
    // C: music.c do_earthquake
    pub fn a_thump(you: &str, locale: Locale) -> String {
        pick(locale, format!("{you} a thump."), format!("{you} гупання."))
    }

    /// What stood there goes down: `what` is C's word for it, with its verb.
    // C: music.c do_earthquake
    pub fn falls_into_a_chasm(what: Topples, locale: Locale) -> &'static str {
        match (locale, what) {
            (Locale::En, Topples::Fountain) => "The fountain falls into a chasm.",
            (Locale::En, Topples::Sink) => "The kitchen sink falls into a chasm.",
            (Locale::En, Topples::Headstone) => "The headstone topples into a chasm.",
            (Locale::En, Topples::Throne) => "The throne falls into a chasm.",
            (Locale::Uk, Topples::Fountain) => "Фонтан падає в прірву.",
            (Locale::Uk, Topples::Sink) => "Кухонна раковина падає в прірву.",
            (Locale::Uk, Topples::Headstone) => "Надгробок перекидається в прірву.",
            (Locale::Uk, Topples::Throne) => "Трон падає в прірву.",
        }
    }

    /// `align` is C's `align_str`, in the language of the line.
    // C: music.c do_earthquake
    pub fn altar_falls_into_a_chasm(align: Alignment, locale: Locale) -> String {
        let (en, uk) = match align {
            Alignment::Chaotic => ("chaotic", "Хаотичний"),
            Alignment::Neutral => ("neutral", "Нейтральний"),
            Alignment::Lawful => ("lawful", "Праведний"),
            _ => ("unaligned", "Безбожний"),
        };
        pick(
            locale,
            format!("The {en} altar falls into a chasm."),
            format!("{uk} вівтар падає в прірву."),
        )
    }

    // C: music.c do_earthquake
    pub fn secret_corridor_revealed(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "A secret corridor is revealed.",
            Locale::Uk => "Відкривається потаємний коридор.",
        }
    }

    // C: music.c do_earthquake
    pub fn secret_door_revealed(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "A secret door is revealed.",
            Locale::Uk => "Відкриваються потаємні двері.",
        }
    }

    // C: music.c do_earthquake
    pub fn door_collapses(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "The door collapses.",
            Locale::Uk => "Двері обвалюються.",
        }
    }

    // C: music.c do_improvisation, generic_lvl_desc
    pub fn level_is_shaking(place: ShakenPlace, locale: Locale) -> String {
        let (en, uk) = match place {
            ShakenPlace::Astral => ("astral plane", "Увесь астральний план"),
            ShakenPlace::Plane => ("plane", "Увесь план"),
            ShakenPlace::Sanctum => ("sanctum", "Усе святилище"),
            ShakenPlace::Puzzle => ("puzzle", "Уся головоломка"),
            ShakenPlace::Tower => ("tower", "Уся вежа"),
            ShakenPlace::Dungeon => ("dungeon", "Усе підземелля"),
        };
        pick(
            locale,
            format!("The entire {en} is shaking around you!"),
            format!("{uk} трясеться навколо вас!"),
        )
    }

    // C: zap.c zapyourself
    pub fn horn_on_herself(cold: bool, resists: bool, feels: &str, locale: Locale) -> String {
        match (cold, resists) {
            (false, true) => pick(
                locale,
                format!("{feels} rather warm."),
                format!("{feels} тепло."),
            ),
            (false, false) => pick(
                locale,
                "You've set yourself afire!",
                "Ви підпалили самі себе!",
            ),
            (true, true) => pick(
                locale,
                format!("{feels} a little chill."),
                format!("{feels} легкий холодок."),
            ),
            (true, false) => pick(
                locale,
                "You imitate a popsicle!",
                "Ви вдаєте з себе морозиво на паличці!",
            ),
        }
    }
}

/// What an earthquake drops into a pit, but for an altar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Topples {
    Fountain,
    Sink,
    Headstone,
    Throne,
}

/// C `generic_lvl_desc()`: where the drum is heard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShakenPlace {
    Astral,
    Plane,
    Sanctum,
    Puzzle,
    Tower,
    Dungeon,
}
