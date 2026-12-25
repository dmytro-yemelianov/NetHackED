//! The lines of water, lava and ice (card W1): C trap.c `fire_damage` to
//! `water_damage`, weapon.c `wet_a_towel`, do.c `flooreffects`; below, the
//! hero in a liquid and what a ray does to one.

mod floor;
mod hero;
mod lines;

pub use floor::BoulderPlugs;
pub use lines::{FloorLine, LiquidLine, ZapLine};

use nethacked_types::Locale;

use crate::grammar::{otense, vtense};
use crate::Messages;

/// C `waterbody_name` (pager.c:561): the English name and its Ukrainian forms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaterPlace {
    /// `LAVAPOOL`.
    MoltenLava,
    /// `ICE`.
    Ice,
    /// `POOL`.
    Pool,
    /// `MOAT` of Medusa's island.
    ShallowSea,
    /// `MOAT` of Juiblex's swamp.
    Swamp,
    /// `MOAT` of the samurai's quest home.
    Pond,
    /// `MOAT`.
    Moat,
    /// `WATER`.
    WallOfWater,
    LimitlessWater,
    /// `LAVAWALL`.
    WallOfLava,
    /// Any other square.
    Water,
}

impl WaterPlace {
    /// The name and the Ukrainian accusative.
    const fn forms(self) -> [&'static str; 2] {
        match self {
            Self::MoltenLava => ["molten lava", "розплавлену лаву"],
            Self::Ice => ["ice", "лід"],
            Self::Pool => ["pool of water", "водойму"],
            Self::ShallowSea => ["shallow sea", "мілке море"],
            Self::Swamp => ["swamp", "болото"],
            Self::Pond => ["pond", "ставок"],
            Self::Moat => ["moat", "рів"],
            Self::WallOfWater => ["wall of water", "стіну води"],
            Self::LimitlessWater => ["limitless water", "безмежну воду"],
            Self::WallOfLava => ["wall of lava", "стіну лави"],
            Self::Water => ["water", "воду"],
        }
    }

    /// C's name.
    pub const fn en(self) -> &'static str {
        self.forms()[0]
    }

    /// The Ukrainian accusative.
    pub(super) const fn acc(self) -> &'static str {
        self.forms()[1]
    }
}

impl Messages {
    /// C `fire_damage` (trap.c:4497): `box_` is `Yname2(obj)`.
    pub fn box_catches_fire(box_: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{box_} catches fire and burns."),
            Locale::Uk => format!("{box_} займається й горить."),
        }
    }

    /// C `fire_damage` (trap.c:4525) and `water_damage` (trap.c:4793): the
    /// Book of the Dead.
    pub fn book_smokes(the_book: &str, steam: bool, locale: Locale) -> String {
        match (locale, steam) {
            (Locale::En, false) => format!("Smoke rises from {the_book}."),
            (Locale::En, true) => format!("Steam rises from {the_book}."),
            (Locale::Uk, false) => format!("{the_book}: здіймається дим."),
            (Locale::Uk, true) => format!("{the_book}: здіймається пара."),
        }
    }

    /// C `fire_damage` (trap.c:4530, :4538): `how` is the text of
    /// `destroy_strings[dindx]`.
    pub fn fire_destroys(
        item: &str,
        dindx: usize,
        how: &str,
        plural: bool,
        locale: Locale,
    ) -> String {
        match locale {
            Locale::En => format!("{item} {how}."),
            Locale::Uk => format!("{item} {}.", Self::destroyed_how_uk(dindx, plural)),
        }
    }

    /// C `lava_damage` (trap.c:4603).
    pub fn it_burns_up(plural: bool, locale: Locale) -> String {
        match (locale, plural) {
            (Locale::En, _) => {
                let it = if plural { "They" } else { "It" };
                format!("{it} {} up!", otense(plural, "burn"))
            }
            (Locale::Uk, true) => "Вони згоряють!".into(),
            (Locale::Uk, false) => "Воно згоряє!".into(),
        }
    }

    /// C `lava_damage` (trap.c:4606), after the opening of `You_see`.
    pub fn sees_hit_lava(you_see: &str, item: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{you_see} {item} hit lava and burn up!"),
            Locale::Uk => format!("{you_see}: {item} — падає в лаву й згоряє!"),
        }
    }

    /// C `pot_acid_damage` (trap.c:4682).
    pub fn the_potion_explodes(plural: bool, locale: Locale) -> String {
        match (locale, plural) {
            (Locale::En, true) => "The potions explode!".into(),
            (Locale::En, false) => "The potion explodes!".into(),
            (Locale::Uk, true) => "Зілля вибухають!".into(),
            (Locale::Uk, false) => "Зілля вибухає!".into(),
        }
    }

    /// C `pot_acid_damage` (trap.c:4696): "A potion explodes!", after one of
    /// its kind "Another potion explodes!".
    pub fn acid_explodes(name: &str, exploded: bool, one: bool, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let first = match (exploded, one) {
                    (false, true) => "A ",
                    (false, false) => "Some ",
                    (true, true) => "Another ",
                    (true, false) => "More ",
                };
                format!("{first}{name} {}!", vtense(Some(name), "explode"))
            }
            Locale::Uk if exploded => format!("Ще одне вибухає: {name}!"),
            Locale::Uk => format!("Вибухає: {name}!"),
        }
    }

    /// C `water_damage` (trap.c:4738): `yname` is `yname(obj)`.
    pub fn grease_washes_off(yname: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("The grease on {yname} washes off."),
            Locale::Uk => format!("{yname}: жир змивається."),
        }
    }

    /// C `water_damage` (trap.c:4754, :4761): water gets into a container of
    /// the pack, or cannot.
    pub fn water_gets_into(box_: &str, gets: bool, locale: Locale) -> String {
        match (locale, gets) {
            (Locale::En, true) => format!("Some water gets into your {box_}!"),
            (Locale::En, false) => format!("The water cannot get into your {box_}."),
            (Locale::Uk, true) => format!("Всередину ({box_}) затікає вода!"),
            (Locale::Uk, false) => format!("Вода не може потрапити всередину ({box_})."),
        }
    }

    /// C `water_damage` (trap.c:4781, :4803).
    pub fn paper_fades(item: &str, plural: bool, locale: Locale) -> String {
        match (locale, plural) {
            (Locale::En, _) => format!("Your {item} {}.", vtense(Some(item), "fade")),
            (Locale::Uk, true) => format!("Ваші {item} вицвітають."),
            (Locale::Uk, false) => format!("Ваш предмет вицвітає: {item}."),
        }
    }

    /// C `water_damage` (trap.c:4826, :4837).
    pub fn potion_dilutes(item: &str, further: bool, locale: Locale) -> String {
        match (locale, further) {
            (Locale::En, true) => {
                format!("Your {item} {} further.", vtense(Some(item), "dilute"))
            }
            (Locale::En, false) => format!("Your {item} {}.", vtense(Some(item), "dilute")),
            (Locale::Uk, true) => format!("Розбавляється ще більше: {item}."),
            (Locale::Uk, false) => format!("Розбавляється: {item}."),
        }
    }

    /// C `wet_a_towel` (weapon.c:1048, :1051): `who` is `Yobjnam2(obj, 0)`, or
    /// the seen monster's towel.
    pub fn towel_gets_wet(who: &str, newspe: i32, was_dry: bool, locale: Locale) -> String {
        let (en, uk) = match (newspe < 3, was_dry) {
            (true, true) => ("damp", "вологим"),
            (true, false) => ("damper", "вологішим"),
            (false, true) => ("wet", "мокрим"),
            (false, false) => ("wetter", "мокрішим"),
        };
        match locale {
            Locale::En => format!("{who} gets {en}."),
            Locale::Uk => format!("{who} стає {uk}."),
        }
    }

    /// C `dry_a_towel` tells: "Your towel dries out.", or only dries.
    // C: weapon.c dry_a_towel
    pub fn towel_dries(who: &str, out: bool, locale: Locale) -> String {
        match (locale, out) {
            (Locale::En, true) => format!("{who} dries out."),
            (Locale::En, false) => format!("{who} dries."),
            (Locale::Uk, true) => format!("{who} висихає."),
            (Locale::Uk, false) => format!("{who} підсихає."),
        }
    }
}
