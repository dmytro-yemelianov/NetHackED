//! The lines of the traps of water, fire and magic (C trap.c
//! `trapeffect_rust_trap`, `trapeffect_fire_trap`, `dofiretrap`,
//! `trapeffect_magic_trap`, `domagictrap`, `trapeffect_anti_magic`,
//! `drain_en`).

use nethacked_types::Locale;

use super::{part_uk, pick};
use crate::equipment::surface_uk;
use crate::grammar::the;
use crate::monnam::{mon_nam, monnam_cap, MonsterView};
use crate::Messages;

/// C trap.c:80.
const A_GUSH_OF_WATER_HITS: &str = "A gush of water hits";
const WATER_UK: &str = "Струмінь води б'є";

/// Where the gush of a rust trap hits: C's `rn2(5)`, with the name of
/// `mbodypart`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gush {
    /// `case 0`, `HEAD`.
    Head(&'static str),
    /// `case 1`, the left `ARM`.
    Left(&'static str),
    /// `case 2`, the right `ARM`.
    Right(&'static str),
    /// `default`: the body.
    Body,
}

/// What a hero feels in an anti-magic field (trap.c:2378-2380).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lethargy {
    Torpid,
    Lethargic,
    Sluggish,
}

/// Whose homeland the hero longs for (trap.c:4405-4418).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Homesick {
    /// On the quest's home level; "oddly" for a woman.
    Prodigal {
        oddly: bool,
    },
    /// She hallucinates.
    Cleveland,
    Near,
    Distant,
}

impl Messages {
    /// C `trapeffect_rust_trap` (trap.c:1612-1629).
    pub fn gush_hits_you(at: Gush, locale: Locale) -> String {
        let en = A_GUSH_OF_WATER_HITS;
        match (locale, at) {
            (Locale::En, Gush::Head(head)) => format!("{en} you on the {head}!"),
            (Locale::En, Gush::Left(arm)) => format!("{en} your left {arm}!"),
            (Locale::En, Gush::Right(arm)) => format!("{en} your right {arm}!"),
            (Locale::En, Gush::Body) => format!("{en} you!"),
            (Locale::Uk, Gush::Head(head)) => format!("{WATER_UK} вас у {}!", part_uk(head)),
            (Locale::Uk, Gush::Left(arm)) => format!("{WATER_UK} вас у ліву {}!", part_uk(arm)),
            (Locale::Uk, Gush::Right(arm)) => format!("{WATER_UK} вас у праву {}!", part_uk(arm)),
            (Locale::Uk, Gush::Body) => format!("{WATER_UK} вас!"),
        }
    }

    /// C `trapeffect_rust_trap` (trap.c:1667-1696): `%s's left %s`, no
    /// `s_suffix`.
    pub fn gush_hits_mon(mon: &MonsterView, at: Gush, locale: Locale) -> String {
        let (who, en) = (mon_nam(mon, locale), A_GUSH_OF_WATER_HITS);
        match (locale, at) {
            (Locale::En, Gush::Head(head)) => format!("{en} {who} on the {head}!"),
            (Locale::En, Gush::Left(arm)) => format!("{en} {who}'s left {arm}!"),
            (Locale::En, Gush::Right(arm)) => format!("{en} {who}'s right {arm}!"),
            (Locale::En, Gush::Body) => format!("{en} {who}!"),
            (Locale::Uk, Gush::Head(part) | Gush::Left(part) | Gush::Right(part)) => {
                format!("{WATER_UK} у {}: {who}!", part_uk(part))
            }
            (Locale::Uk, Gush::Body) => format!("{WATER_UK}: {who}!"),
        }
    }

    /// C `trapeffect_rust_trap` (trap.c:1650): an iron golem.
    pub fn covered_with_rust(locale: Locale) -> &'static str {
        pick(locale, "You are covered with rust!", "Вас укриває іржа!")
    }

    /// C `trapeffect_rust_trap` (trap.c:1717): `saved` starts only.
    pub fn mon_falls_to_pieces(mon: &MonsterView, saved: bool, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match (locale, saved) {
            (Locale::En, false) => format!("{who} falls to pieces!"),
            (Locale::En, true) => format!("{who} starts to fall to pieces!"),
            (Locale::Uk, false) => format!("{who} розсипається на шматки!"),
            (Locale::Uk, true) => format!("{who} починає розсипатися на шматки!"),
        }
    }

    /// C `trapeffect_fire_trap` (trap.c:1747): `surface` is C's.
    pub fn flame_under_mon(mon: &MonsterView, surface: &str, locale: Locale) -> String {
        let who = mon_nam(mon, locale);
        match locale {
            Locale::En => format!("A tower of flame erupts from the {surface} under {who}!"),
            Locale::Uk => format!("Вогняний стовп виривається під {who}!"),
        }
    }

    /// C `trapeffect_fire_trap` (trap.c:1752): the rest of `You_see`.
    pub fn see_flame_erupt(you: &str, surface: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{you} a tower of flame erupt from the {surface}!"),
            Locale::Uk => format!("{you}, як виривається вогняний стовп!"),
        }
    }

    /// C `trapeffect_fire_trap` (trap.c:1758).
    pub fn mon_is_uninjured(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} is uninjured."),
            Locale::Uk => format!("{who} не зазнає шкоди."),
        }
    }

    /// C `trapeffect_fire_trap` (trap.c:1809).
    pub fn smell_smoke(locale: Locale) -> &'static str {
        pick(locale, "You smell smoke.", "Ви чуєте запах диму.")
    }

    /// C `dofiretrap` (trap.c:4247): `from` is the box's `xname` or the
    /// `surface`; `boxed` tells which.
    pub fn steamy_bubbles(from: &str, boxed: bool, locale: Locale) -> String {
        match locale {
            Locale::En => format!("A cascade of steamy bubbles erupts from {}!", the(from)),
            Locale::Uk if boxed => format!("Вируючі бульбашки пари виходять звідси: {from}!"),
            Locale::Uk => format!("Бульбашки пари вирують у {}!", surface_uk(from)),
        }
    }

    /// C `dofiretrap` (trap.c:4255): a box "bursts", a floor "erupts".
    pub fn flame_erupts(from: &str, boxed: bool, locale: Locale) -> String {
        match (locale, boxed) {
            (Locale::En, true) => format!("A tower of flame bursts from {}!", the(from)),
            (Locale::En, false) => format!("A tower of flame erupts from {}!", the(from)),
            (Locale::Uk, true) => format!("Вогняний стовп вибухає звідси: {from}!"),
            (Locale::Uk, false) => {
                format!("Вогняний стовп спалахує на {}!", surface_uk(from))
            }
        }
    }

    /// C `dofiretrap` (trap.c:4249, 4301).
    pub fn you_are_uninjured(locale: Locale) -> &'static str {
        pick(locale, "You are uninjured.", "Ви не зазнали шкоди.")
    }

    /// C `dofiretrap` (trap.c:4311).
    pub fn smell_paper_burning(locale: Locale) -> &'static str {
        pick(
            locale,
            "You smell paper burning.",
            "Ви чуєте запах паленого паперу.",
        )
    }

    /// C `trapeffect_magic_trap` (trap.c:2304, 2306).
    pub fn magical_explosion(absorbs: bool, locale: Locale) -> &'static str {
        match (locale, absorbs) {
            (Locale::En, false) => "You are caught in a magical explosion!",
            (Locale::En, true) => "Your body absorbs some of the magical energy!",
            (Locale::Uk, false) => "Вас накриває магічний вибух!",
            (Locale::Uk, true) => "Ваше тіло вбирає частину магічної енергії!",
        }
    }

    /// C `domagictrap` (trap.c:4330).
    pub fn momentarily_blinded(locale: Locale) -> &'static str {
        pick(
            locale,
            "You are momentarily blinded by a flash of light!",
            "Спалах світла на мить засліплює вас!",
        )
    }

    /// C `domagictrap` (trap.c:4335): the rest of `You_see`.
    pub fn see_flash_of_light(you: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{you} a flash of light!"),
            Locale::Uk => format!("{you} спалах світла!"),
        }
    }

    /// C `domagictrap` (trap.c:4341, 4346): a roar for who hears, the rest
    /// of `You_hear`; `None` for the deaf.
    pub fn deafening_roar(you: Option<&str>, locale: Locale) -> String {
        match (locale, you) {
            (Locale::En, Some(you)) => format!("{you} a deafening roar!"),
            (Locale::En, None) => "You feel rankled.".into(),
            (Locale::Uk, Some(you)) => format!("{you} оглушливе ревіння!"),
            (Locale::Uk, None) => "Ви відчуваєте роздратування.".into(),
        }
    }

    /// C `domagictrap` (trap.c:4365): the rest of `You_hear`.
    pub fn hear_low_hum(you: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{you} a low hum."),
            Locale::Uk => format!("{you} низьке гудіння."),
        }
    }

    /// C `domagictrap` (trap.c:4372, 4374).
    pub fn see_yourself_again(see_invisible: bool, locale: Locale) -> &'static str {
        match (locale, see_invisible) {
            (Locale::En, false) => "You can see yourself again!",
            (Locale::En, true) => "You can't see through yourself anymore.",
            (Locale::Uk, false) => "Ви знову бачите себе!",
            (Locale::Uk, true) => "Ви більше не бачите крізь себе.",
        }
    }

    /// C `domagictrap` (trap.c:4378): "obvious" as the intrinsic goes.
    pub fn feel_more_obvious(obvious: bool, locale: Locale) -> &'static str {
        match (locale, obvious) {
            (Locale::En, true) => "You feel a little more obvious now.",
            (Locale::En, false) => "You feel a little more hidden now.",
            (Locale::Uk, true) => "Тепер ви почуваєтеся трохи помітнішими.",
            (Locale::Uk, false) => "Тепер ви почуваєтеся трохи прихованішими.",
        }
    }

    /// C `domagictrap` (trap.c:4390): `spine` is `body_part(SPINE)`.
    pub fn shiver_runs(spine: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("A shiver runs up and down your {spine}!"),
            Locale::Uk => "По вашій спині пробігає дрож!".into(),
        }
    }

    /// C `domagictrap` (trap.c:4393): the rest of `You_hear`.
    pub fn hear_howling(you: &str, hallu: bool, locale: Locale) -> String {
        match (locale, hallu) {
            (Locale::En, true) => format!("{you} the moon howling at you."),
            (Locale::En, false) => format!("{you} distant howling."),
            (Locale::Uk, true) => format!("{you}, як на вас виє місяць."),
            (Locale::Uk, false) => format!("{you} далеке виття."),
        }
    }

    /// C `domagictrap` (trap.c:4397-4413).
    pub fn yearning(what: Homesick, locale: Locale) -> &'static str {
        match (locale, what) {
            (Locale::En, Homesick::Prodigal { oddly: true }) => {
                "You feel oddly like the prodigal son."
            }
            (Locale::En, Homesick::Prodigal { oddly: false }) => "You feel like the prodigal son.",
            (Locale::En, Homesick::Cleveland) => "You suddenly yearn for Cleveland.",
            (Locale::En, Homesick::Near) => "You suddenly yearn for your nearby homeland.",
            (Locale::En, Homesick::Distant) => "You suddenly yearn for your distant homeland.",
            (Locale::Uk, Homesick::Prodigal { oddly: true }) => {
                "Дивно, але ви почуваєтеся блудним сином."
            }
            (Locale::Uk, Homesick::Prodigal { oddly: false }) => "Ви почуваєтеся блудним сином.",
            (Locale::Uk, Homesick::Cleveland) => "Вас раптом тягне до Клівленда.",
            (Locale::Uk, Homesick::Near) => "Вас раптом тягне на близьку батьківщину.",
            (Locale::Uk, Homesick::Distant) => "Вас раптом тягне на далеку батьківщину.",
        }
    }

    /// C `domagictrap` (trap.c:4416).
    pub fn pack_shakes(locale: Locale) -> &'static str {
        pick(
            locale,
            "Your pack shakes violently!",
            "Ваш рюкзак несамовито трясеться!",
        )
    }

    /// C `domagictrap` (trap.c:4419).
    pub fn smell_flesh(hallu: bool, locale: Locale) -> &'static str {
        match (locale, hallu) {
            (Locale::En, true) => "You smell hamburgers.",
            (Locale::En, false) => "You smell charred flesh.",
            (Locale::Uk, true) => "Ви чуєте запах гамбургерів.",
            (Locale::Uk, false) => "Ви чуєте запах обвугленої плоті.",
        }
    }

    /// C `domagictrap` (trap.c:4422).
    pub fn feel_tired(locale: Locale) -> &'static str {
        pick(locale, "You feel tired.", "Ви почуваєтеся втомлено.")
    }

    /// C `trapeffect_anti_magic` (trap.c:2338): `shoes` is `yname`.
    pub fn lethargic_aura(shoes: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("A lethargic aura surrounds {shoes}."),
            Locale::Uk => format!("Млява аура огортає: {shoes}."),
        }
    }

    /// C `trapeffect_anti_magic` (trap.c:2378).
    pub fn feel_implosion(how: Lethargy, locale: Locale) -> &'static str {
        match (locale, how) {
            (Locale::En, Lethargy::Torpid) => "You feel unbearably torpid!",
            (Locale::En, Lethargy::Lethargic) => "You feel very lethargic.",
            (Locale::En, Lethargy::Sluggish) => "You feel sluggish.",
            (Locale::Uk, Lethargy::Torpid) => "Вас охоплює нестерпне заціпеніння!",
            (Locale::Uk, Lethargy::Lethargic) => "Ви почуваєтеся дуже мляво.",
            (Locale::Uk, Lethargy::Sluggish) => "Ви почуваєтеся загальмовано.",
        }
    }

    /// C `trapeffect_anti_magic` (trap.c:2412).
    pub fn mon_seems_lethargic(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} seems lethargic."),
            Locale::Uk => format!("{who} здається млявим."),
        }
    }

    /// C `drain_en` (trap.c:5243): `gone` when she has no energy at all;
    /// `exclaim` is C's `punct`.
    pub fn energy_drains(gone: bool, exclaim: bool, locale: Locale) -> String {
        let text = match (locale, gone) {
            (Locale::En, true) => "You feel momentarily lethargic",
            (Locale::En, false) => "You feel your magical energy drain away",
            (Locale::Uk, true) => "На мить ви почуваєтеся мляво",
            (Locale::Uk, false) => "Ви відчуваєте, як витікає ваша магічна енергія",
        };
        format!("{text}{}", if exclaim { '!' } else { '.' })
    }
}
