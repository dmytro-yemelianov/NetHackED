//! The lines of teleports within a level and between levels (M6a E1), and of
//! the arrival on a level (do.c).

use nethacked_types::Locale;

use crate::equipment::surface_uk;
use crate::monnam::{mon_nam, monnam_cap, MonsterView};
use crate::Messages;

/// What a hero without the strength for a teleport lacks (teleport.c).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TeleLack {
    /// "are too weak from hunger".
    Hunger,
    /// "lack the strength".
    Strength,
    /// "lack the energy".
    Energy,
}

/// How the hero who left the dungeon upwards comes back to the surface
/// (teleport.c `escape_by_flying`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SurfaceBy {
    /// "float gently down to earth".
    Floating,
    /// "fly down to the ground".
    Flying,
    /// "find yourself back on the surface".
    LifeSaved,
}

/// What takes a monster to another level (teleport.c).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonLeavesBy {
    /// "falls into a hole".
    Hole,
    /// "falls through a trap door".
    TrapDoor,
    /// "disappears out of sight".
    Other,
}

impl Messages {
    /// C `shudder_for_moment` (teleport.c): `You1(shudder_for_moment)`.
    pub fn you_shudder(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You shudder for a moment.",
            Locale::Uk => "Ви на мить здригаєтеся.",
        }
    }

    /// C `scrolltele` (teleport.c) and `level_tele` (teleport.c):
    /// `pline("Sorry...")`.
    pub fn tele_sorry(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Sorry...",
            Locale::Uk => "На жаль...",
        }
    }

    /// C `dotele` (teleport.c): `y_n("There is a level teleporter here. Trigger it?")`.
    pub fn trigger_level_teleporter(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "There is a level teleporter here. Trigger it?",
            Locale::Uk => "Тут є телепорт між рівнями. Увімкнути його?",
        }
    }

    /// C `dotele` (teleport.c).
    pub fn vault_teleport_once(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "This is a vault teleport, usable once only.",
            Locale::Uk => "Це телепорт до сховища, він діє лише раз.",
        }
    }

    /// C `dotele` (teleport.c): `y_n("Jump in?")`.
    pub fn jump_in(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Jump in?",
            Locale::Uk => "Стрибнути?",
        }
    }

    /// C `dotele` (teleport.c): `You("%s onto the teleportation trap.",
    /// u_locomotion("jump"))`.
    pub fn onto_the_teleportation_trap(verb: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You {verb} onto the teleportation trap."),
            Locale::Uk => "Ви переміщуєтеся на телепортаційну пастку.".into(),
        }
    }

    /// C `dotele` (teleport.c): no teleportitis and no spell, or
    /// (`able`) teleportitis at too low a level.
    pub fn cannot_teleport_at_will(able: bool, knows: bool, locale: Locale) -> &'static str {
        if !able && knows {
            return match locale {
                Locale::En => "You can't cast that spell.",
                Locale::Uk => "Ви не можете промовити це закляття.",
            };
        }
        match (locale, able) {
            (Locale::En, false) => "You don't know that spell.",
            (Locale::En, true) => "You are not able to teleport at will.",
            (Locale::Uk, false) => "Ви не знаєте цього закляття.",
            (Locale::Uk, true) => "Ви не вмієте телепортуватися за бажанням.",
        }
    }

    /// C `dotele` (teleport.c): "You %s %s.", for the spell or to teleport.
    pub fn lacks_to_teleport(what: TeleLack, spell: bool, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let lack = match what {
                    TeleLack::Hunger => "are too weak from hunger",
                    TeleLack::Strength => "lack the strength",
                    TeleLack::Energy => "lack the energy",
                };
                let work = match spell {
                    true => "for a teleport spell",
                    false => "to teleport",
                };
                format!("You {lack} {work}.")
            }
            Locale::Uk => {
                let lack = match what {
                    TeleLack::Hunger => "Ви надто ослабли від голоду",
                    TeleLack::Strength => "Вам бракує сили",
                    TeleLack::Energy => "Вам бракує енергії",
                };
                let work = match spell {
                    true => "для закляття телепортації",
                    false => "щоб телепортуватися",
                };
                format!("{lack}, {work}.").replace(", для", " для")
            }
        }
    }

    /// C `dotele` (teleport.c): `check_capacity("Your concentration
    /// falters from carrying so much.")`.
    pub fn falters_from_carrying(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Your concentration falters from carrying so much.",
            Locale::Uk => "Ваша зосередженість слабне від такої ноші.",
        }
    }

    /// C `level_tele` (teleport.c): the Amulet, the endgame, Sokoban.
    pub fn very_disoriented(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You feel very disoriented for a moment.",
            Locale::Uk => "На мить ви зовсім втрачаєте орієнтацію.",
        }
    }

    /// C `level_tele` (teleport.c): the question for the level, with
    /// its hint from the second try on.
    pub fn to_what_level(again: bool, locale: Locale) -> &'static str {
        match (locale, again) {
            (Locale::En, false) => "To what level do you want to teleport?",
            (Locale::En, true) => "To what level do you want to teleport? [type a number or name]",
            (Locale::Uk, false) => "На який рівень ви хочете телепортуватися?",
            (Locale::Uk, true) => {
                "На який рівень ви хочете телепортуватися? [введіть число або назву]"
            }
        }
    }

    /// C `level_tele` (teleport.c): `pline("Oops...")`.
    pub fn tele_oops(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Oops...",
            Locale::Uk => "Ой...",
        }
    }

    /// C `level_tele` (teleport.c): `ynq("Go to Nowhere.  Are you sure?")`.
    pub fn go_to_nowhere(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Go to Nowhere.  Are you sure?",
            Locale::Uk => "Вирушити в Нікуди.  Ви впевнені?",
        }
    }

    /// C `level_tele` (teleport.c): "You %s in agony as your body
    /// begins to warp...", writhing if her form is silent.
    pub fn body_begins_to_warp(silent: bool, locale: Locale) -> &'static str {
        match (locale, silent) {
            (Locale::En, true) => "You writhe in agony as your body begins to warp...",
            (Locale::En, false) => "You scream in agony as your body begins to warp...",
            (Locale::Uk, true) => "Ви корчитеся від болю, а ваше тіло починає викривлятися...",
            (Locale::Uk, false) => "Ви кричите від болю, а ваше тіло починає викривлятися...",
        }
    }

    /// C `level_tele` (teleport.c).
    pub fn you_cease_to_exist(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You cease to exist.",
            Locale::Uk => "Ви припиняєте існувати.",
        }
    }

    /// C `level_tele` (teleport.c): `Your("possessions land on the %s
    /// with a thud.", surface(..))`.
    pub fn possessions_land(surface: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Your possessions land on the {surface} with a thud."),
            Locale::Uk => format!(
                "Ваші речі з гуркотом опиняються на {}.",
                surface_uk(surface)
            ),
        }
    }

    /// C `level_tele` (teleport.c): her life was saved.
    pub fn cloud_of_dust_coalesces(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "An energized cloud of dust begins to coalesce.",
            Locale::Uk => "Насичена енергією хмара пилу починає згущуватися.",
        }
    }

    /// C `level_tele` (teleport.c): `pack` when she carries something.
    pub fn body_rematerializes(pack: bool, locale: Locale) -> &'static str {
        match (locale, pack) {
            (Locale::En, true) => {
                "Your body rematerializes, and you gather up all your possessions."
            }
            (Locale::En, false) => "Your body rematerializes.",
            (Locale::Uk, true) => "Ваше тіло матеріалізується знову, і ви збираєте всі свої речі.",
            (Locale::Uk, false) => "Ваше тіло матеріалізується знову.",
        }
    }

    /// C `level_tele` (teleport.c): `You_cant("get there from %s.")`,
    /// from anywhere or from here.
    pub fn cant_get_there_from(anywhere: bool, locale: Locale) -> &'static str {
        match (locale, anywhere) {
            (Locale::En, true) => "You can't get there from anywhere.",
            (Locale::En, false) => "You can't get there from here.",
            (Locale::Uk, true) => "Туди не дістатися нізвідки.",
            (Locale::Uk, false) => "Звідси туди не дістатися.",
        }
    }

    /// C `level_tele` (teleport.c).
    pub fn arrive_in_heaven(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You arrive in heaven.",
            Locale::Uk => "Ви прибуваєте на небеса.",
        }
    }

    /// C `level_tele` (teleport.c): `verbalize("Thou art early, ..")`.
    pub fn thou_art_early(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "\"Thou art early, but we'll admit thee.\"",
            Locale::Uk => "«Зарано ти, та ми тебе приймемо».",
        }
    }

    /// C `level_tele` (teleport.c): the ninth level above the surface.
    pub fn cloud_nine(locale: Locale) -> [&'static str; 2] {
        match locale {
            Locale::En => [
                "You feel deliriously happy.",
                "(In fact, you're on Cloud 9!)",
            ],
            Locale::Uk => [
                "Ви почуваєтеся несамовито щасливо.",
                "(Власне, ви на сьомому небі!)",
            ],
        }
    }

    /// C `level_tele` (teleport.c).
    pub fn high_above_the_clouds(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You are now high above the clouds...",
            Locale::Uk => "Тепер ви високо над хмарами...",
        }
    }

    /// C `level_tele` (teleport.c): she falls to her death.
    pub fn plummet_to_death(locale: Locale) -> [&'static str; 2] {
        match locale {
            Locale::En => [
                "Unfortunately, you don't know how to fly.",
                "You plummet a few thousand feet to your death.",
            ],
            Locale::Uk => [
                "На жаль, ви не вмієте літати.",
                "Ви падаєте з висоти кількох тисяч футів назустріч смерті.",
            ],
        }
    }

    /// C `level_tele` (teleport.c): `You("%s.", escape_by_flying)`.
    pub fn back_to_the_surface(how: SurfaceBy, locale: Locale) -> &'static str {
        match (locale, how) {
            (Locale::En, SurfaceBy::Floating) => "You float gently down to earth.",
            (Locale::En, SurfaceBy::Flying) => "You fly down to the ground.",
            (Locale::En, SurfaceBy::LifeSaved) => "You find yourself back on the surface.",
            (Locale::Uk, SurfaceBy::Floating) => "Ви плавно опускаєтеся на землю.",
            (Locale::Uk, SurfaceBy::Flying) => "Ви злітаєте вниз, на землю.",
            (Locale::Uk, SurfaceBy::LifeSaved) => "Ви знову опиняєтеся на поверхні.",
        }
    }

    /// C `level_tele` (teleport.c): the line told on the new level.
    pub fn materialize_on_level(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You materialize on a different level!",
            Locale::Uk => "Ви матеріалізуєтеся на іншому рівні!",
        }
    }

    /// C `domagicportal` (teleport.c).
    pub fn activated_a_portal(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You activated a magic portal!",
            Locale::Uk => "Ви активували магічний портал!",
        }
    }

    /// C `domagicportal` (teleport.c): the endgame without the Amulet.
    pub fn dizzy_but_nothing(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You feel dizzy for a moment, but nothing happens...",
            Locale::Uk => "На мить вам паморочиться в голові, але нічого не стається...",
        }
    }

    /// C `domagicportal` (teleport.c): `stunmsg`, `more` if she is
    /// stunned already.
    pub fn portal_dizziness(more: bool, locale: Locale) -> &'static str {
        match (locale, more) {
            (Locale::En, false) => "You feel slightly dizzy.",
            (Locale::En, true) => "You feel dizzier.",
            (Locale::Uk, false) => "Вам трохи паморочиться в голові.",
            (Locale::Uk, true) => "Вам паморочиться в голові ще дужче.",
        }
    }

    /// C `level_tele_trap` (teleport.c): "You %s a level teleport
    /// trap!", `onto` her verb of motion, none if she triggers it herself.
    pub fn a_level_teleport_trap(onto: Option<&str>, locale: Locale) -> String {
        match (locale, onto) {
            (Locale::En, None) => "You trigger a level teleport trap!".into(),
            (Locale::En, Some(verb)) => format!("You {verb} onto a level teleport trap!"),
            (Locale::Uk, None) => "Ви вмикаєте пастку-телепорт між рівнями!".into(),
            (Locale::Uk, Some(_)) => "Ви потрапляєте на пастку-телепорт між рівнями!".into(),
        }
    }

    /// C `level_tele_trap` (teleport.c): "You briefly feel %s.",
    /// oriented for a hallucinating hero.
    pub fn briefly_feel(halluc: bool, locale: Locale) -> &'static str {
        match (locale, halluc) {
            (Locale::En, true) => "You briefly feel oriented.",
            (Locale::En, false) => "You briefly feel centered.",
            (Locale::Uk, true) => "На мить ви добре орієнтуєтеся.",
            (Locale::Uk, false) => "На мить ви відчуваєте рівновагу.",
        }
    }

    /// C `level_tele_trap` (teleport.c): "You feel %sdisoriented."
    pub fn feel_disoriented(more: bool, locale: Locale) -> &'static str {
        match (locale, more) {
            (Locale::En, true) => "You feel even more disoriented.",
            (Locale::En, false) => "You feel disoriented.",
            (Locale::Uk, true) => "Ви ще більше втрачаєте орієнтацію.",
            (Locale::Uk, false) => "Ви втрачаєте орієнтацію.",
        }
    }

    /// C `mtele_trap` (teleport.c): `who` as it was seen before the
    /// move.
    pub fn trap_disoriented(who: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{who} seems disoriented."),
            Locale::Uk => format!("{who} здається розгубленим."),
        }
    }

    /// C `mlevel_tele_trap` (teleport.c): "%s avoids the %s."
    pub fn avoids_the_hole(mon: &MonsterView, hole: bool, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match (locale, hole) {
            (Locale::En, true) => format!("{who} avoids the hole."),
            (Locale::En, false) => format!("{who} avoids the trap."),
            (Locale::Uk, true) => format!("{who} оминає діру."),
            (Locale::Uk, false) => format!("{who} оминає пастку."),
        }
    }

    /// C `mlevel_tele_trap` (teleport.c): a portal of the endgame.
    pub fn seems_to_shimmer(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} seems to shimmer for a moment."),
            Locale::Uk => format!("{who} на мить мерехтить."),
        }
    }

    /// C `mlevel_tele_trap` (teleport.c): "Suddenly, %s %s."
    pub fn suddenly_leaves(mon: &MonsterView, by: MonLeavesBy, locale: Locale) -> String {
        let who = mon_nam(mon, locale);
        match (locale, by) {
            (Locale::En, MonLeavesBy::Hole) => format!("Suddenly, {who} falls into a hole."),
            (Locale::En, MonLeavesBy::TrapDoor) => {
                format!("Suddenly, {who} falls through a trap door.")
            }
            (Locale::En, MonLeavesBy::Other) => {
                format!("Suddenly, {who} disappears out of sight.")
            }
            (Locale::Uk, MonLeavesBy::Hole) => format!("Раптом {who} падає в діру."),
            (Locale::Uk, MonLeavesBy::TrapDoor) => format!("Раптом {who} провалюється в люк."),
            (Locale::Uk, MonLeavesBy::Other) => format!("Раптом {who} зникає з очей."),
        }
    }

    /// C `hellish_smoke_mesg` (do.c): `pline("It is %s here.")`.
    pub fn it_is_hot_here(hot: bool, locale: Locale) -> &'static str {
        match (locale, hot) {
            (Locale::En, true) => "It is hot here.",
            (Locale::En, false) => "It is cold here.",
            (Locale::Uk, true) => "Тут спекотно.",
            (Locale::Uk, false) => "Тут холодно.",
        }
    }

    /// C `hellish_smoke_mesg` (do.c): `You("%s smoke...")`.
    pub fn smells_smoke(smells: bool, locale: Locale) -> &'static str {
        match (locale, smells) {
            (Locale::En, true) => "You smell smoke...",
            (Locale::En, false) => "You sense smoke...",
            (Locale::Uk, true) => "Ви чуєте запах диму...",
            (Locale::Uk, false) => "Ви відчуваєте дим...",
        }
    }

    /// C `temperature_change_msg` (do.c): `pline_The("heat %s gone.")`.
    pub fn heat_is_gone(from_hell: bool, locale: Locale) -> &'static str {
        match (locale, from_hell) {
            (Locale::En, true) => "The heat and smoke are gone.",
            (Locale::En, false) => "The heat is gone.",
            (Locale::Uk, true) => "Спека й дим зникли.",
            (Locale::Uk, false) => "Спека зникла.",
        }
    }

    /// C `temperature_change_msg` (do.c).
    pub fn out_of_the_cold(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You are out of the cold.",
            Locale::Uk => "Холод лишився позаду.",
        }
    }

    /// C `goto_level` (do.c): the quest's first level without the
    /// leader's leave.
    pub fn force_prevents_descending(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "A mysterious force prevents you from descending.",
            Locale::Uk => "Таємнича сила не дає вам спуститися.",
        }
    }
}
