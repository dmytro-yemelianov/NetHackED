//! The lines of traps and terrain that every lane says (M6a H0): a trap's
//! missile, a booby-trapped door or tin, a cockatrice corpse in a hand, and
//! where a hero saved from the water finds herself.

use nethacked_types::Locale;

use crate::equipment::surface_uk;
use crate::grammar::{an, cap_the, makeplural, the};
use crate::monnam::{mon_nam, monnam_cap, MonsterView};
use crate::{t_item, Gait, Messages};

/// Why the hero touches the corpse she wields: C's `arg` of `selftouch`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelfTouch {
    /// do_wear.c:3252: "You".
    You,
    /// eat.c, do.c, hack.c, music.c, trap.c: "Falling, you".
    Falling,
    /// music.c:333: "Falling down, you".
    FallingDown,
    /// music.c:332: "Shaken, you".
    Shaken,
    /// trap.c:4134: "As you fall, you".
    AsYouFall,
    /// artifact.c:2701: "After losing your gloves, you".
    GlovesLost,
    /// polyself.c:33: "No longer petrify-resistant, you".
    NoLongerResistant,
}

/// Why a monster touches the corpse it wields: C's `arg` of `mselftouch`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonSelfTouch {
    /// music.c:274, trap.c:2000: "Falling, ".
    Falling,
    /// mon.c:5487: "No longer petrify-resistant, ".
    NoLongerResistant,
}

/// Why the hero does not fit between two rocks (C `cant_squeeze_thru`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Squeeze {
    /// 1: she is too big.
    Body,
    /// 2: she lugs too much.
    Load,
    /// 3: Sokoban does not let her.
    Sokoban,
}

impl Messages {
    /// The note `tnote` of a squeaky board where English does not name it:
    /// C's own name (`trapnote`) is the engine's.
    // C: trap.c trapnote
    pub fn board_note(tnote: u8, locale: Locale) -> Option<&'static str> {
        const UK: [&str; 12] = [
            "нота до",
            "нота ре-бемоль",
            "нота ре",
            "нота мі-бемоль",
            "нота мі",
            "нота фа",
            "нота фа-дієз",
            "нота соль",
            "нота соль-дієз",
            "нота ля",
            "нота сі-бемоль",
            "нота сі",
        ];
        match locale {
            Locale::En => None,
            Locale::Uk => UK.get(usize::from(tnote)).copied(),
        }
    }

    /// C `reset_utrap` (trap.c:1053): `You("can fly.")`.
    pub fn you_can_fly(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You can fly.",
            Locale::Uk => "Ви можете літати.",
        }
    }

    /// C `doopen_indir` and `doclose` (lock.c): a drawbridge is not opened or
    /// closed by hand.
    pub fn drawbridge_by_hand(opening: bool, raised: bool, locale: Locale) -> &'static str {
        match (locale, opening, raised) {
            (Locale::En, true, true) => "There is no obvious way to open the drawbridge.",
            (Locale::En, true, false) => "The drawbridge is already open.",
            (Locale::En, false, true) => "The drawbridge is already closed.",
            (Locale::En, false, false) => "There is no obvious way to close the drawbridge.",
            (Locale::Uk, true, true) => "Не видно, як опустити звідний міст.",
            (Locale::Uk, true, false) => "Звідний міст уже опущено.",
            (Locale::Uk, false, true) => "Звідний міст уже піднято.",
            (Locale::Uk, false, false) => "Не видно, як підняти звідний міст.",
        }
    }

    /// C `float_up` (trap.c:3943): `You("float up, out of the %s!", ..)`.
    pub fn float_out_of_the_pit(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You float up, out of the pit!",
            Locale::Uk => "Ви злітаєте вгору, геть із ями!",
        }
    }

    /// C `postmov` (monmove.c:1630): the monster eats the iron bars.
    pub fn mon_eats_bars(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} eats through the iron bars."),
            Locale::Uk => format!("{who} проїдає залізні ґрати."),
        }
    }

    /// C `postmov` (monmove.c:1635): it goes past the iron bars, `through`
    /// them if it passes walls. `gait` is how it moves (C `locomotion`).
    pub fn mon_passes_bars(mon: &MonsterView, gait: Gait, through: bool, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => {
                let passes = makeplural(&Self::locomotion(gait, "pass", locale));
                let how = if through { "through" } else { "between" };
                format!("{who} {passes} {how} the iron bars.")
            }
            Locale::Uk => {
                let passes = Self::locomotion(gait, "проходить", locale);
                let how = if through { "крізь" } else { "поміж" };
                format!("{who} {passes} {how} залізні ґрати.")
            }
        }
    }

    /// C `test_move` (hack.c:1023): `There("is an obstacle there.")`.
    pub fn there_is_an_obstacle(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "There is an obstacle there.",
            Locale::Uk => "Там перешкода.",
        }
    }

    /// C `test_move` (hack.c:1158-1169): the squeeze between two rocks.
    pub fn cannot_squeeze(why: Squeeze, locale: Locale) -> &'static str {
        match (locale, why) {
            (Locale::En, Squeeze::Sokoban) => "You cannot pass that way.",
            (Locale::En, Squeeze::Load) => "You are carrying too much to get through.",
            (Locale::En, Squeeze::Body) => "Your body is too large to fit through.",
            (Locale::Uk, Squeeze::Sokoban) => "Тут не пройти.",
            (Locale::Uk, Squeeze::Load) => "Ви несете забагато, щоб протиснутися.",
            (Locale::Uk, Squeeze::Body) => "Ваше тіло завелике, щоб протиснутися.",
        }
    }

    /// C `test_move` (hack.c:1034). Not shown yet: C needs `mention_walls`,
    /// which the engine lacks.
    pub fn cannot_pass_through_bars(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You cannot pass through the bars.",
            Locale::Uk => "Ви не можете пройти крізь ґрати.",
        }
    }

    /// C `test_move` (hack.c:1055): `pline_The("Sokoban walls resist ..")`.
    pub fn sokoban_walls_resist(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "The Sokoban walls resist your ability.",
            Locale::Uk => "Стіни Сокобану опираються вашій здібності.",
        }
    }

    /// C `test_move` (hack.c:1051): `pline("That drawbridge is up!")`.
    pub fn drawbridge_is_up(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "That drawbridge is up!",
            Locale::Uk => "Цей звідний міст піднято!",
        }
    }

    /// C `dfeature_at` and `lookat`: the doorway of an open drawbridge.
    pub fn portcullis(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "open drawbridge portcullis",
            Locale::Uk => "відкрита решітка звідного мосту",
        }
    }

    /// C `thitm` (trap.c:6733): the trap's missile misses a monster.
    pub fn almost_hit_by(mon: &MonsterView, missile: &str, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} is almost hit by {missile}!"),
            Locale::Uk => format!("{who} ледь не отримує влучання: {missile}!"),
        }
    }

    /// C `thitm` (trap.c:6741): the trap's missile hits a monster.
    pub fn hit_by(mon: &MonsterView, missile: &str, harmless: bool, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match (locale, harmless) {
            (Locale::En, true) => format!("{who} is hit by {missile} but is not harmed."),
            (Locale::En, false) => format!("{who} is hit by {missile}!"),
            (Locale::Uk, true) => format!("{who} отримує влучання без шкоди: {missile}."),
            (Locale::Uk, false) => format!("{who} отримує влучання: {missile}!"),
        }
    }

    /// C `b_trapped` (trap.c:6700): the "door" or the "tin" goes off.
    pub fn was_booby_trapped(item: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("KABOOM!!  {} was booby-trapped!", cap_the(item)),
            Locale::Uk => match item {
                "door" => "БА-БАХ!!  Двері було заміновано!".into(),
                "tin" => "БА-БАХ!!  Бляшанку було заміновано!".into(),
                _ => format!("БА-БАХ!!  Тут була пастка: {}!", t_item(item, locale)),
            },
        }
    }

    /// C `selftouch` (trap.c:3891): `why` she touches the corpse of `pmname`.
    pub fn touch_the_corpse(why: SelfTouch, pmname: &str, locale: Locale) -> String {
        let (en, uk) = match why {
            SelfTouch::You => ("You", "Ви"),
            SelfTouch::Falling => ("Falling, you", "Падаючи, ви"),
            SelfTouch::FallingDown => ("Falling down, you", "Упавши, ви"),
            SelfTouch::Shaken => ("Shaken, you", "Від струсу ви"),
            SelfTouch::AsYouFall => ("As you fall, you", "Під час падіння ви"),
            SelfTouch::GlovesLost => ("After losing your gloves, you", "Втративши рукавиці, ви"),
            SelfTouch::NoLongerResistant => (
                "No longer petrify-resistant, you",
                "Втративши стійкість до скам'яніння, ви",
            ),
        };
        match locale {
            Locale::En => format!("{en} touch the {pmname} corpse."),
            Locale::Uk => {
                let corpse = t_item(&format!("{pmname} corpse"), locale);
                format!("{uk} торкаєтеся того, що тримаєте: {corpse}.")
            }
        }
    }

    /// C `mselftouch` (trap.c:3923): a monster touches the corpse it wields;
    /// `why` is C's `arg`.
    pub fn mon_touches_corpse(
        why: Option<MonSelfTouch>,
        mon: &MonsterView,
        corpse: &str,
        locale: Locale,
    ) -> String {
        let lead = match (why, locale) {
            (None, _) => "",
            (Some(MonSelfTouch::Falling), Locale::En) => "Falling, ",
            (Some(MonSelfTouch::Falling), Locale::Uk) => "Падаючи, ",
            (Some(MonSelfTouch::NoLongerResistant), Locale::En) => "No longer petrify-resistant, ",
            (Some(MonSelfTouch::NoLongerResistant), Locale::Uk) => {
                "Втративши стійкість до скам'яніння, "
            }
        };
        let who = match why {
            Some(_) => format!("{lead}{}", mon_nam(mon, locale)),
            None => monnam_cap(mon, locale),
        };
        match locale {
            Locale::En => format!("{who} touches {corpse}."),
            Locale::Uk => format!("{who} торкається того, що тримає: {corpse}."),
        }
    }

    /// C `back_on_ground` (trap.c:5007): "You are back on solid ground.", or
    /// for a rescued hero "You find yourself ...". `surf` is C `surface`,
    /// `over` whether she levitates or flies.
    pub fn back_on_ground(rescued: bool, over: bool, surf: &str, locale: Locale) -> String {
        let you_are_back = match (locale, rescued) {
            (Locale::En, true) => "You find yourself",
            (Locale::En, false) => "You are back",
            (Locale::Uk, true) => "Ви опиняєтеся",
            (Locale::Uk, false) => "Ви знову",
        };
        let ground = matches!(surf, "floor" | "ground");
        // C ice_descr: "thin ice"
        let ice = ICETYP.iter().find(|i| i.0 == surf);
        // on the surface, not in the cloud, the air, the wall, the doorway
        let on = ground
            || ice.is_some()
            || matches!(
                surf,
                "ice" | "bridge" | "altar" | "headstone" | "stairs" | "lava" | "bottom"
            );
        let place = match locale {
            Locale::En => {
                let surf = match surf {
                    _ if ice.is_some() || surf == "ice" => surf.to_string(),
                    _ if ground => "solid ground".to_string(),
                    "stairs" | "lava" | "bottom" | "air" => the(surf),
                    _ => an(surf),
                };
                let preposit = match (on, over) {
                    (false, _) => "in",
                    (true, true) => "over",
                    (true, false) => "on",
                };
                format!("{preposit} {surf}")
            }
            Locale::Uk if ice.is_some() => {
                let (_, upon, above) = ice.copied().unwrap_or_default();
                if over {
                    format!("над {above} льодом")
                } else {
                    format!("на {upon} льоду")
                }
            }
            Locale::Uk if on && over => format!("над {}", surface_over_uk(surf)),
            Locale::Uk => match surf {
                _ if ground => "на твердій землі".into(),
                "headstone" => "на надгробку".into(),
                "bottom" => "на дні".into(),
                "cloud" => "у хмарі".into(),
                "air" => "в повітрі".into(),
                "fountain" => "у фонтані".into(),
                _ if on || surf == "doorway" => format!("на {}", surface_uk(surf)),
                _ => format!("у {}", surface_uk(surf)),
            },
        };
        format!("{you_are_back} {place}.")
    }

    /// C `rescued_from_terrain` (trap.c:5026): saved from drowning, and still
    /// at the water.
    pub fn find_yourself_of_water(midst: bool, locale: Locale) -> &'static str {
        match (locale, midst) {
            (Locale::En, true) => "You find yourself in the midst of water.",
            (Locale::En, false) => "You find yourself on top of water.",
            (Locale::Uk, true) => "Ви опиняєтеся посеред води.",
            (Locale::Uk, false) => "Ви опиняєтеся на поверхні води.",
        }
    }

    /// C `rescued_from_terrain` (trap.c:5032).
    /// `bubble`: on the Plane of Water.
    pub fn find_yourself_in_air(bubble: bool, locale: Locale) -> &'static str {
        match (locale, bubble) {
            (Locale::En, true) => "You find yourself in an air bubble.",
            (Locale::En, false) => "You find yourself in mid air.",
            (Locale::Uk, true) => "Ви опиняєтеся в повітряній бульбашці.",
            (Locale::Uk, false) => "Ви опиняєтеся в повітрі.",
        }
    }

    /// C `rescued_from_terrain` (trap.c:5040): saved from the lava, into the
    /// water or onto it.
    pub fn find_yourself_water(inside: bool, locale: Locale) -> &'static str {
        match (locale, inside) {
            (Locale::En, true) => "You find yourself in water.",
            (Locale::En, false) => "You find yourself on water.",
            (Locale::Uk, true) => "Ви опиняєтеся у воді.",
            (Locale::Uk, false) => "Ви опиняєтеся на воді.",
        }
    }

    /// C `rescued_from_terrain` (trap.c:5044).
    pub fn find_yourself_on_lava(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You find yourself on top of molten lava.",
            Locale::Uk => "Ви опиняєтеся на поверхні розплавленої лави.",
        }
    }
}

/// C `surface` names after "над" (instrumental, "over").
/// C `icetyp` of `ice_descr` (pager.c:616), with its Ukrainian adjectives.
const ICETYP: [(&str, &str, &str); 6] = [
    ("solid ice", "твердому", "твердим"),
    ("sturdy ice", "міцному", "міцним"),
    ("steady ice", "надійному", "надійним"),
    ("unsteady ice", "ненадійному", "ненадійним"),
    ("thin ice", "тонкому", "тонким"),
    ("slushy ice", "талому", "талим"),
];

fn surface_over_uk(surface: &str) -> &'static str {
    match surface {
        "ice" => "льодом",
        "bridge" => "мостом",
        "altar" => "вівтарем",
        "headstone" => "надгробком",
        "stairs" => "сходами",
        "lava" => "лавою",
        "bottom" => "дном",
        _ => "твердою землею",
    }
}
