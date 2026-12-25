//! What tins say: opening them, making them (C eat.c `start_tin`, `opentin`,
//! `consume_tin`; apply.c `use_tinning_kit`). Names come from the engine, in
//! the nominative.
use crate::grammar::{an, makeplural, the};
use crate::{t_monster, Messages};
use nethacked_types::Locale;

/// A line about a tin that names nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TinLine {
    /// `start_tin`.
    BiteMetal,
    CannotHandle,
    LikeMagic,
    SeemsEasy,
    EasilyOpen,
    NotSoEasy,
    /// `opentin`.
    GiveUp,
    Succeed,
    /// `consume_tin`.
    AirSouffle,
    DehydratedWater,
    Empty,
    Discard,
    Spinach,
    /// `use_tin_opener`.
    NoTin,
    /// `use_tinning_kit`.
    OutOfTins,
    PartlyEaten,
    WarPreservesNot,
    CorpseEvades,
    Insubstantial,
    YouBoughtIt,
}

impl TinLine {
    pub fn text(self, locale: Locale) -> &'static str {
        let (en, uk) = match self {
            Self::BiteMetal => (
                "You bite right into the metal tin...",
                "Ви вгризаєтеся просто в металеву бляшанку...",
            ),
            Self::CannotHandle => (
                "You cannot handle the tin properly to open it.",
                "Ви не можете як слід узяти бляшанку, щоб відкрити її.",
            ),
            Self::LikeMagic => (
                "The tin opens like magic!",
                "Бляшанка відкривається, мов за помахом чарівної палички!",
            ),
            Self::SeemsEasy => (
                "The tin seems easy to open.",
                "Здається, бляшанку легко відкрити.",
            ),
            Self::EasilyOpen => ("You easily open the tin.", "Ви легко відкриваєте бляшанку."),
            Self::NotSoEasy => (
                "It is not so easy to open this tin.",
                "Відкрити цю бляшанку не так і легко.",
            ),
            Self::GiveUp => (
                "You give up your attempt to open the tin.",
                "Ви облишаєте спроби відкрити бляшанку.",
            ),
            Self::Succeed => (
                "You succeed in opening the tin.",
                "Вам вдається відкрити бляшанку.",
            ),
            _ => return self.inside(locale),
        };
        if locale == Locale::En {
            en
        } else {
            uk
        }
    }

    /// What is in the tin, or was to be.
    fn inside(self, locale: Locale) -> &'static str {
        let (en, uk) = match self {
            Self::AirSouffle => (
                "It's full of air elemental souffle.",
                "У ній повно суфле з повітряного елементаля.",
            ),
            Self::DehydratedWater => (
                "It's full of dehydrated water.",
                "У ній повно зневодненої води.",
            ),
            Self::Empty => ("It turns out to be empty.", "Вона виявляється порожньою."),
            Self::Discard => (
                "You discard the open tin.",
                "Ви викидаєте відкриту бляшанку.",
            ),
            Self::Spinach => ("It contains spinach.", "У ній шпинат."),
            Self::NoTin => (
                "You have no tin to open.",
                "У вас немає бляшанки, яку можна відкрити.",
            ),
            Self::OutOfTins => (
                "You seem to be out of tins.",
                "Схоже, бляшанки у вас скінчилися.",
            ),
            Self::PartlyEaten => (
                "You cannot tin something which is partly eaten.",
                "Не можна законсервувати надкушене.",
            ),
            Self::WarPreservesNot => (
                "Yes...  But War does not preserve its enemies...",
                "Так...  Але Війна не консервує своїх ворогів...",
            ),
            Self::CorpseEvades => (
                "The corpse evades your grasp.",
                "Труп вислизає з ваших рук.",
            ),
            Self::Insubstantial => (
                "That's too insubstantial to tin.",
                "Це надто безтілесне, щоб консервувати.",
            ),
            _ => (
                "You tin it, you bought it!",
                "Законсервували - значить, купили!",
            ),
        };
        if locale == Locale::En {
            en
        } else {
            uk
        }
    }
}

/// How `consume_tin` names what the tin holds: C's `which`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TinMeat<'a> {
    /// "chicken", to who does not turn to stone.
    Chicken,
    /// "newts".
    Many(&'a str),
    /// A proper name.
    Name(&'a str),
    /// "the Oracle".
    Unique(&'a str),
}

/// Who she feels like after spinach.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sailor {
    Popeye,
    /// She hallucinates.
    Sweepea,
    OliveOyl,
    Bluto,
}

/// C `tintxts[].txt` in Ukrainian.
fn way_uk(txt: &str) -> &str {
    match txt {
        "rotten" => "гниле",
        "homemade" => "домашнє",
        "soup made from" => "суп",
        "french fried" => "смажене у фритюрі",
        "pickled" => "мариноване",
        "boiled" => "варене",
        "smoked" => "копчене",
        "dried" => "сушене",
        "deep fried" => "смажене в олії",
        "szechuan" => "по-сичуанськи",
        "broiled" => "печене",
        "stir fried" => "швидко підсмажене",
        "sauteed" => "соте",
        "candied" => "зацукроване",
        "pureed" => "пюре",
        other => other,
    }
}

impl Messages {
    /// C `start_tin`; `tool` is `yobjnam(uwep, 0)`.
    pub fn using_tool_on_tin(tool: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Using {tool} you try to open the tin."),
            Locale::Uk => format!("Ви намагаєтеся відкрити бляшанку. Знаряддя: {tool}."),
        }
    }

    /// C `start_tin`, her fingers slippery.
    pub fn tin_slips(fingers: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("The tin slips from your {fingers}."),
            Locale::Uk => "Бляшанка вислизає з ваших пальців.".into(),
        }
    }

    /// C `consume_tin`: "It smells like newts."
    pub fn tin_smells_like(what: TinMeat<'_>, locale: Locale) -> String {
        let en = locale == Locale::En;
        let what = match what {
            TinMeat::Chicken if en => "chicken".to_string(),
            TinMeat::Chicken => "курка".into(),
            TinMeat::Many(name) if en => makeplural(name),
            TinMeat::Unique(name) if en => the(name),
            TinMeat::Name(name) if en => name.into(),
            TinMeat::Many(name) | TinMeat::Unique(name) | TinMeat::Name(name) => {
                t_monster(name, locale)
            }
        };
        match locale {
            Locale::En => format!("It smells like {what}."),
            Locale::Uk => format!("Пахне так: {what}."),
        }
    }

    /// C `consume_tin`: `way` is `tintxts[r].txt`.
    pub fn consume_tinned(way: &str, name: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You consume {way} {name}."),
            Locale::Uk => format!(
                "Ви з'їдаєте: {} ({}).",
                t_monster(name, locale),
                way_uk(way)
            ),
        }
    }

    /// C `consume_tin` of a greasy one; `fingers` is `fingers_or_gloves`'s.
    pub fn greasy_meal(way: &str, fingers: &str, already: bool, locale: Locale) -> String {
        match (locale, already) {
            (Locale::En, _) => {
                let how = if already { "even more" } else { "very" };
                format!("Eating {way} food made your {fingers} {how} slippery.")
            }
            (Locale::Uk, true) => "Від жирної їжі ваші руки стають ще слизькішими.".into(),
            (Locale::Uk, false) => "Від жирної їжі ваші руки стають дуже слизькими.".into(),
        }
    }

    /// C `consume_tin` of cursed spinach; its colour is for who sees it.
    pub fn decaying_substance(seen: bool, locale: Locale) -> &'static str {
        match (locale, seen) {
            (Locale::En, true) => "It contains some decaying green substance.",
            (Locale::En, false) => "It contains some decaying substance.",
            (Locale::Uk, true) => "У ній якась зелена гнила речовина.",
            (Locale::Uk, false) => "У ній якась гнила речовина.",
        }
    }

    /// C `consume_tin` of spinach.
    pub fn feel_like_sailor(who: Sailor, locale: Locale) -> &'static str {
        match (locale, who) {
            (Locale::En, Sailor::Popeye) => "This makes you feel like Popeye!",
            (Locale::En, Sailor::Sweepea) => "This makes you feel like Swee'pea!",
            (Locale::En, Sailor::OliveOyl) => "This makes you feel like Olive Oyl!",
            (Locale::En, Sailor::Bluto) => "This makes you feel like Bluto!",
            (Locale::Uk, Sailor::Popeye) => "Ви почуваєтеся моряком Попаєм!",
            (Locale::Uk, Sailor::Sweepea) => "Ви почуваєтеся Горошинкою!",
            (Locale::Uk, Sailor::OliveOyl) => "Ви почуваєтеся Олів Ойл!",
            (Locale::Uk, Sailor::Bluto) => "Ви почуваєтеся Блуто!",
        }
    }

    /// C `use_tinning_kit` without gloves; `corpse` is `cxname`'s. A stone
    /// golem's form survives it.
    pub fn tin_barehanded(corpse: &str, survives: bool, locale: Locale) -> String {
        match (locale, survives) {
            (Locale::En, true) => format!("You tin {} without wearing gloves.", an(corpse)),
            (Locale::En, false) => format!(
                "Tinning {} without wearing gloves is a fatal mistake...",
                an(corpse)
            ),
            (Locale::Uk, true) => format!("Ви консервуєте без рукавичок: {corpse}."),
            (Locale::Uk, false) => {
                format!("Консервувати без рукавичок ({corpse}) - фатальна помилка...")
            }
        }
    }

    /// C `use_tinning_kit`: `tin` is `doname`'s.
    pub fn cannot_pick_up_tin(tin: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You make, but cannot pick up, {tin}."),
            Locale::Uk => format!("Ви зробили, але не можете підняти: {tin}."),
        }
    }
}
