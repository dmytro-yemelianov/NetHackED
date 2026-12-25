//! The lines of gas clouds (region.c), card R1, with their dialogues of
//! timeout.c and what `:` and `;` say of them.

use crate::monnam::{monnam_cap, MonsterView};
use crate::{an, Locale, Messages};

fn pick(locale: Locale, en: &'static str, uk: &'static str) -> &'static str {
    match locale {
        Locale::En => en,
        Locale::Uk => uk,
    }
}

impl Messages {
    /// C `run_regions` (region.c).
    pub fn cloud_around_you_dissipates(locale: Locale) -> &'static str {
        pick(
            locale,
            "The gas cloud around you dissipates.",
            "Хмара газу навколо вас розсіюється.",
        )
    }

    /// C `run_regions` (region.c) with `You_see`, whose opening is `you_see`.
    pub fn clouds_dissipate(you_see: &str, seen: usize, locale: Locale) -> String {
        let what = match (locale, seen) {
            (Locale::En, 1) => "a gas cloud dissipate.",
            (Locale::En, _) => "some gas clouds dissipate.",
            (Locale::Uk, 1) => "як розсіюється хмара газу.",
            (Locale::Uk, _) => "як розсіюються хмари газу.",
        };
        format!("{you_see} {what}")
    }

    /// C `inside_gas_cloud` (region.c), "Something" of `makeplural(LUNG)`.
    pub fn burning_your_lungs(lungs: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Something is burning your {lungs}!"),
            Locale::Uk => "Щось обпікає вам легені!".into(),
        }
    }

    /// C `inside_gas_cloud` (region.c); C `nh_timeout` (timeout.c).
    pub fn cough_and_spit_blood(locale: Locale) -> &'static str {
        pick(
            locale,
            "You cough and spit blood!",
            "Ви кашляєте й плюєте кров'ю!",
        )
    }

    /// C `inside_gas_cloud` (region.c): the hero resists poison.
    pub fn you_cough(locale: Locale) -> &'static str {
        pick(locale, "You cough!", "Ви кашляєте!")
    }

    /// C `nh_timeout` (timeout.c): her magical breathing ends in the gas and
    /// she resists poison.
    pub fn you_cough_a_little(locale: Locale) -> &'static str {
        pick(locale, "You cough.", "Ви кашляєте.")
    }

    /// C `inside_gas_cloud` (region.c): "The hill orc coughs!"
    pub fn mon_coughs(who: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(who, locale);
        match locale {
            Locale::En => format!("{who} coughs!"),
            Locale::Uk => format!("{who} кашляє!"),
        }
    }

    /// C `make_gas_cloud` (region.c).
    pub fn enveloped_in_cloud(poison: bool, locale: Locale) -> &'static str {
        match (locale, poison) {
            (Locale::En, true) => "You are enveloped in a cloud of noxious gas!",
            (Locale::En, false) => "You are enveloped in a cloud of steam!",
            (Locale::Uk, true) => "Вас огортає хмара шкідливого газу!",
            (Locale::Uk, false) => "Вас огортає хмара пари!",
        }
    }

    /// C `region_safety` (region.c).
    pub fn able_to_breathe(locale: Locale) -> &'static str {
        pick(
            locale,
            "You feel able to breathe.",
            "Ви відчуваєте, що можете дихати.",
        )
    }

    /// C `region_safety` (region.c).
    pub fn enveloping_cloud_dissipates(locale: Locale) -> &'static str {
        pick(
            locale,
            "The gas cloud enveloping you dissipates.",
            "Хмара газу, що огортає вас, розсіюється.",
        )
    }

    /// C `region_safety` (region.c).
    pub fn cloud_has_dissipated(locale: Locale) -> &'static str {
        pick(
            locale,
            "The gas cloud has dissipated.",
            "Хмара газу розсіялася.",
        )
    }

    /// C `phaze_texts[SIZE - i]` (timeout.c), for the last `i`.
    pub fn phaze_text(i: u32, locale: Locale) -> Option<&'static str> {
        Some(match i {
            2 => pick(
                locale,
                "You start to feel bloated.",
                "Ви починаєте відчувати, що роздулися.",
            ),
            1 => pick(
                locale,
                "You are feeling rather flabby.",
                "Ви почуваєтеся доволі обм'яклими.",
            ),
            _ => return None,
        })
    }

    /// C `region_texts[SIZE - i]` (timeout.c), for the last `i`.
    pub fn breath_text(i: u32, locale: Locale) -> Option<&'static str> {
        Some(match i {
            2 => pick(
                locale,
                "You seem to have some trouble breathing.",
                "Здається, вам важкувато дихати.",
            ),
            1 => pick(
                locale,
                "The air here seems foul.",
                "Повітря тут здається смердючим.",
            ),
            _ => return None,
        })
    }

    /// C `Amulet_on` (do_wear.c): magical breathing, put on in the gas.
    pub fn no_longer_bothered_by_gas(locale: Locale) -> &'static str {
        pick(
            locale,
            "You are no longer bothered by the poison gas.",
            "Отруйний газ вас більше не турбує.",
        )
    }

    /// C `look_here` (invent.c): "There is a poison gas cloud and a web
    /// here."; `trap` is "" without one.
    pub fn cloud_is_here(poison: bool, trap: &str, locale: Locale) -> String {
        let cloud = match (locale, poison) {
            (Locale::En, true) => "a poison gas cloud",
            (Locale::En, false) => "a vapor cloud",
            (Locale::Uk, true) => "хмара отруйного газу",
            (Locale::Uk, false) => "хмара пари",
        };
        match (locale, trap) {
            (Locale::En, "") => format!("There is {cloud} here."),
            (Locale::En, _) => format!("There is {cloud} and {} here.", an(trap)),
            (Locale::Uk, "") => format!("Тут є {cloud}."),
            (Locale::Uk, _) => format!("Тут є {cloud} і {trap}."),
        }
    }

    /// C `mhidden_description` (pager.c) with `MHID_REGION`.
    pub fn in_a_cloud(poison: bool, locale: Locale) -> &'static str {
        match (locale, poison) {
            (Locale::En, true) => ", in a cloud of poison gas",
            (Locale::En, false) => ", in a cloud of vapor",
            (Locale::Uk, true) => ", у хмарі отруйного газу",
            (Locale::Uk, false) => ", у хмарі пари",
        }
    }

    /// C `visible_region_summary` (region.c): the heading.
    pub fn visible_regions(locale: Locale) -> &'static str {
        pick(locale, "Visible regions", "Видимі області")
    }

    /// C `visible_region_summary` (region.c): what a cloud is made of.
    pub fn region_type(damage: i32, locale: Locale) -> String {
        match (locale, damage) {
            (Locale::En, 0) => "vapor".to_string(),
            (Locale::En, _) => format!("poison gas ({damage})"),
            (Locale::Uk, 0) => "пара".to_string(),
            (Locale::Uk, _) => format!("отруйний газ ({damage})"),
        }
    }
}
