//! Save and restore (C `save.c dosave`, `restore.c dorecover`).
//!
//! A save is one JSON envelope: the world as [`SimulationWorld::to_save_json`]
//! writes it, and the session's `^P` ring.

use std::sync::Arc;

use nethacked_data::roles::{race_stats, role_stats};
use nethacked_data::ruleset::{Ruleset, RulesetRef};
use nethacked_i18n::{t, t_monster, Messages, ALL_KEYS};
use nethacked_sim::{GameEvent, LoadError, SimulationWorld};
use nethacked_types::{Locale, Tile, COLNO, ROWNO};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::command::{refuse, Answer, Plan, Prompt, PromptKind, Reply};
use crate::endpages::lines_of_events;
use crate::getobj::Answers;
use crate::session::AgentSession;

/// The envelope format [`AgentSession::save_bytes`] writes and
/// [`AgentSession::restore`] reads.
pub const SAVE_FORMAT_VERSION: u32 = 1;

const MAGIC: &str = "NetHackED-save";

#[derive(Serialize, Deserialize)]
struct Envelope {
    magic: String,
    format: u32,
    /// The crate version that wrote the save; informational.
    #[serde(default)]
    version: String,
    world: Value,
    #[serde(default)]
    session: SessionState,
}

/// What the session keeps beside the world.
#[derive(Default, Serialize, Deserialize)]
struct SessionState {
    #[serde(default)]
    ring: Vec<String>,
}

impl AgentSession {
    /// The save of this session: the world and the `^P` ring (C `dosave0`).
    pub fn save_bytes(&self) -> Vec<u8> {
        let world = self
            .world()
            .to_save_json()
            .and_then(|json| serde_json::from_str(&json))
            .expect("the world serializes");
        let envelope = Envelope {
            magic: MAGIC.into(),
            format: SAVE_FORMAT_VERSION,
            version: env!("CARGO_PKG_VERSION").into(),
            world,
            session: SessionState {
                ring: self.messages(),
            },
        };
        serde_json::to_vec(&envelope).expect("the envelope serializes")
    }

    /// Restore a save made under the vanilla rules; return the session and
    /// C's greeting lines.
    pub fn restore(bytes: &[u8]) -> Result<(AgentSession, Vec<String>), String> {
        Self::restore_with_ruleset(bytes, Ruleset::vanilla(), &RulesetRef::vanilla())
    }

    /// Restore a save made under the rule pack `rref` (C `dorecover`).
    pub fn restore_with_ruleset(
        bytes: &[u8],
        rs: Arc<Ruleset>,
        rref: &RulesetRef,
    ) -> Result<(AgentSession, Vec<String>), String> {
        let unreadable = |locale| Messages::save_unreadable(locale).to_string();
        let value: Value = serde_json::from_slice(bytes).map_err(|_| unreadable(Locale::En))?;
        let locale = locale_of(&value);
        let envelope = open_envelope(value).ok_or_else(|| unreadable(locale))?;
        let json = envelope.world.to_string();
        let world = SimulationWorld::from_save_json(&json, rs, rref).map_err(|e| match e {
            LoadError::RulesetMismatch { found, .. } => {
                Messages::save_needs_pack(&found.id, locale)
            }
            LoadError::Json(_) => unreadable(locale),
        })?;
        if !maps_whole(&world) {
            return Err(unreadable(locale));
        }
        let mut session = Self::from_world(world)?;
        for line in envelope.session.ring {
            session.ring.push(line);
        }
        let mut greeting = welcome_back(session.world());
        // C restore.c:948-949: welcome(FALSE), then check_special_room(FALSE)
        let here = session.world().hero_coord();
        let events = session.world_mut().check_special_room(false, here, here);
        greeting.extend(events.into_iter().filter_map(|e| match e {
            GameEvent::LogMessage { text } => Some(text),
            _ => None,
        }));
        Ok((session, greeting))
    }

    /// What C shows once the save is written (C `dosave`): "Saving..." on
    /// the message line, then "Be seeing you..." as the windows close. A
    /// frontend shows them, in this order, after [`Reply::Saved`].
    pub fn save_lines(&self) -> Vec<String> {
        let loc = self.world().locale;
        let lines = [Messages::saving(loc), Messages::be_seeing_you(loc)];
        lines.map(str::to_string).to_vec()
    }

    // C: save.c dosave (a live game's command: done() ends the program, so a
    // finished game is never saved). `y_n` answers 'n' to anything but 'y'.
    #[allow(clippy::result_large_err)]
    pub(crate) fn ask_save(&self, answers: &mut Answers) -> Result<Plan, Reply> {
        if self.world().game_end().is_some() {
            return Err(refuse(""));
        }
        match answers.take() {
            None => Err(Reply::Ask(Prompt {
                id: "yn_function:save".into(),
                text: Messages::really_save(self.world().locale).into(),
                kind: PromptKind::YesNo {
                    choices: "yn".into(),
                },
            })),
            Some(Answer::YesNo('y')) => Ok(Plan::Save),
            Some(_) => Err(refuse("")),
        }
    }
}

/// Every level's map is C's `COLNO` x `ROWNO` grid. Serde takes any shape,
/// and a smaller one would be indexed out of bounds.
fn maps_whole(w: &SimulationWorld) -> bool {
    let whole =
        |tiles: &[Vec<Tile>]| tiles.len() == COLNO && tiles.iter().all(|c| c.len() == ROWNO);
    whole(&w.level.tiles) && w.stored_levels.iter().all(|(_, s)| whole(&s.level.tiles))
}

fn open_envelope(value: Value) -> Option<Envelope> {
    let envelope: Envelope = serde_json::from_value(value).ok()?;
    (envelope.magic == MAGIC && envelope.format == SAVE_FORMAT_VERSION).then_some(envelope)
}

/// The locale the save was made in, for its refusals; English if unknown.
fn locale_of(value: &Value) -> Locale {
    serde_json::from_value(value["world"]["locale"].clone()).unwrap_or_default()
}

// C: allmain.c welcome(FALSE): Hello(), the name, then the race adjective and
// the role name. C adds the alignment only after a conversion and the sex only
// after a change; the core has neither.
fn welcome_back(w: &SimulationWorld) -> Vec<String> {
    let g = Greeting::of(w);
    let (race, role) = (&g.race, &g.role);
    let welcome = Messages::welcome_back(g.hello, g.name, race, role, w.locale);
    let mut events = Vec::new();
    w.hellish_smoke_mesg(&mut events);
    let mut lines = vec![welcome];
    lines.extend(lines_of_events(events));
    lines.extend(w.level_annotation());
    lines
}

/// The words C's greetings (`allmain.c welcome`) name the hero by.
pub(crate) struct Greeting<'a> {
    /// C `Hello()`.
    pub hello: &'static str,
    pub name: &'a str,
    /// C `urace.adj` (Ukrainian names the race by its noun).
    pub race: String,
    /// C `urole.name.f` for a female hero when the role has one, else `name.m`.
    pub role: String,
    /// C `genders[flags.female].adj` where `welcome(TRUE)` names it: a role
    /// with no female name that allows both genders; else `None`.
    pub female: Option<bool>,
}

impl<'a> Greeting<'a> {
    pub fn of(w: &'a SimulationWorld) -> Self {
        let loc = w.locale;
        let player = w.arena.actors.get(w.player_id);
        let race = race_stats(w.hero_race);
        let female = w.hero_female();
        let role = role_stats(&w.role_name);
        let female_name = role.and_then(|r| r.name_female);
        let role_name = female_name
            .filter(|_| female)
            .unwrap_or(w.role_name.as_str());
        let named = role.is_some_and(|r| r.name_female.is_none() && r.both_genders);
        Self {
            hello: Messages::hello(&w.role_name, loc),
            name: player.map_or("", |p| p.name.as_str()),
            race: match loc {
                Locale::En => race.adjective.into(),
                Locale::Uk => t_monster(race.noun, loc),
            },
            role: role_title(role_name, loc),
            female: named.then_some(female),
        }
    }
}

/// The localized role name; a role with no `role.<name>` key keeps its name.
fn role_title(role: &str, loc: Locale) -> String {
    let key = format!("role.{}", role.to_lowercase());
    ALL_KEYS
        .iter()
        .find(|k| **k == key)
        .map_or_else(|| role.to_string(), |k| t(k, loc).to_string())
}
