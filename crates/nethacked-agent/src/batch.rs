//! Batch games of the bots, with recordings that replay without the bot.
//!
//! A recording is JSONL: a [`Header`], each input the engine got, a
//! [`Footer`]. It replays only on the engine that made it: a changed draw
//! changes the game, and there is no migration.

mod play;
mod pool;
mod replay;

pub use play::{play, record, record_with, GameSpec, Played, BOTS};
pub use pool::{default_threads, pool};
pub use replay::{replay, replay_files};

use nethacked_data::roles::CharacterConfig;
use nethacked_data::ruleset::RulesetRef;
use nethacked_sim::SimulationWorld;
use serde::{Deserialize, Serialize};

use crate::arena::Limits;

/// The format of a recording.
pub const FORMAT: u32 = 1;
/// The version of the engine and the commit it was built from.
pub const ENGINE: &str = concat!(env!("CARGO_PKG_VERSION"), " ", env!("NETHACKED_COMMIT"));

/// The first line of a recording.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Header {
    pub format: u32,
    pub engine: String,
    pub ruleset: RulesetRef,
    pub bot: String,
    pub seed: u64,
    pub character: CharacterConfig,
    pub max_turns: u64,
}

/// The last line of a recording.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Footer {
    pub end: String,
    pub inputs: u64,
    pub turns: u64,
    pub depth: i32,
    /// FNV-1a of the saved world with its keys in order; empty when the
    /// engine panicked, for its world is half changed.
    pub world: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub panic: Option<Panic>,
}

/// Where a game panicked and what it said.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Panic {
    pub in_engine: bool,
    pub message: String,
}

fn limits(max_turns: u64) -> Limits {
    Limits {
        turns: max_turns,
        inputs: max_turns.saturating_mul(20).saturating_add(100),
    }
}

/// The footer of a world that no panic of the engine has left half changed.
fn footer_of(world: &SimulationWorld, end: &str, inputs: u64) -> Footer {
    let mut footer = Footer {
        end: end.into(),
        inputs,
        turns: world.scheduler.turn,
        depth: world.depth(world.u_uz()),
        ..Footer::default()
    };
    match std::panic::catch_unwind(|| hash(world)) {
        Ok(hash) => footer.world = hash,
        Err(e) => {
            let message = format!("in the save: {}", message_of(&*e));
            footer.panic = Some(Panic {
                in_engine: false,
                message,
            });
        }
    }
    footer
}

fn message_of(payload: &(dyn std::any::Any + Send)) -> String {
    let text = payload.downcast_ref::<String>().map(String::as_str);
    let text = text.or_else(|| payload.downcast_ref::<&str>().copied());
    text.unwrap_or("a panic without a message").into()
}

fn hash(world: &SimulationWorld) -> String {
    let json = world.to_save_json().expect("the world saves");
    let value: serde_json::Value = serde_json::from_str(&json).expect("a save is JSON");
    let mut bytes = Vec::with_capacity(json.len());
    canonical(&value, &mut bytes);
    let fnv = bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
    });
    format!("{fnv:016x}")
}

/// `value` as JSON with the keys of every object in order, whatever order
/// `serde_json` was built to keep.
fn canonical(value: &serde_json::Value, out: &mut Vec<u8>) {
    use serde_json::Value;
    match value {
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort_unstable();
            for key in keys {
                out.push(b'{');
                out.extend_from_slice(key.as_bytes());
                out.push(b':');
                canonical(&map[key], out);
            }
            out.push(b'}');
        }
        Value::Array(items) => {
            out.push(b'[');
            for item in items {
                canonical(item, out);
                out.push(b',');
            }
            out.push(b']');
        }
        leaf => out.extend_from_slice(leaf.to_string().as_bytes()),
    }
}
