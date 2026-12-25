//! The end of the game: C end.c `done` (with `savelife`), `done_in_by` and
//! `really_done`'s score, hack.c `losehp`'s death, and mon.c `mondead`'s
//! `mvitals[].died`. The score's running part, C `u.urexp`, is
//! `HeroProgress::urexp`, kept by `more_experienced`.

use std::collections::BTreeMap;

use nethacked_arena::ActorRecord;
use nethacked_data::MonsterSpeciesId;
use nethacked_i18n::Messages;
use nethacked_types::Locale;
use serde::{Deserialize, Serialize};

use crate::ball::OVERRIDE_RESTRICTION;
use crate::gods::{A_CURRENT, A_ORIGINAL};
use crate::progress::HeroProgress;
use crate::world::{KillerFormat, SimulationWorld};
use crate::GameEvent;

pub(crate) mod delayed;
mod helpless;
mod savelife;

/// C `pickup.c` killer of a bag of holding's explosion.
pub const MAGICAL_EXPLOSION: &str = "magical explosion";
/// C `really_done` killer of a quit at 0 HP.
const CHARONS_BOAT: &str = "quit while already on Charon's boat";

/// C `enum game_end_types` (hack.h), in C's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum EndHow {
    Died,
    Choking,
    Poisoning,
    Starving,
    Drowning,
    Burning,
    Dissolved,
    Crushing,
    Stoning,
    TurnedSlime,
    Genocided,
    Panicked,
    Tricked,
    Quit,
    Escaped,
    Ascended,
}

/// C `svk.killer`: the name and how "killed by" introduces it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Killer {
    pub format: KillerFormat,
    pub name: String,
}

impl Default for Killer {
    /// C's reset value: `KILLED_BY_AN` and no name.
    fn default() -> Self {
        Self::an("")
    }
}

impl Killer {
    /// `KILLED_BY_AN`: "killed by a jackal".
    pub fn an(name: impl Into<String>) -> Self {
        let name = name.into();
        let format = KillerFormat::KilledByAn;
        Self { format, name }
    }

    /// `KILLED_BY`: "killed by life drainage".
    pub fn by(name: impl Into<String>) -> Self {
        let name = name.into();
        let format = KillerFormat::KilledBy;
        Self { format, name }
    }

    /// `NO_KILLER_PREFIX`: the name alone.
    pub fn bare(name: impl Into<String>) -> Self {
        let name = name.into();
        let format = KillerFormat::NoKillerPrefix;
        Self { format, name }
    }

    /// C `topten.c formatkiller` without the helplessness suffix:
    /// "killed by a jackal". Ukrainian takes no article.
    pub fn text(&self, how: EndHow, locale: Locale) -> String {
        let name = Messages::killer_name(&self.name, locale);
        let (prefix, name) = match self.format {
            KillerFormat::NoKillerPrefix => ("", name),
            KillerFormat::KilledByAn if locale == Locale::En => (
                Messages::killed_by_prefix(how as usize, locale),
                nethacked_i18n::an(&name),
            ),
            _ => (Messages::killed_by_prefix(how as usize, locale), name),
        };
        let field_safe = |c| match c {
            ',' => ';',
            '=' => '_',
            '\t' => ' ',
            c => c,
        };
        let name: String = name.chars().map(field_safe).collect();
        format!("{prefix}{name}")
    }
}

/// One link of C's chain of delayed killers (`struct kinfo`, hack.h:598,
/// the links after `svk.killer`): the cause of a death that comes later
/// (stoning, sliming, sickness), kept by the property that will kill.
/// Saved with the game as C's `save_killers` (end.c:1760) saves the chain.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DelayedKiller {
    /// C `kinfo.id`: the `uprops` key (`STONED`, `SLIMED`, `SICK`, ...).
    pub id: i32,
    pub killer: Killer,
}

/// How and when the game ended (C `really_done`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameEnd {
    pub how: EndHow,
    pub killer: Killer,
    /// C `svm.moves` at the end.
    pub turn: u64,
    /// C `depth(&u.uz)`.
    pub depth: i32,
    /// C `deepest_lev_reached(FALSE)`.
    pub deepest: i32,
    /// C `deepest_lev_reached(TRUE)`, the record's `maxlvl`: the Quest is left
    /// out.
    pub maxlvl: i32,
    /// The points: C `u.urexp` after `really_done`'s additions.
    pub score: i64,
    /// C `gd.done_money`: her gold, with what her containers hold.
    pub done_money: i64,
}

/// End-of-game bookkeeping. Old saves load as a game in progress with no
/// starting gold, no deaths and nothing vanquished.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EndState {
    /// C `u.umoney0`: gold carried at the start; the score counts the gain.
    #[serde(default)]
    pub umoney0: u32,
    /// C `u.umortality`: deaths, survived ones included.
    #[serde(default)]
    pub umortality: u32,
    /// C `svm.mvitals[].died` by species (C's `uchar`, so at most 255).
    #[serde(default)]
    pub died: BTreeMap<MonsterSpeciesId, u8>,
    /// C `svk.killer.next`: the chain of delayed killers, in C's order.
    #[serde(default)]
    pub delayed_killers: Vec<DelayedKiller>,
    /// C's `o_id` of the hero's coins (`splitobj` numbers the thief's part
    /// from it, steal.c:105); `None` while the hero has none, or the coins of
    /// her start, which the engine does not number.
    #[serde(default)]
    pub gold_oid: Option<u32>,
    /// Set when the game has ended.
    #[serde(default)]
    pub game: Option<GameEnd>,
}

impl EndState {
    pub(crate) fn new(umoney0: u32) -> Self {
        Self {
            umoney0,
            ..Self::default()
        }
    }
}

/// C `more_experienced(exper, rexp)` (exper.c): `u.uexp += exper` and
/// `u.urexp += 4 * exper + rexp`, capped instead of wrapping.
pub(crate) fn more_experienced(progress: &mut HeroProgress, exper: u64, rexp: i64) {
    progress.exp = progress.exp.saturating_add(exper);
    let rexpincr = i64::try_from(exper).unwrap_or(i64::MAX).saturating_mul(4);
    progress.urexp = progress.urexp.saturating_add(rexpincr.saturating_add(rexp));
}

/// C `really_done`'s score (end.c): `u.urexp` plus the gold gained (less a
/// tenth for a death), 50 per level below the first and 1000 per level below
/// 20 (at most 10), doubled for one who ascended to her `own_god`, the original one, but only
/// half as much more for a `convert` whom a helm brought back to it.
fn final_score(
    urexp: i64,
    gold_gain: i64,
    (how, own_god, convert): (EndHow, bool, bool),
    deepest: i32,
) -> i64 {
    let mut tmp = gold_gain.max(0);
    if how < EndHow::Panicked {
        tmp -= tmp / 10;
    }
    let deepest = i64::from(deepest);
    tmp += 50 * (deepest - 1);
    if deepest > 20 {
        tmp += 1000 * if deepest > 30 { 10 } else { deepest - 20 };
    }
    let urexp = urexp.saturating_add(tmp);
    if how == EndHow::Ascended && own_god {
        urexp.saturating_add(if convert { urexp / 2 } else { urexp })
    } else {
        urexp
    }
}

/// C `done`'s killer defaults (end.c).
fn done_killer(how: EndHow, mut killer: Killer) -> Killer {
    if how == EndHow::Ascended || (killer.name.is_empty() && how == EndHow::Genocided) {
        killer.format = KillerFormat::NoKillerPrefix;
    }
    if killer.name.is_empty() && matches!(how, EndHow::Starving | EndHow::Burning) {
        killer.format = KillerFormat::KilledBy;
    }
    if killer.name.is_empty() || how >= EndHow::Panicked {
        killer.name = Messages::death_name(how as usize).into();
    }
    killer
}

fn say(events: &mut Vec<GameEvent>, text: &str) {
    events.push(GameEvent::LogMessage { text: text.into() });
}

impl SimulationWorld {
    /// C `done(how)` (end.c): fills in the killer, zeroes HP for a death,
    /// lets a worn amulet of life saving save the hero (`savelife`), and
    /// otherwise ends the game with `really_done`'s score. Does nothing once
    /// the game has ended.
    pub fn end_game(&mut self, how: EndHow, killer: Killer) -> Vec<GameEvent> {
        let mut events = Vec::new();
        if self.ending.game.is_some() {
            return events;
        }
        let killer = done_killer(how, killer);
        if how < EndHow::Panicked {
            self.ending.umortality += 1;
            self.zero_hero_hp();
        }
        if how <= EndHow::Genocided && self.lifesaved() {
            self.use_up_lifesaver(how, &mut events);
            if how != EndHow::Genocided {
                return events;
            }
            say(&mut events, Messages::still_genocided(self.locale));
        }
        // C really_done: a death on the first move.
        if self.scheduler.turn <= 1 && how < EndHow::Panicked {
            say(&mut events, Messages::do_not_pass_go(self.locale));
        }
        self.really_done(how, killer, &mut events);
        events
    }

    /// How the game ended, once it has.
    pub fn game_end(&self) -> Option<&GameEnd> {
        self.ending.game.as_ref()
    }

    /// The end as C's `formatkiller` tells it: "killed by a jackal".
    pub fn killer_text(&self) -> Option<String> {
        let end = self.ending.game.as_ref()?;
        Some(end.killer.text(end.how, self.locale))
    }

    /// C `u.urexp`: the score so far; once the game has ended, the points.
    pub fn score_experience(&self) -> i64 {
        self.progress.urexp
    }

    /// C `mvitals[].died` by species in C's `mons[]` order: (name, count).
    pub fn vanquished(&self) -> Vec<(String, u32)> {
        let named = |(id, n): (&MonsterSpeciesId, &u8)| {
            let def = self.ruleset.monster_by_id(*id)?;
            Some((def.name.clone(), u32::from(*n)))
        };
        self.ending.died.iter().filter_map(named).collect()
    }

    /// The number C shows for the hero's level (`In_quest(&u.uz) ?
    /// dunlev(&u.uz) : depth(&u.uz)`).
    pub fn shown_level(&self) -> i32 {
        match self.In_quest(self.u_uz()) {
            true => self.dunlev() as i32,
            false => self.cur_depth(),
        }
    }

    /// C `deepest_lev_reached(FALSE)` over the levels the hero has been on
    /// (this one and the cached ones): the depth below the surface, not the
    /// number in the branch.
    pub fn deepest_level(&self) -> i32 {
        self.dungeon.deepest_lev_reached(false)
    }

    /// C `done_in_by(mtmp, how)` (end.c): "You die..." (or "You turn to
    /// stone...") with the monster as the killer (`done_in_by_killer`).
    pub(crate) fn done_in_by(
        &mut self,
        mon: &ActorRecord,
        how: EndHow,
        events: &mut Vec<GameEvent>,
    ) {
        if self.ending.game.is_some() {
            return;
        }
        let line = if how == EndHow::Stoning {
            Messages::petrification_death(self.locale)
        } else {
            Messages::you_die(self.locale)
        };
        say(events, line);
        let killer = self.done_in_by_killer(mon);
        self.fix_multi_reason_for(mon.mon.m_id);
        events.extend(self.end_game(how, killer));
    }

    /// C `losehp(n, knam, k_format)` (hack.c) through `damage_hero`: at
    /// death "You die..." and `done(DIED)`. Returns whether the game ended.
    pub(crate) fn losehp(&mut self, n: i32, killer: Killer, events: &mut Vec<GameEvent>) -> bool {
        self.end_running(true);
        if n > 0 && self.ending.game.is_none() {
            events.push(GameEvent::HeroHurt);
        }
        let form = self.hero.upolyd();
        if self.ending.game.is_none() && self.damage_hero(n, events) {
            say(events, Messages::you_die(self.locale));
            events.extend(self.end_game(EndHow::Died, killer));
        } else if n > 0 && self.ending.game.is_none() {
            self.wails_when_low(form, events);
        }
        self.ending.game.is_some()
    }

    /// C `losexp(drainer)` at level 1 (exper.c): `done(DIED)`, "killed by
    /// <drainer>". Returns whether the game ended (not when life-saved).
    pub(crate) fn drained_to_death(&mut self, drainer: &str, events: &mut Vec<GameEvent>) -> bool {
        events.extend(self.end_game(EndHow::Died, Killer::by(drainer)));
        self.ending.game.is_some()
    }

    /// C `poisoned`'s killer (attrib.c): a unique monster is "the X" (unless
    /// its name is a proper name) with `KILLED_BY`, as is a name with its own
    /// article; anything else is `KILLED_BY_AN`.
    pub(crate) fn poison_killer(&self, pkiller: &str) -> Killer {
        let lower = pkiller.to_ascii_lowercase();
        let has_article = ["the ", "an ", "a "].iter().any(|a| lower.starts_with(a));
        match self.ruleset.monster(pkiller) {
            Some(d) if d.is_unique && !nethacked_data::mondata::type_is_pname(d) => {
                Killer::by(format!("the {pkiller}"))
            }
            Some(d) if d.is_unique => Killer::by(pkiller),
            _ if has_article => Killer::by(pkiller),
            _ => Killer::an(pkiller),
        }
    }

    /// C `poisoned`'s fatal end (attrib.c): `done(POISONING)`, or `DIED`
    /// when the killer already says "poison". Returns whether the game ended.
    pub(crate) fn poisoned_to_death(&mut self, pkiller: &str, events: &mut Vec<GameEvent>) -> bool {
        let how = if pkiller.to_ascii_lowercase().contains("poison") {
            EndHow::Died
        } else {
            EndHow::Poisoning
        };
        let killer = self.poison_killer(pkiller);
        events.extend(self.end_game(how, killer));
        self.ending.game.is_some()
    }

    /// `GameEvent::Victory`, then `done(ASCENDED)`.
    pub(crate) fn ascend(&mut self, events: &mut Vec<GameEvent>) {
        events.push(GameEvent::Victory);
        events.extend(self.end_game(EndHow::Ascended, Killer::default()));
    }

    /// C `done`: `u.uhp = u.mh = 0` for a death.
    fn zero_hero_hp(&mut self) {
        if let Some(p) = self.arena.actors.get_mut(self.player_id) {
            p.hp = 0;
            p.is_dead = true;
        }
        self.hero.base_hp = 0;
        self.hero.mh = 0;
    }

    /// C `really_done` (end.c): the quit and escape killer formats, the
    /// score and the end record.
    // not modelled: bones (M8): the pets kept by `keepdogs` (end.c:1298),
    // the hero's grave (`make_grave`) and corpse of `mk_named_object` (end.c:1313) and
    // `savebones` (end.c:1365), and the call of `finish_paybill` for what
    // `paybill` took (end.c:1302, only before bones); the end pages (M8): the pets with their `mon_nam`
    // (end.c:1456) and the valuables, each a `mksobj` named with its
    // `currency` and freed by `obfree` (end.c:1501-1512)
    // C: end.c really_done
    fn really_done(&mut self, mut how: EndHow, mut killer: Killer, ev: &mut Vec<GameEvent>) {
        if how == EndHow::Quit {
            killer.format = KillerFormat::NoKillerPrefix;
            if self
                .arena
                .actors
                .get(self.player_id)
                .is_some_and(|p| p.hp == 0)
            {
                how = EndHow::Died;
                self.ending.umortality += 1;
                killer.name = CHARONS_BOAT.into();
            }
        }
        if matches!(how, EndHow::Escaped | EndHow::Panicked) {
            killer.format = KillerFormat::NoKillerPrefix;
        }
        self.fixup_death(how);
        if how != EndHow::Panicked {
            // not modelled: done_stopprint, the player's escape from the
            // end's lines (M8): `silently` is FALSE
            let silently = false;
            // these affect score and/or bones, but avoid them during panic
            let croaked = if how == EndHow::Escaped {
                -1
            } else {
                i32::from(how != EndHow::Quit)
            };
            let _taken = self.paybill(croaked, silently, ev);
            self.paygd(silently, ev);
            self.clearpriests();
        }
        // not modelled: can_make_bones (M8), without which C leaves the object
        // on its way
        if how < EndHow::Genocided && self.launch_in_progress() {
            self.force_launch_placement(ev);
        }
        // swallowed or between levels, they were off the map
        self.lift_covet_and_placebc(OVERRIDE_RESTRICTION, ev);
        let deepest = self.deepest_level();
        let umoney = i64::from(self.player_gold) + self.hidden_gold(true);
        let gain = umoney - i64::from(self.ending.umoney0);
        let own_god =
            crate::peace::alignment_type(self.hero_alignment()) == self.ualignbase_original();
        let bases = &self.gods.ualignbase;
        let convert = bases[A_CURRENT] != bases[A_ORIGINAL];
        let how_god = (how, own_god, convert);
        let score = final_score(self.progress.urexp, gain, how_god, deepest);
        self.progress.urexp = score;
        self.ending.game = Some(GameEnd {
            how,
            killer,
            turn: self.scheduler.turn,
            depth: self.cur_depth(),
            deepest,
            maxlvl: self.dungeon.deepest_lev_reached(true),
            score,
            done_money: umoney,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::{final_score, EndHow};

    // C: end.c really_done: `(u.ualignbase[A_CURRENT] == u.ualignbase[A_ORIGINAL])`
    #[test]
    fn a_convert_ascends_with_half_the_bonus() {
        let score = |own, convert| final_score(1000, 0, (EndHow::Ascended, own, convert), 1);
        assert_eq!(score(true, false), 2000);
        assert_eq!(score(true, true), 1500);
        assert_eq!(score(false, true), 1000);
    }
}
