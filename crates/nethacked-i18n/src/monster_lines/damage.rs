//! The lines of the elements and of erosion (card D1): C uhitm.c
//! `mhitm_ad_fire` to `mhitm_ad_ench`, trap.c `erode_obj`, `grease_protect`,
//! `acid_damage`, zap.c `maybe_destroy_item` and mon.c `golemeffects`.

mod afflict;
mod words;

use nethacked_types::Locale;

use crate::grammar::{cap_the, s_suffix, vtense};
use crate::monnam::{mon_nam, monnam_cap, MonsterView};
use crate::{capitalize_first, Messages};

/// Who holds an object a line of erosion names: the hero ("Your"), nobody
/// ("The") or a monster (its possessive name).
#[derive(Debug, Clone, Copy)]
pub enum Holder<'a> {
    /// The hero.
    You,
    /// Nobody: the object lies where the hero sees it.
    Nobody,
    /// A monster the hero sees.
    Mon(&'a MonsterView),
}

impl Holder<'_> {
    /// "Your", "The", "The gnome's".
    fn cap(self, locale: Locale) -> String {
        match self {
            Holder::You => "Your".into(),
            Holder::Nobody => "The".into(),
            Holder::Mon(m) => s_suffix(&monnam_cap(m, locale)),
        }
    }

    /// "your", "the", "the gnome's".
    fn low(self, locale: Locale) -> String {
        match self {
            Holder::You => "your".into(),
            Holder::Nobody => "the".into(),
            Holder::Mon(m) => s_suffix(&mon_nam(m, locale)),
        }
    }

    /// The Ukrainian owner after the object: "(ваш)", "", "(гнома)".
    fn uk(self) -> String {
        match self {
            Holder::You => "ваш ".into(),
            Holder::Nobody => String::new(),
            Holder::Mon(m) => format!("{}: ", monnam_cap(m, Locale::Uk)),
        }
    }
}

/// C `ERODE_*` as `erode_obj`'s three word lists (trap.c:177-181) have them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Erosion {
    /// `ERODE_BURN`.
    Burn,
    /// `ERODE_RUST`.
    Rust,
    /// `ERODE_ROT`.
    Rot,
    /// `ERODE_CORRODE`.
    Corrode,
    /// `ERODE_CRACK`.
    Crack,
}

impl Erosion {
    /// C `action[type]`.
    fn action(self) -> &'static str {
        ["smoulder", "rust", "rot", "corrode", "crack"][self as usize]
    }

    /// C `msg[type]`.
    fn msg(self) -> &'static str {
        ["burnt", "rusted", "rotten", "corroded", "cracked"][self as usize]
    }

    /// C `bythe[type]`.
    fn bythe(self) -> &'static str {
        ["heat", "oxidation", "decay", "corrosion", "impact"][self as usize]
    }
}

/// C `on_fire(mptr, mattk)` (mondata.c:1411): how a creature takes fire.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnFire {
    /// "already on fire".
    Already,
    /// "boiling".
    Boiling,
    /// "melting".
    Melting,
    /// "heating up".
    HeatingUp,
    /// "being roasted" (a hug).
    Roasted,
    /// "on fire".
    OnFire,
}

impl OnFire {
    fn text(self, locale: Locale) -> &'static str {
        let i = self as usize;
        match locale {
            Locale::En => [
                "already on fire",
                "boiling",
                "melting",
                "heating up",
                "being roasted",
                "on fire",
            ][i],
            Locale::Uk => [
                "вже палає",
                "кипить",
                "тане",
                "розжарюється",
                "смажиться",
                "горить",
            ][i],
        }
    }
}

/// The elements of `mhitm_ad_fire`, `_cold` and `_elec` (uhitm.c:2520-2740).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Element {
    /// Fire.
    Fire,
    /// Cold.
    Cold,
    /// Shock.
    Elec,
}

impl Messages {
    /// C erode_obj (trap.c:253): "Your cloak is not affected by heat."
    pub fn not_affected_by(h: Holder, ostr: &str, e: Erosion, locale: Locale) -> String {
        match locale {
            Locale::En => format!(
                "{} {ostr} {} not affected by {}.",
                h.cap(locale),
                vtense(Some(ostr), "are"),
                e.bythe()
            ),
            Locale::Uk => capitalize_first(&format!(
                "{}{ostr} не зазнає шкоди від {}.",
                h.uk(),
                e.bythe_uk()
            )),
        }
    }

    /// C erode_obj (trap.c:260): "Somehow, your cloak is not affected by the heat."
    pub fn somehow_not_affected(h: Holder, ostr: &str, e: Erosion, locale: Locale) -> String {
        match locale {
            Locale::En => format!(
                "Somehow, {} {ostr} {} not affected by the {}.",
                h.low(locale),
                vtense(Some(ostr), "are"),
                e.bythe()
            ),
            Locale::Uk => format!("Якимось чином {}{ostr} не зазнає шкоди.", h.uk()),
        }
    }

    /// C erode_obj (trap.c:283): "Your cloak smoulders further!" `adverb` is
    /// 0 (none), 1 (" further") or 2 (" completely").
    pub fn erodes(h: Holder, ostr: &str, e: Erosion, adverb: u8, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let adv = ["", " further", " completely"][usize::from(adverb.min(2))];
                let verb = vtense(Some(ostr), e.action());
                format!("{} {ostr} {verb}{adv}!", h.cap(locale))
            }
            Locale::Uk => {
                let adv = ["", " ще більше", " повністю"][usize::from(adverb.min(2))];
                format!("{}{ostr} {}{adv}!", h.uk(), e.uk().0)
            }
        }
    }

    /// C erode_obj (trap.c:310): "Your cloak smoulders away!"; glass armor
    /// "shatters".
    pub fn erodes_away(h: Holder, ostr: &str, e: Erosion, locale: Locale) -> String {
        if e == Erosion::Crack {
            return match locale {
                Locale::En => format!("{} {ostr} shatters!", h.cap(locale)),
                Locale::Uk => format!("{}{ostr} розлітається на друзки!", h.uk()),
            };
        }
        match locale {
            Locale::En => format!(
                "{} {ostr} {} away!",
                h.cap(locale),
                vtense(Some(ostr), e.action())
            ),
            Locale::Uk => format!("{}{ostr} {} дотла!", h.uk(), e.uk().0),
        }
    }

    /// C erode_obj (trap.c:345, :348): "Your cloak looks completely burnt."
    pub fn looks_completely(
        h: Holder,
        ostr: &str,
        e: Erosion,
        blind: bool,
        locale: Locale,
    ) -> String {
        match locale {
            Locale::En => {
                let verb = vtense(Some(ostr), if blind { "feel" } else { "look" });
                format!("{} {ostr} {verb} completely {}.", h.cap(locale), e.msg())
            }
            Locale::Uk => format!("{}{ostr} здається повністю {}.", h.uk(), e.uk().1),
        }
    }

    /// C grease_protect (trap.c:370, :372): "Your cloak is protected by the
    /// layer of grease!"; a monster's is "%s's", not `s_suffix`.
    pub fn protected_by_grease(h: Holder, ostr: &str, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let txt = "protected by the layer of grease!";
                let are = vtense(Some(ostr), "are");
                match h {
                    Holder::Mon(m) => format!("{}'s {ostr} {are} {txt}", monnam_cap(m, locale)),
                    _ => format!("Your {ostr} {are} {txt}"),
                }
            }
            Locale::Uk => capitalize_first(&format!("{}{ostr} захищає шар мастила!", h.uk())),
        }
    }

    /// C grease_protect (trap.c:375), no name given: `Yobjnam2(otmp, "are")`.
    pub fn grease_protects(yobjnam_are: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{yobjnam_are} protected by the layer of grease!"),
            Locale::Uk => format!("{yobjnam_are} шаром мастила!"),
        }
    }

    /// C grease_protect (trap.c:380).
    pub fn grease_dissolves(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "The grease dissolves.",
            Locale::Uk => "Мастило розчиняється.",
        }
    }

    /// C acid_damage (trap.c:4643, :4645): "Your scroll fades." `aobjnam` is
    /// C's `aobjnam(obj, "fade")`.
    pub fn scroll_fades(h: Holder, aobjnam: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{} {aobjnam}.", h.cap(locale)),
            Locale::Uk => capitalize_first(&format!("{}{aobjnam}.", h.uk())),
        }
    }

    /// C maybe_destroy_item (zap.c:5832): the Book of the Dead in fire.
    pub fn glows_dark_red(name: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!(
                "{} glows a strange dark red, but remains intact.",
                cap_the(name)
            ),
            Locale::Uk => format!("{name} дивно світиться темно-червоним, але лишається цілою."),
        }
    }

    /// C maybe_destroy_item (zap.c:5903-5911): "Some of your potions boil and
    /// explode!" `cnt` of the `quan` in the stack are destroyed; `dindx` and
    /// `how` (English) are the line of `destroy_strings`.
    pub fn items_destroyed(
        cnt: u32,
        quan: u32,
        name: &str,
        dindx: usize,
        how: &str,
        locale: Locale,
    ) -> String {
        match locale {
            Locale::En => {
                let mult = match (cnt, quan) {
                    (1, 1) => "",
                    (1, _) => "One of ",
                    _ if cnt < quan => "Some of ",
                    (_, 2) => "Both of ",
                    _ => "All of ",
                };
                format!("{mult}{name} {how}!")
            }
            Locale::Uk => {
                let count = Self::destroyed_count_uk(cnt, quan);
                let how = Self::destroyed_how_uk(dindx, cnt > 1);
                match count.is_empty() {
                    true => format!("{name} {how}!"),
                    false => format!("{name}: {count}{how}!"),
                }
            }
        }
    }

    /// C maybe_destroy_item (zap.c:5940).
    pub fn you_arent_hurt(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You aren't hurt!",
            Locale::Uk => "Ви не постраждали!",
        }
    }

    /// C golemeffects (mon.c:5704).
    pub fn seems_healthier(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} seems healthier."),
            Locale::Uk => format!("{who} виглядає здоровішим."),
        }
    }

    /// C mhitm_ad_fire (uhitm.c:2535, :2594): "The gnome is on fire!"
    pub fn mon_is_on_fire(mon: &MonsterView, how: OnFire, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} is {}!", how.text(locale)),
            Locale::Uk => format!("{who} {}!", how.text(locale)),
        }
    }

    /// C mhitm_ad_fire (uhitm.c:2565): "You're on fire!"
    pub fn youre_on_fire(how: OnFire, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You're {}!", how.text(locale)),
            Locale::Uk => format!("Ви {}!", how.text(locale)),
        }
    }

    /// C mhitm_ad_fire (uhitm.c:2540, :2599): "The straw golem burns completely!"
    pub fn burns_completely(mon: &MonsterView, lifesaved: bool, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match (locale, lifesaved) {
            (Locale::En, false) => format!("{who} burns completely!"),
            (Locale::En, true) => format!("{who} is totally engulfed in flames!"),
            (Locale::Uk, false) => format!("{who} згорає дотла!"),
            (Locale::Uk, true) => format!("{who} повністю охоплює полум'я!"),
        }
    }

    /// C mhitm_ad_fire (uhitm.c:2544): `what` is 0, 1 (" paper") or 2 (" straw").
    pub fn smell_burning(what: u8, locale: Locale) -> String {
        match locale {
            Locale::En => format!(
                "You smell burning{}.",
                ["", " paper", " straw"][usize::from(what.min(2))]
            ),
            Locale::Uk => format!(
                "Ви чуєте запах горілого{}.",
                ["", " паперу", " соломи"][usize::from(what.min(2))]
            ),
        }
    }

    /// C mhitm_ad_fire (uhitm.c:2567).
    pub fn go_up_in_flames(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You go up in flames!",
            Locale::Uk => "Ви спалахуєте!",
        }
    }

    /// C mhitm_ad_fire, _cold, _elec on a monster: "The gnome is covered in
    /// frost!" (uhitm.c:2639, :2671, :2697, :2729). `seen_by_mhitm` is the
    /// line of a monster's hit (`gets zapped` instead of `is zapped`).
    pub fn mon_struck_by(
        mon: &MonsterView,
        e: Element,
        by_monster: bool,
        locale: Locale,
    ) -> String {
        let who = monnam_cap(mon, locale);
        match (locale, e) {
            (Locale::En, Element::Fire) => format!("{who} is on fire!"),
            (Locale::En, Element::Cold) => format!("{who} is covered in frost!"),
            (Locale::En, Element::Elec) if by_monster => format!("{who} gets zapped!"),
            (Locale::En, Element::Elec) => format!("{who} is zapped!"),
            (Locale::Uk, Element::Fire) => format!("{who} горить!"),
            (Locale::Uk, Element::Cold) => format!("{who} вкривається памороззю!"),
            (Locale::Uk, Element::Elec) => format!("{who} б'є струмом!"),
        }
    }

    /// C uhitm.c:2554, :2615, :2643, :2674, :2700, :2732: "The frost doesn't
    /// chill the gnome!"; `by_monster` gives the monster's line ("doesn't
    /// seem to").
    pub fn element_spares(
        mon: &MonsterView,
        e: Element,
        by_monster: bool,
        locale: Locale,
    ) -> String {
        let who = mon_nam(mon, locale);
        match (locale, e, by_monster) {
            (Locale::En, Element::Fire, false) => format!("The fire doesn't heat {who}!"),
            (Locale::En, Element::Fire, true) => format!("The fire doesn't seem to burn {who}!"),
            (Locale::En, Element::Cold, false) => format!("The frost doesn't chill {who}!"),
            (Locale::En, Element::Cold, true) => format!("The frost doesn't seem to chill {who}!"),
            (Locale::En, Element::Elec, _) => format!("The zap doesn't shock {who}!"),
            (Locale::Uk, Element::Fire, _) => format!("Вогонь не обпікає {who}!"),
            (Locale::Uk, Element::Cold, _) => format!("Мороз не холодить {who}!"),
            (Locale::Uk, Element::Elec, _) => format!("Розряд не б'є {who}!"),
        }
    }

    /// C uhitm.c:2652, :2710: "You're covered in frost!", "You get zapped!"
    pub fn you_struck_by(e: Element, locale: Locale) -> &'static str {
        match (locale, e) {
            (Locale::En, Element::Fire) => "You're on fire!",
            (Locale::En, Element::Cold) => "You're covered in frost!",
            (Locale::En, Element::Elec) => "You get zapped!",
            (Locale::Uk, Element::Fire) => "Ви горите!",
            (Locale::Uk, Element::Cold) => "Вас вкриває паморозь!",
            (Locale::Uk, Element::Elec) => "Вас б'є струмом!",
        }
    }

    /// C uhitm.c:2573, :2654, :2712: the hero resists.
    pub fn element_spares_you(e: Element, locale: Locale) -> &'static str {
        match (locale, e) {
            (Locale::En, Element::Fire) => "The fire doesn't feel hot!",
            (Locale::En, Element::Cold) => "The frost doesn't seem cold!",
            (Locale::En, Element::Elec) => "The zap doesn't shock you!",
            (Locale::Uk, Element::Fire) => "Вогонь зовсім не гарячий!",
            (Locale::Uk, Element::Cold) => "Мороз зовсім не холодний!",
            (Locale::Uk, Element::Elec) => "Розряд вас не б'є!",
        }
    }

    /// C mhitm_ad_acid (uhitm.c:2755, :2760): the hero covered in acid.
    pub fn you_covered_in_acid(harmless: bool, locale: Locale) -> &'static str {
        match (locale, harmless) {
            (Locale::En, true) => "You're covered in acid, but it seems harmless.",
            (Locale::En, false) => "You're covered in acid!  It burns!",
            (Locale::Uk, true) => "Вас вкриває кислота, але вона здається нешкідливою.",
            (Locale::Uk, false) => "Вас вкриває кислота!  Пече!",
        }
    }

    /// C mhitm_ad_acid (uhitm.c:2774, :2778).
    pub fn mon_covered_in_acid(mon: &MonsterView, harmless: bool, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match (locale, harmless) {
            (Locale::En, true) => format!("{who} is covered in acid, but it seems harmless."),
            (Locale::En, false) => format!("{who} is covered in acid!"),
            (Locale::Uk, true) => format!("{who} вкритий кислотою, але це нешкідливо."),
            (Locale::Uk, false) => format!("{who} вкритий кислотою!"),
        }
    }

    /// C mhitm_ad_acid (uhitm.c:2779).
    pub fn it_burns_mon(mon: &MonsterView, locale: Locale) -> String {
        let who = mon_nam(mon, locale);
        match locale {
            Locale::En => format!("It burns {who}!"),
            Locale::Uk => format!("Кислота пече {who}!"),
        }
    }

    /// C mhitm_ad_rust, _dcay (uhitm.c:2292, :2318, :2372, :2398).
    pub fn falls_to_pieces(mon: &MonsterView, lifesaved: bool, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match (locale, lifesaved) {
            (Locale::En, false) => format!("{who} falls to pieces!"),
            (Locale::En, true) => format!("{who} starts to fall to pieces!"),
            (Locale::Uk, false) => format!("{who} розсипається на шматки!"),
            (Locale::Uk, true) => format!("{who} починає розсипатися на шматки!"),
        }
    }

    /// C mhitm_ad_rust, _dcay (uhitm.c:2306, :2384): "You rust!", "You rot!"
    pub fn you_rust_or_rot(rot: bool, locale: Locale) -> &'static str {
        match (locale, rot) {
            (Locale::En, false) => "You rust!",
            (Locale::En, true) => "You rot!",
            (Locale::Uk, false) => "Ви іржавієте!",
            (Locale::Uk, true) => "Ви гниєте!",
        }
    }

    /// C mhitm_ad_ench (uhitm.c:3642): `yobjnam_seem` is `Yobjnam2(obj, "seem")`.
    pub fn seems_less_effective(yobjnam_seem: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{yobjnam_seem} less effective."),
            Locale::Uk => format!("{yobjnam_seem} ослаблено."),
        }
    }
}
