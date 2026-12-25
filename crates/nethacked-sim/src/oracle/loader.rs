//! The loader of the state lines: [`Loader`] holds a world and applies each
//! line to it in order, partial lines merged (README, *Partial lines*).
//! Every field of a line is applied, compared (see the writers) or named in
//! [`Loader::skipped`]; a field the loader does not know stops it.

use std::collections::{BTreeSet, HashMap};

use nethacked_arena::ActorId;
use nethacked_data::{CharacterConfig, Gender, RaceId, RoleId};
use nethacked_dungeon::region::NhRegion;
use nethacked_types::{Alignment, Handedness, Locale};
use serde_json::Value;

use super::hero_state::{apply_steed, bind_ball};
use super::isaac64::{splitmix, Isaac64};
use super::risings::{risings, start_revive_timers, Rising};
use super::state::{Fields, StateLine};
use super::{Trace, TraceEvent};
use crate::dungeon::Dungeon;
use crate::world::SimulationWorld;

/// A world that follows the state lines of a trace.
#[derive(Clone)]
pub struct Loader {
    pub world: SimulationWorld,
    /// The fields the engine cannot hold, `tag.field`, seen so far.
    pub skipped: BTreeSet<String>,
    /// The merged fields of each square, monster and the hero.
    pub(super) sq: HashMap<(usize, usize), Fields>,
    pub(super) mons: HashMap<u32, Fields>,
    pub(super) hero: Fields,
    /// `u.ualignbase` of the `level endgame` line, which `align` must not undo.
    pub(super) alignbase: Option<[nethacked_types::Alignment; 2]>,
    /// A level block is being read: its new monsters are spawned in the end,
    /// last line first, because the block lists `fmon` head first.
    pub(super) block: bool,
    pub(super) fresh: Vec<(u32, Fields)>,
    /// The monsters on no level (`offlevel=1`), by `m_id`.
    pub(super) off: HashMap<u32, Fields>,
    /// The planes of each `level row`, by y.
    pub(super) rows: HashMap<usize, HashMap<String, Vec<u32>>>,
    /// The creatures that rise from their corpses during the trace.
    risings: Vec<Rising>,
    /// `level floor`: the `o_id` of the floor's objects in `fobj`'s order.
    pub(super) floor: Vec<i64>,
    /// The trace is of O7's kind: a missing `timers` means C has none.
    pub(super) timers: bool,
    /// `level room`: the `m_id` of each room's resident, 0 for none.
    pub(super) residents: Vec<u32>,
    /// A `level begin` has come: the next one at another depth leaves it.
    pub(super) level_loaded: bool,
    /// The level is a new one of a trace older than the `level doors` lines: its lines leave
    /// out part of what the engine makes.
    pub(super) half_told: bool,
    /// The `list` of the last `level timers` line.
    pub(super) level_timers: Option<Value>,
    /// The clouds of `sq` lines that no call has run since (see `sq_region`).
    pub(super) new_clouds: Vec<NhRegion>,
}

/// The role of the header's word, `None` if it is not one of C's.
fn role(word: &str) -> Option<RoleId> {
    Some(match word {
        "Valkyrie" => RoleId::Valkyrie,
        "Caveman" => RoleId::Caveman,
        "Priest" => RoleId::Priest,
        "Ranger" => RoleId::Ranger,
        "Samurai" => RoleId::Samurai,
        "Wizard" => RoleId::Wizard,
        "Knight" => RoleId::Knight,
        "Rogue" => RoleId::Rogue,
        "Barbarian" => RoleId::Barbarian,
        "Monk" => RoleId::Monk,
        "Healer" => RoleId::Healer,
        "Tourist" => RoleId::Tourist,
        "Archeologist" => RoleId::Archaeologist,
        _ => return None,
    })
}

fn race(word: &str) -> RaceId {
    match word {
        "elf" => RaceId::Elf,
        "dwarf" => RaceId::Dwarf,
        "gnome" => RaceId::Gnome,
        "orc" => RaceId::Orc,
        _ => RaceId::Human,
    }
}

/// The hand that the hero of the trace uses: no line of state has `u.uhandedness`, so it is the
/// one that C's own words about her name; right, as most heroes', if none does.
// C: u_init.c u_init_misc
fn hand_of(t: &Trace) -> Handedness {
    let left = |text: &String| {
        let words = [
            "(weapon in left hand",
            "dominant left hand",
            "are left-handed",
            "were left-handed",
        ];
        words.iter().any(|w| text.contains(w))
    };
    let lefty = t.events.iter().any(|e| match e {
        TraceEvent::Msg(s) | TraceEvent::Ask(s) | TraceEvent::Menu(s) | TraceEvent::Win(s) => {
            left(s)
        }
        _ => false,
    });
    if lefty {
        Handedness::Left
    } else {
        Handedness::Right
    }
}

fn alignment(word: &str) -> Alignment {
    match word {
        "lawful" => Alignment::Lawful,
        "chaotic" => Alignment::Chaotic,
        _ => Alignment::Neutral,
    }
}

/// The dungeon of the game the kit starts with `seed`: `init_dungeons` after the draws of
/// `init_objects` and `role_init`, in the debug mode, on the generator that C seeds first.
// C: allmain.c newgame
fn dungeon_of(seed: u64, mut game: SimulationWorld) -> Dungeon {
    let core = splitmix(seed).next().unwrap_or(0);
    let mut g = Isaac64::new(core);
    game.attach_raw((0..2_000).map(|_| g.next_u64()).collect());
    game.replay.wizard = true;
    game.init_objects();
    game.role_init_draws();
    game.init_dungeons();
    let mut dungeon = game.dungeon;
    // the first level of these games is made: its themes' file is run, and not read again
    // (the order in which it left `align` is not in the trace)
    dungeon.dungeons[0].themes_align = Some(["law", "neutral", "chaos"].map(String::from));
    dungeon
}

/// The kit plays in the debug mode, except where the scenario says `@nowizard`. No line of a
/// trace tells that, so it is read from the scenario itself.
fn plays_without_debug_mode(scenario: &str) -> bool {
    let dir = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../scripts/oracle/scenarios"
    );
    std::fs::read_to_string(format!("{dir}/{scenario}.script"))
        .is_ok_and(|script| script.lines().any(|line| line.trim() == "@nowizard"))
}

/// The hero of the trace's header on an empty level: no pet, no pack, no
/// monsters, stone everywhere.
pub(super) fn bare_world(t: &Trace) -> SimulationWorld {
    let h = |k: &str| t.header.get(k).map_or("", String::as_str);
    let config = CharacterConfig {
        name: "wizard".into(),
        role: role(h("role")).unwrap_or(RoleId::Valkyrie),
        race: race(h("race")),
        gender: if h("gender") == "male" {
            Gender::Male
        } else {
            Gender::Female
        },
        alignment: alignment(h("align")),
        pettype: nethacked_data::PetType::None, // the trace's monsters only
    };
    let mut w = SimulationWorld::new_with_character(1, config);
    if let Some(seed) = t.header.get("seed").and_then(|s| s.parse().ok()) {
        w.dungeon = dungeon_of(seed, w.clone());
    }
    w.replay.wizard = !plays_without_debug_mode(h("scenario"));
    w.set_locale(Locale::En);
    w.hero.uhandedness = hand_of(t);
    let pid = w.player_id;
    w.arena.actors.retain(|id, _| id == pid);
    w.arena.items.retain(|_, _| false);
    w.worn = Default::default();
    // what the new game's first level was made with
    (w.births, w.ending.died) = Default::default();
    (w.mvflags, w.pack_mvflags) = Default::default();
    w.arena.artiexist.clear();
    w.level = nethacked_dungeon::level::DungeonLevel::new_solid(nethacked_types::Tile::Stone);
    w.lastinvnr = 51; // u_init.c:1375; the new game's pack took letters
    if let Some(now) = t.header.get("now").and_then(|n| n.parse().ok()) {
        // the kit's clock: C's ubirthday, which the engine takes from its seed
        w.seed = now;
        w.clock = crate::calendar::Clock::starting(now as i64); // the kit's zone is UTC
    }
    if t.header.contains_key("hp") {
        super::hero_from_header(&mut w, t);
    }
    w
}

impl Loader {
    /// A loader over the bare world of the trace's header.
    pub fn new(t: &Trace) -> Self {
        let risings = risings(t);
        let mut loader = Self {
            risings,
            timers: super::objects::timers_recorded(t),
            ..Self::over(bare_world(t))
        };
        if let Some(word) = t.header.get("role").filter(|w| role(w).is_none()) {
            loader
                .skipped
                .insert(format!("header.role {word}: a Valkyrie stands in"));
        }
        loader
    }

    pub(super) fn over(world: SimulationWorld) -> Self {
        Self {
            world,
            skipped: BTreeSet::new(),
            sq: HashMap::new(),
            mons: HashMap::new(),
            hero: Fields::new(),
            alignbase: None,
            block: false,
            fresh: Vec::new(),
            off: HashMap::new(),
            rows: HashMap::new(),
            risings: Vec::new(),
            floor: Vec::new(),
            timers: false,
            residents: Vec::new(),
            level_loaded: false,
            half_told: false,
            level_timers: None,
            new_clouds: Vec::new(),
        }
    }

    /// The actor with C's `m_id`, if it is in the world.
    pub fn actor(&self, m_id: u32) -> Option<ActorId> {
        mon_by_id(&self.world, m_id)
    }

    /// Applies one state line. `level` `sq` `mon` `mongone` `hero` `vitals`
    /// change the world; `call`, `poss` and `ret` are the caller's but for the clouds
    /// that a `ret` brings in.
    ///
    /// # Panics
    ///
    /// Panics on a field it does not know, so that nothing is dropped silently.
    pub fn apply(&mut self, line: &StateLine) {
        let marked = self.marked(line);
        let line = &marked;
        match line.tag.as_str() {
            "level" => self.level_line(line),
            "sq" => self.sq_line(line),
            "mon" => self.mon_line(line),
            "mongone" => self.mongone(line),
            "hero" => self.hero_line(line),
            "vitals" => self.vitals_line(line),
            "call" | "poss" => {}
            "ret" => self.world.level.regions.append(&mut self.new_clouds),
            other => panic!("not a state tag: {other}"),
        }
    }

    /// `line` as this loader wants it compared: in a trace of O7's kind each
    /// object has its `timers` (F151); the rule is the loaded trace's.
    pub fn marked(&self, line: &StateLine) -> StateLine {
        let mut marked = line.clone();
        if self.timers {
            super::objects::mark_timers(&mut marked.fields);
        }
        marked
    }

    /// Applies a `State` event of a trace.
    pub fn apply_event(&mut self, e: &TraceEvent) -> Option<StateLine> {
        let TraceEvent::State { tag, text } = e else {
            self.end_group();
            return None;
        };
        let line = StateLine::parse(tag, text).unwrap_or_else(|m| panic!("{tag} {text}: {m}"));
        self.apply(&line);
        Some(line)
    }

    /// The lines of one group have all come: the monsters of a block are made
    /// now, the last line first, so that the first line is the newest; its
    /// floor gets C's order of `fobj` and the revive timers of its corpses.
    pub fn end_group(&mut self) {
        if std::mem::take(&mut self.block) {
            super::objects::floor_in_age_order(&mut self.world);
            let floor = std::mem::take(&mut self.floor);
            super::attack_fields::floor_in_fobj_order(&mut self.world, &floor);
            start_revive_timers(&mut self.world, &self.risings);
        }
        let fresh = std::mem::take(&mut self.fresh);
        for (id, fields) in fresh.into_iter().rev() {
            self.spawn_mon(id, &fields);
        }
        bind_ball(&mut self.world);
        // the hero's line names her steed, which only now is in the world
        if let Some(steed) = self.hero.get("usteed").and_then(Value::as_i64) {
            if self.world.hero.mount.is_none() && !apply_steed(&mut self.world, steed) {
                self.skip("hero", "usteed (no such monster)");
            }
        }
        super::hero_forms::bind(&mut self.world, &self.hero);
        self.set_residents();
    }

    /// Notes a field this loader leaves out.
    pub(super) fn skip(&mut self, tag: &str, field: &str) {
        self.skipped.insert(format!("{tag}.{field}"));
    }
}

/// The actor with C's `m_id`.
pub fn mon_by_id(world: &SimulationWorld, m_id: u32) -> Option<ActorId> {
    let mut actors = world.arena.actors.iter();
    actors.find_map(|(id, a)| (a.mon.m_id == m_id && id != world.player_id).then_some(id))
}

/// Merges the fields of a partial line into the whole.
pub(super) fn merge(whole: &mut Fields, part: &Fields) {
    for (k, v) in part {
        whole.insert(k.clone(), v.clone());
    }
}

/// The integer of a field, or 0.
pub(super) fn int(f: &Fields, key: &str) -> i64 {
    f.get(key).and_then(Value::as_i64).unwrap_or(0)
}

/// `world_from_trace`: the world of the first block of state lines of the
/// trace (its level, floor objects, hero and monsters with their packs and C
/// ids, in C's order), and the fields it had to leave out.
///
/// # Panics
///
/// Panics if the trace has no `level begin` line or a line does not parse.
pub fn world_with_skipped(t: &Trace) -> (SimulationWorld, BTreeSet<String>) {
    let mut l = Loader::new(t);
    let start = t
        .events
        .iter()
        .position(|e| matches!(e, TraceEvent::State { tag, text } if tag == "level" && text.starts_with("begin")))
        .expect("the trace has no level block");
    for e in &t.events[start..] {
        if l.apply_event(e).is_none() {
            break;
        }
    }
    l.end_group();
    (l.world, l.skipped)
}

/// The world the trace starts with: see [`world_with_skipped`].
pub fn world_from_trace(t: &Trace) -> SimulationWorld {
    world_with_skipped(t).0
}
