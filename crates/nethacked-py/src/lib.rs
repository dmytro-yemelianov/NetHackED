//! PyO3 Python bindings exposing NetHackED as an RL Gymnasium environment.

use nethacked_agent::{render_ascii_map, AgentSession, GameObservation};
use nethacked_sim::GameEvent;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};

mod actions;
mod inventory;
mod levels;
mod named;
mod progress;
mod settle;
mod underfoot;
mod untrap;
use progress::ExplorationTracker;
pub use underfoot::ACTION_NAMES;

/// (observation, reward, terminated, truncated, info) as returned by `step`.
type StepOutput<'py> = (Bound<'py, PyDict>, f64, bool, bool, Bound<'py, PyDict>);

/// `unsendable`: the owner runtime is single-threaded (`!Send`), so the env
/// is pinned to the Python thread that created it.
#[pyclass(unsendable)]
pub struct NetHackEDEnv {
    session: AgentSession,
    seed: u64,
    step_count: usize,
    max_steps: usize,
    conduct_masking: bool,
    /// The time every episode starts at; `None`: the host's time of then.
    host_time: Option<i64>,
    explored: ExplorationTracker,
}

/// A new game that starts at `host_time`, local seconds since 1970-01-01
/// 00:00 (C `getlt`), or at the host's time: night and moon are C's. A given
/// time reproduces an episode.
fn new_session(seed: u64, host_time: Option<i64>) -> PyResult<AgentSession> {
    let mut session = AgentSession::new(seed).map_err(pyo3::exceptions::PyRuntimeError::new_err)?;
    session.start_clock(host_time.unwrap_or_else(nethacked_agent::host_time::local_now));
    Ok(session)
}

#[pymethods]
impl NetHackEDEnv {
    #[new]
    #[pyo3(signature = (seed=None, max_steps=1000, conduct_masking=true, host_time=None))]
    pub fn new(
        seed: Option<u64>,
        max_steps: Option<usize>,
        conduct_masking: Option<bool>,
        host_time: Option<i64>,
    ) -> PyResult<Self> {
        let actual_seed = seed.unwrap_or(42);
        let max_s = max_steps.unwrap_or(1000);
        let mask = conduct_masking.unwrap_or(true);
        let session = new_session(actual_seed, host_time)?;
        let mut env = Self {
            session,
            seed: actual_seed,
            step_count: 0,
            max_steps: max_s,
            conduct_masking: mask,
            host_time,
            explored: ExplorationTracker::default(),
        };
        env.record_exploration();
        Ok(env)
    }

    /// Reset environment to initial or given seed.
    /// Returns (observation, info)
    #[pyo3(signature = (seed=None))]
    pub fn reset<'py>(
        &mut self,
        py: Python<'py>,
        seed: Option<u64>,
    ) -> PyResult<(Bound<'py, PyDict>, Bound<'py, PyDict>)> {
        if let Some(s) = seed {
            self.seed = s;
        }
        self.session = new_session(self.seed, self.host_time)?;
        self.step_count = 0;
        self.explored.clear();
        self.record_exploration();

        let obs = self.build_observation(py)?;
        let info = PyDict::new(py);
        info.set_item("seed", self.seed)?;
        info.set_item("turn", self.session.world().scheduler.turn)?;
        info.set_item("depth", self.session.world().shown_level())?;

        Ok((obs, info))
    }

    /// Number of tiles explored on the current dungeon level.
    #[getter]
    pub fn explored_count(&self) -> usize {
        self.explored.len()
    }

    /// Number of discrete actions.
    pub fn action_space_size(&self) -> usize {
        ACTION_NAMES.len()
    }

    /// Meaning / name of each discrete action index.
    pub fn get_action_meanings(&self) -> Vec<String> {
        ACTION_NAMES.iter().map(|s| s.to_string()).collect()
    }

    /// Enable or disable strict voluntary conduct filtering in action masks.
    pub fn set_conduct_masking(&mut self, enabled: bool) {
        self.conduct_masking = enabled;
    }

    /// Get current action mask as a list of booleans (size 31).
    pub fn get_action_mask(&self) -> Vec<bool> {
        self.compute_action_mask()
    }

    /// Step the environment with a discrete action index (0..30).
    /// Returns: (observation, reward, terminated, truncated, info)
    pub fn step<'py>(&mut self, py: Python<'py>, action: usize) -> PyResult<StepOutput<'py>> {
        self.step_count += 1;
        let prev_deepest = self.session.world().deepest_level();
        let prev_gold = self.session.world().player_gold;
        let prev_pacifist = self.session.world().conducts.pacifist();
        let prev_vegan = self.session.world().conducts.vegan();
        let prev_illiterate = self.session.world().conducts.illiterate();
        let prev_atheist = self.session.world().conducts.atheist();

        let action_ast = self.resolve_action(action);
        let (obs_state, events) = self
            .step_and_settle(action_ast)
            .map_err(pyo3::exceptions::PyRuntimeError::new_err)?;

        let new_explored = self.record_exploration();

        // Compute reward
        let mut reward = -0.01; // Step penalty to encourage efficiency
        let player = self
            .session
            .world()
            .arena
            .actors
            .get(self.session.world().player_id)
            .cloned();
        let is_dead = player
            .as_ref()
            .map(|p| p.is_dead || p.hp == 0)
            .unwrap_or(true);
        let won = events.iter().any(|e| matches!(e, GameEvent::Victory));

        if won {
            reward += 1000.0;
        }
        if is_dead {
            reward -= 100.0;
        }
        reward += progress::descent_reward(prev_deepest, self.session.world());
        if self.session.world().player_gold > prev_gold {
            reward += (self.session.world().player_gold - prev_gold) as f64 * 0.1;
        }
        if new_explored > 0 {
            reward += new_explored as f64 * 0.5;
        }

        // Conduct preservation bonus or violation penalty
        if prev_pacifist && !self.session.world().conducts.pacifist() {
            reward -= 50.0;
        }
        if prev_vegan && !self.session.world().conducts.vegan() {
            reward -= 20.0;
        }
        if prev_illiterate && !self.session.world().conducts.illiterate() {
            reward -= 20.0;
        }
        if prev_atheist && !self.session.world().conducts.atheist() {
            reward -= 20.0;
        }

        for e in events {
            if let GameEvent::AttackLanded { damage, lethal, .. } = e {
                reward += damage as f64 * 0.5;
                if lethal {
                    reward += 10.0;
                }
            }
        }

        let terminated = is_dead || won;
        let truncated = self.step_count >= self.max_steps;

        let obs = self.obs_to_dict(py, &obs_state)?;
        let info = PyDict::new(py);
        info.set_item("step", self.step_count)?;
        info.set_item("turn", self.session.world().scheduler.turn)?;
        info.set_item("depth", self.session.world().shown_level())?;
        info.set_item("won", won)?;
        info.set_item("is_dead", is_dead)?;
        info.set_item("gold", self.session.world().player_gold)?;

        Ok((obs, reward, terminated, truncated, info))
    }

    /// `^O`: the levels the hero remembers, one line each. Takes no time.
    pub fn overview(&mut self) -> PyResult<Vec<String>> {
        levels::overview(&mut self.session).map_err(pyo3::exceptions::PyRuntimeError::new_err)
    }

    /// `#annotate`: calls this level `name`; returns the question the engine
    /// asked. Takes no time.
    pub fn annotate(&mut self, name: &str) -> PyResult<String> {
        levels::annotate(&mut self.session, name).map_err(pyo3::exceptions::PyRuntimeError::new_err)
    }

    /// A text action (`cast_ask`, `pray`, `turn`, `jump`, `spells`,
    /// `engrave_with`, `break_wand`, `apply`, `answer`, ...). Returns the
    /// lines said and the question now asked, as JSON, or `None`.
    #[pyo3(signature = (name, index=None, direction=None, text=None, target=None))]
    pub fn act(
        &mut self,
        name: &str,
        index: Option<usize>,
        direction: Option<String>,
        text: Option<String>,
        target: Option<(usize, usize)>,
    ) -> PyResult<(Vec<String>, Option<String>)> {
        let args = nethacked_agent::commands::ActionArgs {
            index,
            direction,
            text,
            target,
            ..Default::default()
        };
        named::act(&mut self.session, name, &args)
            .map_err(pyo3::exceptions::PyRuntimeError::new_err)
    }

    /// Render current dungeon floor as ASCII string.
    pub fn render(&self) -> String {
        render_ascii_map(self.session.world())
    }

    /// Return active voluntary conducts as a Python dict.
    pub fn get_active_conducts<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let conducts = PyDict::new(py);
        let c = &self.session.world().conducts;
        conducts.set_item("pacifist", c.pacifist())?;
        conducts.set_item("vegan", c.vegan())?;
        conducts.set_item("vegetarian", c.vegetarian())?;
        conducts.set_item("atheist", c.atheist())?;
        conducts.set_item("illiterate", c.illiterate())?;
        conducts.set_item("genocideless", self.session.world().genocideless())?;
        conducts.set_item("polypileless", c.polypileless())?;
        conducts.set_item("wishless", c.wishless())?;
        Ok(conducts)
    }

    /// Inspect observation telemetry as JSON string.
    pub fn get_observation_json(&self) -> String {
        let obs = self.session.get_observation();
        serde_json::to_string_pretty(&obs).unwrap_or_else(|_| "{}".into())
    }
}

impl NetHackEDEnv {
    fn record_exploration(&mut self) -> usize {
        self.explored.record(self.session.world())
    }

    fn build_observation<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let obs = self.session.get_observation();
        self.obs_to_dict(py, &obs)
    }

    fn obs_to_dict<'py>(
        &self,
        py: Python<'py>,
        obs: &GameObservation,
    ) -> PyResult<Bound<'py, PyDict>> {
        let obs_dict = PyDict::new(py);
        let world = self.session.world();

        obs_dict.set_item("ascii_map", &obs.ascii_map)?;

        // Map glyphs as flat list of ASCII integer codes (80x21 = 1680 numbers)
        let glyphs_list = PyList::empty(py);
        for b in obs.ascii_map.bytes() {
            if b != b'\n' && b != b'\r' {
                glyphs_list.append(b as usize)?;
            }
        }
        obs_dict.set_item("map_glyphs", glyphs_list)?;

        obs_dict.set_item("player_x", obs.player_coord.x)?;
        obs_dict.set_item("player_y", obs.player_coord.y)?;
        obs_dict.set_item("player_hp", obs.player_hp)?;
        obs_dict.set_item("player_max_hp", obs.player_max_hp)?;
        obs_dict.set_item("player_ac", obs.player_ac)?;
        obs_dict.set_item("depth", obs.depth)?;
        obs_dict.set_item("gold", obs.player_gold)?;
        obs_dict.set_item("turn", obs.turn)?;
        obs_dict.set_item("nutrition", obs.player_nutrition)?;
        obs_dict.set_item("pw", obs.player_pw)?;
        obs_dict.set_item("max_pw", obs.player_max_pw)?;
        obs_dict.set_item("is_dead", obs.is_game_over)?;

        // Afflictions
        let aff_dict = PyDict::new(py);
        aff_dict.set_item(
            "petrification",
            world
                .hero
                .afflictions
                .petrification
                .as_ref()
                .map(|p| p.turns_remaining)
                .unwrap_or(0),
        )?;
        aff_dict.set_item(
            "sliming",
            world
                .hero
                .afflictions
                .sliming
                .as_ref()
                .map(|s| s.turns_remaining)
                .unwrap_or(0),
        )?;
        aff_dict.set_item("confused", world.hero.afflictions.transient.confused)?;
        aff_dict.set_item("stunned", world.hero.afflictions.transient.stunned)?;
        aff_dict.set_item(
            "hallucinating",
            world.hero.afflictions.transient.hallucinating,
        )?;
        aff_dict.set_item("polymorphed", world.hero.upolyd())?;
        aff_dict.set_item("mounted", world.hero.mount.is_some())?;
        obs_dict.set_item("afflictions", aff_dict)?;

        // Conducts
        let conducts_dict = PyDict::new(py);
        conducts_dict.set_item("pacifist", world.conducts.pacifist())?;
        conducts_dict.set_item("vegan", world.conducts.vegan())?;
        conducts_dict.set_item("vegetarian", world.conducts.vegetarian())?;
        conducts_dict.set_item("atheist", world.conducts.atheist())?;
        conducts_dict.set_item("illiterate", world.conducts.illiterate())?;
        conducts_dict.set_item("genocideless", world.genocideless())?;
        conducts_dict.set_item("polypileless", world.conducts.polypileless())?;
        conducts_dict.set_item("wishless", world.conducts.wishless())?;
        obs_dict.set_item("conducts", conducts_dict)?;

        // Action mask
        let mask = self.compute_action_mask();
        let mask_list = PyList::new(py, mask)?;
        obs_dict.set_item("action_mask", mask_list)?;

        // Visible actors
        let actors_list = PyList::empty(py);
        for actor in &obs.visible_actors {
            let act_dict = PyDict::new(py);
            act_dict.set_item("name", &actor.name)?;
            act_dict.set_item("x", actor.coord.x)?;
            act_dict.set_item("y", actor.coord.y)?;
            act_dict.set_item("hp", actor.hp)?;
            act_dict.set_item("max_hp", actor.max_hp)?;
            act_dict.set_item("is_player", actor.is_player)?;
            actors_list.append(act_dict)?;
        }
        obs_dict.set_item("visible_actors", actors_list)?;
        obs_dict.set_item("num_visible_actors", obs.visible_actors.len())?;

        // Carried items, as the hero knows them
        let items_list = inventory::inventory_list(py, &self.session)?;
        obs_dict.set_item("inventory_count", items_list.len())?;
        obs_dict.set_item("inventory", items_list)?;

        Ok(obs_dict)
    }
}

#[pymodule]
fn nethacked_py(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<NetHackEDEnv>()?;
    Ok(())
}
