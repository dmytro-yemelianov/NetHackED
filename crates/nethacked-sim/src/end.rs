//! The end of the game: C end.c `done` (with `savelife`), `done_in_by` and
//! `really_done`'s score, hack.c `losehp`'s death, and mon.c `mondead`'s
//! `mvitals[].died`. The score's running part, C `u.urexp`, is
//! [`HeroProgress::urexp`], kept by [`more_experienced`].

use std::collections::BTreeMap;

use nethacked_arena::ActorRecord;
use nethacked_core::afflictions::AfflictionTickResult;
use nethacked_data::MonsterSpeciesId;
use nethacked_i18n::Messages;
use nethacked_types::Locale;
use serde::{Deserialize, Serialize};

use crate::actions::wand_legacy::BackfireEnd;
use crate::progress::{HeroProgress, A_CON};
use crate::world::{KillerFormat, LoseHpOutcome, SimulationWorld};
use crate::{GameEvent, HungerState};

/// C `pickup.c` killer of a bag of holding's explosion.
pub const MAGICAL_EXPLOSION: &str = "magical explosion";
/// C `timeout.c nh_timeout` killer of stoning without a delayed killer.
const PETRIFICATION: &str = "killed by petrification";
/// C `timeout.c slimed_to_death` killer without a delayed killer.
const GREEN_SLIME: &str = "turned into green slime";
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
    /// The points: C `u.urexp` after `really_done`'s additions.
    pub score: i64,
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
/// 20 (at most 10), doubled for an ascension. The sim has no alignment
/// conversion, so every ascension is to the original god.
fn final_score(urexp: i64, gold_gain: i64, how: EndHow, deepest: i32) -> i64 {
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
    if how == EndHow::Ascended {
        urexp.saturating_add(urexp)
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
        if how <= EndHow::Genocided && self.hero_is_lifesaved() {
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
        self.really_done(how, killer);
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

    /// C `deepest_lev_reached(FALSE)` over the levels the hero has been on
    /// (this one and the cached ones), by the sim's level depth.
    pub fn deepest_level(&self) -> i32 {
        let seen = self.stored_levels.iter().map(|((_, depth), _)| *depth);
        let deepest = seen.chain([self.depth]).max().unwrap_or(1);
        i32::try_from(deepest).unwrap_or(i32::MAX)
    }

    /// C `done_in_by(mtmp, how)` (end.c): "You die..." (or "You turn to
    /// stone...") with the monster as the killer; a unique one is "the X"
    /// unless its name is a proper name. Not modelled: the shopkeeper,
    /// priest, ghost, named, invisible and imitator forms.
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
        let def = self.ruleset.monster_for_actor(mon);
        let name = def.map_or_else(|| mon.name.clone(), |d| d.name.clone());
        let killer = match def {
            Some(d) if d.is_unique && !d.has_flag("pname") => Killer::by(format!("the {name}")),
            Some(d) if d.is_unique => Killer::by(name),
            _ => Killer::an(name),
        };
        events.extend(self.end_game(how, killer));
    }

    /// C `losehp(n, knam, k_format)` (hack.c) through `damage_hero`: at
    /// death "You die..." and `done(DIED)`. Returns whether the game ended.
    pub(crate) fn losehp(&mut self, n: i32, killer: Killer, events: &mut Vec<GameEvent>) -> bool {
        if self.ending.game.is_none() && self.damage_hero(n, events) {
            say(events, Messages::you_die(self.locale));
            events.extend(self.end_game(EndHow::Died, killer));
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
            Some(d) if d.is_unique && !d.has_flag("pname") => Killer::by(format!("the {pkiller}")),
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

    /// C `nh_timeout`'s fatal timers (timeout.c): stoning, "killed by
    /// petrification", and sliming, "turned into green slime" (the sim keeps
    /// no delayed killer). A life-saved hero no longer has the timer, as in
    /// C, where it ran out; a dead one keeps it at 0.
    pub(crate) fn end_by_affliction(&mut self, result: &AfflictionTickResult) -> Vec<GameEvent> {
        let (how, name) = match result {
            AfflictionTickResult::StoneDeath => (EndHow::Stoning, PETRIFICATION),
            AfflictionTickResult::SlimeDeath => (EndHow::TurnedSlime, GREEN_SLIME),
            AfflictionTickResult::Survived => return Vec::new(),
        };
        let events = self.end_game(how, Killer::bare(name));
        if self.ending.game.is_none() {
            let afflictions = &mut self.hero.afflictions;
            match how {
                EndHow::Stoning => afflictions.petrification = None,
                _ => afflictions.sliming = None,
            }
        }
        events
    }

    /// C `newuhs` (eat.c): `done(STARVING)`, "died of starvation", or of
    /// "exhaustion" when fainting took the last hit point.
    pub(crate) fn starved(&mut self) -> Vec<GameEvent> {
        let con = self.acurr(crate::attributes::Attr::Con);
        let state = crate::hunger_of_nutrition(self.player_nutrition, con);
        let name = if state == HungerState::Starved {
            "starvation"
        } else {
            "exhaustion"
        };
        self.end_game(EndHow::Starving, Killer::by(name))
    }

    /// `GameEvent::Victory`, then `done(ASCENDED)`.
    pub(crate) fn ascend(&mut self, events: &mut Vec<GameEvent>) {
        events.push(GameEvent::Victory);
        events.extend(self.end_game(EndHow::Ascended, Killer::default()));
    }

    /// zap.c `backfire`: `losehp` killed the hero ("You die..." was said).
    pub(crate) fn end_after_backfire(&mut self, end: &BackfireEnd, events: &mut Vec<GameEvent>) {
        if let BackfireEnd::Terminal(LoseHpOutcome::Died { killer, format }) = end {
            let killer = Killer {
                format: *format,
                name: killer.clone(),
            };
            events.extend(self.end_game(EndHow::Died, killer));
        }
    }

    /// C `mondead`'s `mvitals[mndx].died` count (mon.c), at most 255.
    pub(crate) fn record_monster_death(&mut self, victim: &ActorRecord) {
        let id = self.ruleset.monster_for_actor(victim).and_then(|d| d.id);
        if let (false, Some(id)) = (victim.is_player, id) {
            let died = self.ending.died.entry(id).or_insert(0);
            *died = died.saturating_add(1);
        }
    }

    /// C `done`: `u.uhp = u.mh = 0` for a death.
    fn zero_hero_hp(&mut self) {
        if let Some(p) = self.arena.actors.get_mut(self.player_id) {
            p.hp = 0;
            p.is_dead = true;
        }
        self.hero.base_hp = 0;
        if let Some(poly) = &mut self.hero.polymorph {
            poly.hp = 0;
        }
    }

    /// C `done`'s life-saving block (end.c): the messages, the amulet used
    /// up, Con down one (`adjattrib(A_CON, -1, TRUE)`), then `savelife`.
    fn use_up_lifesaver(&mut self, how: EndHow, events: &mut Vec<GameEvent>) {
        let blind = self
            .arena
            .actors
            .get(self.player_id)
            .is_some_and(|p| p.intrinsics.blind);
        for line in Messages::lifesaved(blind, how == EndHow::Choking, self.locale) {
            say(events, line);
        }
        if let Some(id) = self.equipment.amulet.take() {
            self.arena.destroy_item(id);
        }
        self.adjattrib_into(crate::attributes::Attr::Con, -1, 1, events);
        self.savelife(how);
    }

    /// C `savelife(how)` (end.c): HP back to `50 + 10 * (Con / 2)` within a
    /// maximum of at least `max(level, 10)`, both forms when polymorphed, and
    /// hunger reset below 500 nutrition or after choking.
    fn savelife(&mut self, how: EndHow) {
        let givehp = 50 + 10 * (self.hero_attr(A_CON) / 2);
        let Some(p) = self.arena.actors.get_mut(self.player_id) else {
            return;
        };
        p.level = p.level.max(1);
        let h = &mut self.hero;
        if h.polymorph.is_none() {
            h.base_max_hp = i32::try_from(p.max_hp).unwrap_or(i32::MAX);
        }
        h.base_max_hp = h
            .base_max_hp
            .max(i32::try_from(p.level).unwrap_or(1).max(10));
        h.base_hp = h.base_max_hp.min(givehp);
        let (hp, max_hp) = match &mut h.polymorph {
            Some(poly) => {
                poly.hp = poly.max_hp.min(givehp);
                (poly.hp, poly.max_hp)
            }
            None => (h.base_hp, h.base_max_hp),
        };
        p.hp = hp.max(0) as u32;
        p.max_hp = max_hp.max(0) as u32;
        p.is_dead = false;
        if self.player_nutrition < 500 || how == EndHow::Choking {
            self.player_nutrition = 900;
        }
    }

    /// C `really_done` (end.c): the quit and escape killer formats, the
    /// score and the end record.
    fn really_done(&mut self, mut how: EndHow, mut killer: Killer) {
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
        let deepest = self.deepest_level();
        let gain = i64::from(self.player_gold) - i64::from(self.ending.umoney0);
        let score = final_score(self.progress.urexp, gain, how, deepest);
        self.progress.urexp = score;
        self.ending.game = Some(GameEnd {
            how,
            killer,
            turn: self.scheduler.turn,
            depth: i32::try_from(self.depth).unwrap_or(i32::MAX),
            deepest,
            score,
        });
    }
}
