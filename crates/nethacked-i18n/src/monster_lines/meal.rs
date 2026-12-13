//! What a monster picks up and eats, and what the meal does to it (C mon.c,
//! dogmove.c, muse.c).

use nethacked_types::Locale;

use crate::equipment::surface_onto_uk;
use crate::grammar::{an, cap_the, s_suffix};
use crate::monnam::{monnam_cap, MonsterView};
use crate::{capitalize_first, Messages};

/// What the hero hears of a meal she does not see.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MealSound {
    /// C `meatmetal`.
    Crunching,
    /// C `meatobj`, for each thing eaten and for one engulfed.
    Slurping,
    /// C `meatobj`, for several engulfed.
    SeveralSlurping,
    /// C `meatcorpse`.
    Masticating,
}

/// What a monster shows of a resistance it ate (C `mon_give_prop`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum MealGift {
    Fire,
    Cold,
    Sleep,
    Disintegration,
    Shock,
    Poison,
}

/// How a monster that ate a stalker looks now (C `mon_givit`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fading {
    /// The hero does not spot it any more.
    Vanishes,
    /// A mummy wrapping shows it.
    Flickers,
    /// She sees invisible things.
    Invisible,
}

impl Messages {
    /// C `mpickgold` (mon.c:1838): "gold", or "money" of another metal.
    pub fn mon_picks_up_gold(mon: &MonsterView, gold: bool, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match (locale, gold) {
            (Locale::En, true) => format!("{who} picks up some gold."),
            (Locale::En, false) => format!("{who} picks up some money."),
            (Locale::Uk, true) => format!("{who} підбирає золото."),
            (Locale::Uk, false) => format!("{who} підбирає гроші."),
        }
    }

    /// C `mpickstuff` (mon.c:1898).
    pub fn mon_picks_up(mon: &MonsterView, item: &str, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} picks up {item}."),
            Locale::Uk => format!("{who} підбирає {item}."),
        }
    }

    /// C `meatmetal`, `meatobj`, `meatcorpse` (mon.c:1490, 1618, 1701).
    pub fn mon_eats(mon: &MonsterView, item: &str, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} eats {item}!"),
            Locale::Uk => format!("{who} поїдає {item}!"),
        }
    }

    /// C `meatmetal` (mon.c:1500): a rust monster and what does not rust.
    pub fn mon_spits_out(mon: &MonsterView, item: &str, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} spits {item} out in disgust!"),
            Locale::Uk => format!("{who} з огидою випльовує {item}!"),
        }
    }

    /// C `meatobj` (mon.c:1603-1605): one thing is named, more are "several
    /// objects" (no name).
    pub fn mon_engulfs(mon: &MonsterView, item: Option<&str>, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match (locale, item) {
            (Locale::En, Some(item)) => format!("{who} engulfs {item}."),
            (Locale::En, None) => format!("{who} engulfs several objects."),
            (Locale::Uk, Some(item)) => format!("{who} поглинає {item}."),
            (Locale::Uk, None) => format!("{who} поглинає кілька предметів."),
        }
    }

    /// C `You_hear` of a meal (mon.c:1513, 1627, 1645, 1706). `dreams`: the
    /// hero is unconscious.
    pub fn you_hear_a_meal(sound: MealSound, dreams: bool, locale: Locale) -> String {
        use MealSound::{Crunching, Masticating, SeveralSlurping, Slurping};
        let (you, what) = match locale {
            Locale::En => (
                if dreams {
                    "You dream that you hear"
                } else {
                    "You hear"
                },
                match sound {
                    Crunching => "a crunching sound",
                    Slurping => "a slurping sound",
                    SeveralSlurping => "several slurping sounds",
                    Masticating => "a masticating sound",
                },
            ),
            Locale::Uk => (
                if dreams {
                    "Вам сниться, що ви чуєте"
                } else {
                    "Ви чуєте"
                },
                match sound {
                    Crunching => "хрускіт",
                    Slurping => "сьорбання",
                    SeveralSlurping => "кілька сьорбань",
                    Masticating => "плямкання",
                },
            ),
        };
        format!("{you} {what}.")
    }

    /// C `meatobj` (mon.c:1623): a scroll labeled YUM YUM.
    pub fn yum(blessed: bool, locale: Locale) -> &'static str {
        match (locale, blessed) {
            (Locale::En, true) => "Yum!",
            (Locale::En, false) => "Yum.",
            (Locale::Uk, true) => "Ням!",
            (Locale::Uk, false) => "Ням.",
        }
    }

    /// C `meatbox` (mon.c:1367); `container` is `xname`, `surface` C's
    /// `surface(x, y)`.
    pub fn contents_spill_out(container: &str, surface: &str, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let whose = s_suffix(&cap_the(container));
                format!("{whose} contents spill out onto the {surface}.")
            }
            Locale::Uk => {
                let (name, onto) = (capitalize_first(container), surface_onto_uk(surface));
                format!("{name}: вміст висипається на {onto}.")
            }
        }
    }

    /// C `m_consume_obj` (mon.c:1437).
    pub fn mon_turns_to_stone(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} turns to stone!"),
            Locale::Uk => format!("{who} обертається на камінь!"),
        }
    }

    /// C `mcureblindness` (muse.c:2878).
    pub fn mon_can_see_again(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} can see again."),
            Locale::Uk => format!("{who} знову бачить."),
        }
    }

    /// C `mon_give_prop` (mon.c:1735-1752).
    pub fn mon_gains_resistance(mon: &MonsterView, gift: MealGift, locale: Locale) -> String {
        use MealGift::{Cold, Disintegration, Fire, Poison, Shock, Sleep};
        let how = match locale {
            Locale::En => match gift {
                Fire => "shivers slightly",
                Cold => "looks quite warm",
                Sleep => "looks wide awake",
                Disintegration => "looks very firm",
                Shock => "crackles with static electricity",
                Poison => "looks healthy",
            },
            Locale::Uk => match gift {
                Fire => "злегка тремтить",
                Cold => "пашить теплом",
                Sleep => "геть не хоче спати",
                Disintegration => "здається дуже міцною істотою",
                Shock => "потріскує статичною електрикою",
                Poison => "має здоровий вигляд",
            },
        };
        format!("{} {how}.", monnam_cap(mon, locale))
    }

    /// C `mon_givit` (mon.c:1808). The name is the one from before.
    pub fn mon_fades(mon: &MonsterView, how: Fading, locale: Locale) -> String {
        let what = match (locale, how) {
            (Locale::En, Fading::Vanishes) => "vanishes",
            (Locale::En, Fading::Flickers) => "seems to flicker",
            (Locale::En, Fading::Invisible) => "becomes invisible",
            (Locale::Uk, Fading::Vanishes) => "зникає",
            (Locale::Uk, Fading::Flickers) => "ніби мерехтить",
            (Locale::Uk, Fading::Invisible) => "стає невидимою істотою",
        };
        format!("{} {what}.", monnam_cap(mon, locale))
    }

    /// C `quickmimic` (dogmove.c:1532): a pet that ate a mimic takes a shape
    /// in sight. `what` is its new look, `pet` C's `y_monnam` from before.
    pub fn mimic_appears(what: &str, pet: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You see {} appear where {pet} was!", an(what)),
            Locale::Uk => format!("Ви бачите, як на місці істоти ({pet}) з'являється {what}!"),
        }
    }

    /// C `quickmimic` (dogmove.c:1537): the hero sees no change.
    pub fn mimic_feels_like(what: &str, pet: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You sense that {pet} feels rather {what}-ish."),
            Locale::Uk => format!("Ви відчуваєте, що {pet} чимось нагадує {what}."),
        }
    }
}
