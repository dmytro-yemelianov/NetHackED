//! The lines of rays, breath and explosions (cards R1, R2): C zap.c `dobuzz`,
//! `zhitu`, `hit`, `miss`, `disintegrate_mon`, `flashburn`,
//! `burn_floor_objects`, `zap_over_floor`; mthrowu.c `breamm`; muse.c
//! `ureflects` and `mon_reflects`'s line from `dobuzz`. A zap text is C's
//! English (`flash_types[]`, `breathwep[]`); it is put in Ukrainian here.

use nethacked_types::Locale;

use crate::grammar::{cap_an, cap_the, s_suffix, vtense};
use crate::{capitalize_first, Messages};

pub mod door;

/// The Ukrainian name of a text of C's `flash_types[]` or `breathwep[]`;
/// a hallucinatory "blast of <thing>" keeps its thing in English.
fn zap_uk(zap: &str) -> String {
    let uk = match zap {
        "magic missile" => "магічна стріла",
        "bolt of fire" => "вогняний заряд",
        "bolt of cold" => "крижаний заряд",
        "sleep ray" => "присипляючий промінь",
        "death ray" => "промінь смерті",
        "bolt of lightning" => "блискавка",
        "fireball" => "вогняна куля",
        "cone of cold" => "конус холоду",
        "finger of death" => "перст смерті",
        "blast of missiles" => "подих магічних стріл",
        "blast of fire" => "вогняний подих",
        "blast of frost" => "крижаний подих",
        "blast of sleep gas" => "подих сонного газу",
        "blast of disintegration" => "подих дезінтеграції",
        "blast of lightning" => "блискавичний подих",
        "blast of poison gas" => "подих отруйного газу",
        "blast of acid" => "кислотний подих",
        "fragments" => "уламки",
        "fire" => "вогонь",
        "frost" => "мороз",
        "sleep gas" => "сонний газ",
        "a disintegration blast" => "дезінтеграційний подих",
        "lightning" => "блискавку",
        "poison gas" => "отруйний газ",
        "acid" => "кислоту",
        "magical blast" => "магічний вибух",
        "burning oil" => "палаючу олію",
        "tower of flame" => "вогняний стовп",
        "ball of cold" => "крижану кулю",
        "death field" => "поле смерті",
        "disintegration field" => "поле дезінтеграції",
        "ball of lightning" => "кульову блискавку",
        "poison gas cloud" => "хмару отруйного газу",
        "splash of acid" => "бризки кислоти",
        "explosion" => "вибух",
        other => {
            if let Some(who) = other.strip_suffix(" explosion") {
                return format!("вибух ({who})");
            }
            return match other.strip_prefix("blast of ") {
                Some(thing) => format!("подих {thing}"),
                None => other.to_string(),
            };
        }
    };
    uk.to_string()
}

/// C's `pline(fmt, a, b)` for a format with two `%s`.
fn c_format2(fmt: &str, a: &str, b: &str) -> String {
    fmt.replacen("%s", a, 1).replacen("%s", b, 1)
}

impl Messages {
    /// C `hit(str, mon, force)` (zap.c:3566) for a ray: "The bolt of fire
    /// hits the jackal!"; `target` is `mon_nam` or "it".
    pub fn ray_hits(zap: &str, target: &str, force: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!(
                "{} {} {target}{force}",
                cap_the(zap),
                vtense(Some(zap), "hit")
            ),
            Locale::Uk => format!(
                "{} влучає в {target}{force}",
                capitalize_first(&zap_uk(zap))
            ),
        }
    }

    /// C `miss(str, mon)` (zap.c:3573) for a ray: "The sleep ray misses it."
    pub fn ray_misses(zap: &str, target: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{} {} {target}.", cap_the(zap), vtense(Some(zap), "miss")),
            Locale::Uk => format!("{} не влучає в {target}.", capitalize_first(&zap_uk(zap))),
        }
    }

    /// C `hit` and `miss` (zap.c:3556-3573): "it", a target the hero
    /// cannot tell.
    pub fn ray_it(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "it",
            Locale::Uk => "щось",
        }
    }

    /// C `breathwep[]` (mthrowu.c:24) at `BZ_OFS_AD(typ)`: what a monster
    /// breathes, C's English; `breathes` puts it in Ukrainian.
    pub fn breathwep(ofs: usize) -> &'static str {
        match ofs {
            0 => "fragments",
            1 => "fire",
            2 => "frost",
            3 => "sleep gas",
            4 => "a disintegration blast",
            5 => "lightning",
            6 => "poison gas",
            7 => "acid",
            8 => "strange breath #8",
            _ => "strange breath #9",
        }
    }

    /// C `flash_str` (zap.c:6440) of a hallucinating hero: "blast of
    /// `<thing>`", C's English, which the lines that take a ray put in
    /// Ukrainian.
    pub fn hallu_flash(thing: &str) -> String {
        format!("blast of {thing}")
    }

    /// C `dobuzz` (zap.c:4964): "The blast of fire hits you!"
    pub fn ray_hits_you(zap: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{} hits you!", cap_the(zap)),
            Locale::Uk => format!("{} влучає у вас!", capitalize_first(&zap_uk(zap))),
        }
    }

    /// C `dobuzz` (zap.c:4984): "The death ray whizzes by you!"
    pub fn ray_whizzes_by(zap: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{} whizzes by you!", cap_the(zap)),
            Locale::Uk => format!("{} пролітає повз вас!", capitalize_first(&zap_uk(zap))),
        }
    }

    /// C `dobuzz` (zap.c:4986): a blind hero feels the lightning go by.
    pub fn arm_tingles(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Your arm tingles.",
            Locale::Uk => "Ваша рука поколює.",
        }
    }

    /// C `dobuzz` (zap.c:4971): a blind hero's reflection.
    pub fn ray_not_affected(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "For some reason you are not affected.",
            Locale::Uk => "Чомусь це вас не зачіпає.",
        }
    }

    /// C `dobuzz` (zap.c:5019): "The blast of frost bounces!"
    pub fn ray_bounces(zap: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("The {zap} bounces!"),
            Locale::Uk => format!("{} відбивається!", capitalize_first(&zap_uk(zap))),
        }
    }

    /// C `dobuzz` (zap.c:5009): the ray on the Plane of Air.
    pub fn ray_vanishes(zap: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("The {zap} vanishes into the aether!"),
            Locale::Uk => format!("{} зникає в ефірі!", capitalize_first(&zap_uk(zap))),
        }
    }

    /// C `dobuzz` (zap.c:4811): the ray of a swallowed hero: "The bolt of
    /// fire rips into the ochre jelly!"
    pub fn ray_rips_into(zap: &str, mon: &str, force: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{} rips into {mon}{force}", cap_the(zap)),
            Locale::Uk => format!("{} роздирає {mon}{force}", capitalize_first(&zap_uk(zap))),
        }
    }

    /// C `dobuzz` (zap.c:4891-4897): a Rider shrugs off disintegration.
    pub fn rider_reintegrates(mon: &str, eyes: bool, locale: Locale) -> [String; 3] {
        match locale {
            Locale::En => [
                format!("{mon} disintegrates."),
                format!(
                    "{} body reintegrates before your {}!",
                    s_suffix(mon),
                    if eyes { "eyes" } else { "eye" }
                ),
                format!("{mon} resurrects!"),
            ],
            Locale::Uk => [
                format!("{mon} розпадається."),
                format!(
                    "Тіло {mon} збирається знову на {} очах!",
                    if eyes { "ваших" } else { "вашому" }
                ),
                format!("{mon} воскресає!"),
            ],
        }
    }

    /// C `dobuzz` (zap.c:4905-4908): Death absorbs a death ray.
    pub fn death_absorbs(mon: &str, blast: bool, locale: Locale) -> [String; 2] {
        match locale {
            Locale::En => [
                format!(
                    "{mon} absorbs the deadly {}!",
                    if blast { "blast" } else { "ray" }
                ),
                "It seems even stronger than before.".to_string(),
            ],
            Locale::Uk => [
                format!(
                    "{mon} поглинає смертельний {}!",
                    if blast {
                        "подих"
                    } else {
                        "промінь"
                    }
                ),
                "Здається, воно стало ще сильнішим.".to_string(),
            ],
        }
    }

    /// C `dobuzz` (zap.c:4940): "The black dragon's shield is disintegrated!"
    pub fn mon_item_disintegrated(mon: &str, item: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{} {item} is disintegrated!", s_suffix(mon)),
            Locale::Uk => format!("{} у {mon} розпадається на порох!", capitalize_first(item)),
        }
    }

    /// C `disintegrate_mon` (zap.c:4732): "The jackal is disintegrated!"
    pub fn mon_disintegrated(mon: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{mon} is disintegrated!"),
            Locale::Uk => format!("{mon} розпадається на порох!"),
        }
    }

    /// C `mon_reflects(mon, "But it reflects from %s %s!")` (zap.c:4877);
    /// `mon` is `mon_nam`, `what` the reflector's word.
    pub fn ray_reflects_from_mon(mon: &str, what: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("But it reflects from {} {what}!", s_suffix(mon)),
            Locale::Uk => format!("Але воно відбивається від: {what} ({mon})!"),
        }
    }

    /// C `ureflects(fmt, str)` (muse.c:2836): `pline(fmt, str, what)`.
    pub fn ureflects_line(fmt: &str, s: &str, what: &str, locale: Locale) -> String {
        match locale {
            Locale::En => c_format2(fmt, s, what),
            Locale::Uk => match fmt {
                "But %s reflects from your %s!" => {
                    format!("Але воно відбивається від вашого: {what}!")
                }
                "%s reflects from your %s." => format!("Воно відбивається від вашого: {what}."),
                "It bounces off your %s%s." => format!("Воно відскакує від вашого: {what}{s}."),
                _ => format!("{s}: відбито вашим ({what})."),
            },
        }
    }

    /// C `ureflects`'s word for what reflects (muse.c:2840-2862).
    pub fn ureflector(what: &str, locale: Locale) -> &'static str {
        let (en, uk) = match what {
            "shield" => ("shield", "щит"),
            "weapon" => ("weapon", "зброя"),
            "medallion" => ("medallion", "медальйон"),
            "luster" => ("luster", "блиск"),
            "scales" => ("scales", "луска"),
            _ => ("armor", "обладунок"),
        };
        match locale {
            Locale::En => en,
            Locale::Uk => uk,
        }
    }

    /// C `zhitu` (zap.c:4413-4534): what the hero says of a ray she resists
    /// or that burns her; `liquid` is `hliquid("acid")` for the acid lines.
    pub fn zhitu_line(line: ZhituLine, locale: Locale) -> &'static str {
        use ZhituLine::*;
        let (en, uk) = match line {
            MissilesBounce => ("The missiles bounce off!", "Стріли відскакують!"),
            NotHot => ("You don't feel hot!", "Вам не жарко!"),
            NotCold => ("You don't feel cold.", "Вам не холодно."),
            NotSleepy => ("You don't feel sleepy.", "Вам не хочеться спати."),
            NotDisintegrated => ("You are not disintegrated.", "Ви не розпадаєтеся."),
            SeemUnaffected => ("You seem unaffected.", "Здається, вас це не зачепило."),
            NotAffected => ("You aren't affected.", "Вас це не зачіпає."),
            AcidNoHurt => ("The acid doesn't hurt.", "Кислота не шкодить."),
            AcidBurns => ("The acid burns!", "Кислота пече!"),
        };
        match locale {
            Locale::En => en,
            Locale::Uk => uk,
        }
    }

    /// C `flashburn` (zap.c:3063-3066).
    pub fn blinded_by_the_flash(clears: bool, locale: Locale) -> &'static str {
        match (locale, clears) {
            (Locale::En, false) => "You are blinded by the flash!",
            (Locale::En, true) => "Your vision quickly clears.",
            (Locale::Uk, false) => "Вас засліплює спалах!",
            (Locale::Uk, true) => "Ваш зір швидко прояснюється.",
        }
    }

    /// C `burn_floor_objects` (zap.c:4645-4647): "2 scrolls burn.", "A
    /// spellbook burns."; `one` and `many` are the names of one and of two.
    pub fn floor_objects_burn(n: i64, one: &str, many: &str, locale: Locale) -> String {
        match (locale, n > 1) {
            (Locale::En, true) => format!("{n} {many} burn."),
            (Locale::En, false) => format!("{} burns.", cap_an(one)),
            (Locale::Uk, true) => format!("{n} {many} згоряють."),
            (Locale::Uk, false) => format!("{} згоряє.", capitalize_first(one)),
        }
    }

    /// C `zap_over_floor` (zap.c:5492): "You see a puff of smoke."
    pub fn ray_puff_of_smoke(blind: bool, locale: Locale) -> &'static str {
        match (locale, blind) {
            (Locale::En, false) => "You see a puff of smoke.",
            (Locale::En, true) => "You smell a whiff of smoke.",
            (Locale::Uk, false) => "Ви бачите клуб диму.",
            (Locale::Uk, true) => "Ви чуєте запах диму.",
        }
    }

    /// C `zap_over_floor` (zap.c:5457-5462): a closed door takes the ray.
    pub fn door_absorbs(yourzap: bool, zapverb: &str, seen: bool, locale: Locale) -> String {
        match (locale, seen) {
            (Locale::En, true) => format!(
                "The door absorbs {} {zapverb}!",
                if yourzap { "your" } else { "the" }
            ),
            (Locale::En, false) => "You feel vibrations.".to_string(),
            (Locale::Uk, true) => format!(
                "Двері поглинають {}!",
                match zapverb {
                    "bolt" => "заряд",
                    "spell" => "закляття",
                    _ => "подих",
                }
            ),
            (Locale::Uk, false) => "Ви відчуваєте вібрацію.".to_string(),
        }
    }

    /// C `zap_over_floor` (zap.c:5405): "Your bolt reveals a secret door."
    pub fn ray_reveals_secret_door(yourzap: bool, zapverb: &str, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let whose = if yourzap { "Your" } else { "The" };
                format!("{whose} {zapverb} reveals a secret door.")
            }
            Locale::Uk => {
                let (yours, the) = match zapverb {
                    "bolt" => ("Ваш заряд", "Заряд"),
                    "spell" => ("Ваше закляття", "Закляття"),
                    _ => ("Ваш подих", "Подих"),
                };
                let who = if yourzap { yours } else { the };
                format!("{who} відкриває таємні двері.")
            }
        }
    }

    /// C `zap_over_floor` (zap.c:5457): an exploding wand's blast at a door.
    pub fn door_remains_intact(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "The door remains intact.",
            Locale::Uk => "Двері залишаються цілими.",
        }
    }

    /// C `breamm` (mthrowu.c:1102-1120): a cancelled breather coughs; a
    /// breath: "The red dragon breathes fire!"
    pub fn breathes(mon: &str, breath: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{mon} breathes {breath}!"),
            Locale::Uk => format!("{mon} видихає {}!", zap_uk(breath)),
        }
    }

    /// C `breamm` (mthrowu.c:1102-1105): "The red dragon coughs." or, unseen,
    /// "You hear a cough."
    pub fn breather_coughs(mon: Option<&str>, locale: Locale) -> String {
        match (locale, mon) {
            (Locale::En, Some(mon)) => format!("{mon} coughs."),
            (Locale::En, None) => "You hear a cough.".to_string(),
            (Locale::Uk, Some(mon)) => format!("{mon} кашляє."),
            (Locale::Uk, None) => "Ви чуєте кашель.".to_string(),
        }
    }

    /// C `explode` (explode.c:446): `You_hear("a blast.")`; `hear` is its
    /// opening.
    pub fn a_blast(hear: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{hear} a blast."),
            Locale::Uk => format!("{hear} вибух."),
        }
    }

    /// C `explode` (explode.c:452).
    pub fn boom(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Boom!",
            Locale::Uk => "Бабах!",
        }
    }

    /// C `explode` (explode.c:508): "%s is caught in the %s!".
    pub fn caught_in_explosion(mon: &str, what: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{mon} is caught in the {what}!"),
            Locale::Uk => format!("{mon} потрапляє у {}!", zap_uk(what)),
        }
    }

    /// C `explode` (explode.c:537): "%s resists the %s!".
    pub fn resists_explosion(mon: &str, what: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{mon} resists the {what}!"),
            Locale::Uk => format!("{mon} опирається: {}!", zap_uk(what)),
        }
    }

    /// C `explode` (explode.c:572): "%s is %s!", `how` "burned completely",
    /// "destroyed" or "killed".
    pub fn explosion_kills(mon: &str, how: &str, locale: Locale) -> String {
        let uk = match how {
            "burned completely" => "згорає вщент",
            "destroyed" => "знищено",
            _ => "гине",
        };
        match locale {
            Locale::En => format!("{mon} is {how}!"),
            Locale::Uk => format!("{mon}: {uk}!"),
        }
    }

    /// C `explode` (explode.c:602): `You("are caught in the %s!")`.
    pub fn you_caught_in_explosion(what: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You are caught in the {what}!"),
            Locale::Uk => format!("Ви потрапляєте у {}!", zap_uk(what)),
        }
    }

    /// C `explode` (explode.c:670-672): "It is fatal." after "You are
    /// caught", else `pline_The("%s is fatal.")`.
    pub fn explosion_is_fatal(it: bool, what: &str, locale: Locale) -> String {
        match (locale, it) {
            (Locale::En, true) => "It is fatal.".into(),
            (Locale::En, false) => format!("The {what} is fatal."),
            (Locale::Uk, true) => "Це смертельно.".into(),
            (Locale::Uk, false) => format!("{} смертельний.", capitalize_first(&zap_uk(what))),
        }
    }

    /// C `engulfer_explosion_msg` (explode.c:149, 177): "%s gets %s!" of a
    /// digesting engulfer, else "%s gets slightly %s!"; `adj` is C's.
    pub fn engulfer_gets(mon: &str, digests: bool, adj: &str, locale: Locale) -> String {
        match (locale, digests) {
            (Locale::En, true) => format!("{mon} gets {adj}!"),
            (Locale::En, false) => format!("{mon} gets slightly {adj}!"),
            (Locale::Uk, _) => format!("{mon} дістає: {adj}!"),
        }
    }
}

/// The fixed lines of C `zhitu`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum ZhituLine {
    MissilesBounce,
    NotHot,
    NotCold,
    NotSleepy,
    NotDisintegrated,
    SeemUnaffected,
    NotAffected,
    AcidNoHurt,
    AcidBurns,
}
