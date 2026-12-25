//! Interactive agent session managing game state, stepping, and inspections.

use nethacked_data::roles::CharacterConfig;
use nethacked_i18n::Messages;
use nethacked_sim::{ActionAst, Coord, GameEvent, SimulationWorld};

use crate::ending::{game_over, EndContext};
use crate::messages::{step_messages, MessageRing};
use crate::observation::{ActorObservation, GameObservation, TileInspection};
use crate::save::Greeting;
use crate::screen::{screen_of, screen_with, Screen};
use std::sync::atomic::{AtomicBool, Ordering};

/// High-level session managing an interactive agent interaction.
///
/// Gameplay runs on the one core: every action reaches
/// [`SimulationWorld::step_player_action`].
pub struct AgentSession {
    world: SimulationWorld,
    pub last_events: Vec<GameEvent>,
    /// The `^P` ring: every step's lines.
    pub(crate) ring: MessageRing,
    /// Year, date and record for the end of the game ([`Self::set_end_context`]).
    pub(crate) end_context: EndContext,
    /// C `gc.command_count`: the digits typed before the next command.
    pub(crate) count: u32,
    /// The count of the command being planned (C `gc.command_count` as
    /// `ok_to_throw` reads it): `t`'s and `f`'s `shotlimit`.
    pub(crate) prefix: u32,
    /// Dev mode: the `stage` action is allowed. Off unless a frontend turns it on.
    dev: bool,
    /// The last step's effects were drawn (C `tmp_at(DISP_END, 0)` lets
    /// them go): [`Self::effects`] gives them once.
    effects_drawn: AtomicBool,
    /// How many steps set [`Self::last_events`]: the scene tracker gives each step's effects once.
    steps: u64,
}

impl AgentSession {
    pub fn new(seed: u64) -> Result<Self, String> {
        Self::from_world(SimulationWorld::new_with_seed(seed))
    }

    pub fn new_with_character(seed: u64, config: CharacterConfig) -> Result<Self, String> {
        Self::from_world(SimulationWorld::new_with_character(seed, config))
    }

    pub fn new_with_ruleset(
        seed: u64,
        config: CharacterConfig,
        rs: std::sync::Arc<nethacked_data::ruleset::Ruleset>,
        rref: nethacked_data::ruleset::RulesetRef,
    ) -> Result<Self, String> {
        Self::from_world(SimulationWorld::new_with_character_and_ruleset(
            seed, config, rs, rref,
        ))
    }

    /// The game of a chosen character on the stream the choice has left, on `rs`.
    pub fn new_with_choice(
        choice: nethacked_sim::CharacterChoice,
        rs: std::sync::Arc<nethacked_data::ruleset::Ruleset>,
        rref: nethacked_data::ruleset::RulesetRef,
    ) -> Result<Self, String> {
        let world = choice.newgame_with_ruleset(rs, rref);
        Self::new_with_world(world.ok_or("the character could not be chosen")?)
    }

    /// Wrap an existing world (e.g. a fixture mutated before construction).
    pub fn new_with_world(world: SimulationWorld) -> Result<Self, String> {
        Self::from_world(world)
    }

    pub(crate) fn from_world(mut world: SimulationWorld) -> Result<Self, String> {
        world.update_memory();
        Ok(Self {
            world,
            last_events: Vec::new(),
            ring: MessageRing::default(),
            end_context: EndContext::default(),
            count: 0,
            prefix: 0,
            dev: false,
            effects_drawn: AtomicBool::new(false),
            steps: 0,
        })
    }

    /// Dev mode lets the `stage` text action set up a game state; it is off
    /// by default and normal play cannot reach it.
    pub fn set_dev(&mut self, dev: bool) {
        self.dev = dev;
    }

    /// Whether dev mode is on.
    pub fn dev(&self) -> bool {
        self.dev
    }

    /// The world as of the last step.
    pub fn world(&self) -> &SimulationWorld {
        &self.world
    }

    /// Mutable world; the next observation sees the change.
    pub fn world_mut(&mut self) -> &mut SimulationWorld {
        &mut self.world
    }

    /// Current player coordinate, if the player actor exists.
    pub fn player_coord(&self) -> Option<Coord> {
        self.world
            .arena
            .actors
            .get(self.world.player_id)
            .map(|p| p.coord)
    }

    /// The map as the hero sees and remembers it.
    pub fn screen(&self) -> Screen {
        screen_of(&self.world)
    }

    /// What the last step drew over the map for a moment: the path of each
    /// ray and each blast, in order (`effects.rs`). They are given once: a
    /// redraw without a step draws none (C display.c `tmp_at`, `DISP_END`).
    pub fn effects(&self) -> Vec<crate::effects::ScreenEffect> {
        if self.effects_drawn.swap(true, Ordering::Relaxed) {
            return Vec::new();
        }
        let mut effects = crate::effects::effects_of(&self.last_events);
        if crate::screen::on_rogue_level(&self.world) {
            effects.iter_mut().for_each(|e| e.uncolour());
        }
        effects
    }

    /// The events of the step just taken, whose effects are not drawn yet.
    pub(crate) fn set_last_events(&mut self, events: Vec<GameEvent>) {
        self.last_events = events;
        self.effects_drawn.store(false, Ordering::Relaxed);
        self.steps += 1;
    }

    /// The number of the last step.
    pub(crate) fn steps(&self) -> u64 {
        self.steps
    }

    pub fn get_observation(&self) -> GameObservation {
        observe_world(&self.world, &self.last_events)
    }

    pub fn step(&mut self, action: ActionAst) -> Result<GameObservation, String> {
        self.advance(action);
        Ok(self.get_observation())
    }

    /// [`Self::step`] after C's `m` prefix: a search or a rest next to a
    /// monster is forced (do.c `cmd_safety_prevention`).
    pub fn step_menu_requested(&mut self, action: ActionAst) -> Result<GameObservation, String> {
        let events = self.world.step_menu_requested(action);
        self.set_last_events(events);
        let lines = step_messages(&self.last_events, self.world.player_id, self.world.locale);
        self.remember_lines(&lines);
        Ok(self.get_observation())
    }

    /// Step the world once; return the step's lines, also kept in the ring.
    pub(crate) fn advance(&mut self, action: ActionAst) -> Vec<String> {
        let lines = self.step_lines(action);
        self.remember_lines(&lines);
        lines
    }

    /// Step the world once; return the step's lines.
    pub(crate) fn step_lines(&mut self, action: ActionAst) -> Vec<String> {
        let events = self.world.step_player_action(action);
        self.set_last_events(events);
        step_messages(&self.last_events, self.world.player_id, self.world.locale)
    }

    /// Keep one command's lines in the ring as C's top lines.
    pub(crate) fn remember_lines(&mut self, lines: &[String]) {
        self.ring.push_step(lines, self.world.locale);
    }

    /// C `allmain.c welcome(TRUE)`: the new game's greeting. C's line for a
    /// hallucinating hero is left out: a new hero never is.
    pub fn welcome(&self) -> Vec<String> {
        let w = &self.world;
        let g = Greeting::of(w);
        let player = w.arena.actors.get(w.player_id);
        let align = player.map_or(nethacked_types::Alignment::Neutral, |p| p.alignment);
        let (race, role) = (&g.race, &g.role);
        let line =
            Messages::welcome_new_game(g.hello, g.name, align, g.female, race, role, w.locale);
        vec![line]
    }

    /// The session starts at the host's time `now`, local seconds since
    /// 1970-01-01 00:00 of its zone, in a new game or a restored one: C's
    /// lines of the moon and of Friday the 13th. A session without it is at
    /// noon; [`SimulationWorld::set_time`] moves the clock after it.
    // C: allmain.c moveloop_preamble
    pub fn start_clock(&mut self, now: i64) -> Vec<String> {
        let events = self.world.start_session(now);
        step_messages(&events, self.world.player_id, self.world.locale)
    }

    /// tty `defmorestr`, localized.
    pub fn more_label(&self) -> String {
        Messages::more_label(self.world.locale).into()
    }

    /// C `invent.c display_pickinv` with nothing carried.
    pub fn empty_inventory_text(&self) -> String {
        Messages::not_carrying_anything(self.world.locale).into()
    }

    /// Reset to a fresh world (new game).
    pub fn reset(&mut self, world: SimulationWorld) -> Result<(), String> {
        self.world = world;
        self.world.update_memory();
        self.last_events.clear();
        self.ring.clear();
        self.count = 0;
        Ok(())
    }

    /// Change the active locale for game event text and logging.
    pub fn set_locale(&mut self, locale: nethacked_types::Locale) -> Result<(), String> {
        self.world.set_locale(locale);
        Ok(())
    }

    pub fn inspect_tile(&self, x: usize, y: usize) -> Result<TileInspection, String> {
        let world = &self.world;
        let coord = Coord::new(x, y)
            .ok_or_else(|| format!("Coordinate ({x}, {y}) is outside the dungeon map"))?;
        let tile = world.level.get_tile(coord).clone();
        let occupant = world.actor_at(coord).and_then(|id| {
            world.arena.actors.get(id).map(|a| ActorObservation {
                name: a.name.clone(),
                coord: a.coord,
                hp: a.hp,
                max_hp: a.max_hp,
                is_player: id == world.player_id,
            })
        });

        Ok(TileInspection {
            coord,
            is_passable: tile.is_passable(),
            is_transparent: tile.is_transparent(),
            tile,
            occupant,
        })
    }
}

/// Build a [`GameObservation`] directly from a native world and event slice.
///
/// Oracle harnesses (arena benchmarks, golden tests) step `SimulationWorld`
/// themselves and observe through this.
pub(crate) fn observe_world(world: &SimulationWorld, last_events: &[GameEvent]) -> GameObservation {
    let player = world.arena.actors.get(world.player_id);
    let player_coord = player
        .map(|p| p.coord)
        .unwrap_or(Coord::new_unchecked(0, 0));
    let player_hp = player.map(|p| p.hp).unwrap_or(0);
    let player_max_hp = player.map(|p| p.max_hp).unwrap_or(0);
    let player_ac = player.map(|p| p.ac).unwrap_or(10);
    let is_game_over = game_over(world);

    let perception = world.compute_perception();
    let detected_monsters = &perception.1;

    let mut visible_actors = Vec::new();
    // the hero first, then the level's monsters as C's `fmon` has them
    let order = std::iter::once(world.player_id).chain(world.fmon());
    for (id, actor) in order.filter_map(|id| Some((id, world.arena.actors.get(id)?))) {
        // C: display.c display_monster (a disguised mimic is told by its disguise only)
        let known = id == world.player_id
            || (detected_monsters.contains(&id) && world.disguise_shown(id).is_none());
        if !actor.is_dead && known {
            visible_actors.push(ActorObservation {
                name: actor.name.clone(),
                coord: actor.coord,
                hp: actor.hp,
                max_hp: actor.max_hp,
                is_player: id == world.player_id,
            });
        }
    }

    GameObservation {
        turn: world.scheduler.turn,
        depth: world.shown_level(),
        player_coord,
        player_hp,
        player_max_hp,
        player_ac,
        player_nutrition: world.player_nutrition,
        player_pw: world.player_pw,
        player_max_pw: world.player_max_pw,
        player_gold: world.player_gold,
        visible_actors,
        ascii_map: screen_with(world, perception).to_text(),
        last_events: last_events.to_vec(),
        is_game_over,
        question: world.pending_question().map(Box::new),
    }
}
