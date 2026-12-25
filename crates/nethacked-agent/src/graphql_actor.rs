//! The thread that owns the GraphQL server's game.

use std::sync::{Arc, Mutex};

use nethacked_data::ruleset::{Ruleset, RulesetRef};
use nethacked_sim::CharacterChoice;
use tokio::sync::oneshot;

use crate::naming::{DiscoveryRow, InventoryRow};
use crate::observation::{GameObservation, TileInspection};
use crate::{render_ascii_map, ActionArgs, AgentSession};

/// Requests handled by the dedicated session actor thread.
///
/// The owner runtime is single-threaded (`OwnerBridge` is `!Send`), so the
/// `AgentSession` lives on one dedicated thread and every resolver round-trips
/// through this channel. All payloads are plain `Send` data.
pub(crate) enum SessionRequest {
    Observation(oneshot::Sender<GameObservation>),
    AsciiMap(oneshot::Sender<String>),
    /// The pack as `display_inventory` shows it.
    Inventory(oneshot::Sender<Vec<InventoryRow>>),
    /// The discoveries list (`class`: a class symbol, else all).
    Discoveries(Option<char>, oneshot::Sender<Vec<DiscoveryRow>>),
    InspectTile {
        x: usize,
        y: usize,
        respond: oneshot::Sender<Result<TileInspection, String>>,
    },
    Ruleset(oneshot::Sender<Arc<Ruleset>>),
    /// A text action by name, parsed by the session (`parse_named`: the
    /// hero's spot, an item by carried index), then stepped.
    Step {
        name: String,
        args: ActionArgs,
        respond: oneshot::Sender<Result<(GameObservation, String), String>>,
    },
    Reset {
        seed: u64,
        respond: oneshot::Sender<Result<(), String>>,
    },
    ResetWithCharacter {
        choice: Box<CharacterChoice>,
        respond: oneshot::Sender<Result<(GameObservation, String), String>>,
    },
}

/// Owns the single-threaded `AgentSession` on a dedicated OS thread.
pub struct SessionActor {
    tx: Mutex<std::sync::mpsc::Sender<SessionRequest>>,
}

impl SessionActor {
    /// Spawn the session thread with a fresh game at `seed`.
    ///
    /// The `AgentSession` is made inside the thread: the owner runtime is `!Send`.
    pub fn spawn(seed: u64) -> Result<Self, String> {
        Self::spawn_with(seed, false)
    }

    /// [`Self::spawn`]; `live` starts the session at the host's time.
    pub(crate) fn spawn_with(seed: u64, live: bool) -> Result<Self, String> {
        let (tx, rx) = std::sync::mpsc::channel::<SessionRequest>();
        let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<(), String>>();
        let dev = crate::stage::dev_from_env(); // here: the thread would race with the caller
        std::thread::Builder::new()
            .name("nethacked-graphql-session".to_string())
            .spawn(move || {
                let session = match AgentSession::new(seed) {
                    Ok(mut session) => {
                        session.set_dev(dev); // `stage`, as in MCP
                        if live {
                            session.start_host_clock();
                        }
                        let _ = ready_tx.send(Ok(()));
                        session
                    }
                    Err(e) => {
                        let _ = ready_tx.send(Err(e));
                        return;
                    }
                };
                run_session(session, rx)
            })
            .map_err(|e| format!("failed to spawn session actor thread: {e}"))?;
        ready_rx
            .recv()
            .map_err(|_| "session actor terminated".to_string())??;
        Ok(Self { tx: Mutex::new(tx) })
    }

    /// Round-trip one request to the session thread and await its reply.
    pub(crate) async fn call<T: Send>(
        &self,
        build: impl FnOnce(oneshot::Sender<T>) -> SessionRequest,
    ) -> Result<T, String> {
        let (respond, rx) = oneshot::channel();
        self.tx
            .lock()
            .unwrap()
            .send(build(respond))
            .map_err(|_| "session actor terminated".to_string())?;
        rx.await.map_err(|_| "session actor terminated".to_string())
    }
}

fn run_session(mut session: AgentSession, rx: std::sync::mpsc::Receiver<SessionRequest>) {
    while let Ok(request) = rx.recv() {
        match request {
            SessionRequest::Observation(respond) => {
                let _ = respond.send(session.get_observation());
            }
            SessionRequest::Inventory(respond) => {
                let _ = respond.send(session.inventory_rows());
            }
            SessionRequest::Discoveries(class, respond) => {
                let _ = respond.send(session.discovery_rows(class));
            }
            SessionRequest::AsciiMap(respond) => {
                let _ = respond.send(render_ascii_map(session.world()));
            }
            SessionRequest::InspectTile { x, y, respond } => {
                let _ = respond.send(session.inspect_tile(x, y));
            }
            SessionRequest::Ruleset(respond) => {
                let _ = respond.send(Arc::clone(&session.world().ruleset));
            }
            SessionRequest::Step {
                name,
                mut args,
                respond,
            } => {
                args.player = session.player_coord();
                let result = session
                    .step_named(&name, &args)
                    .map(|obs| (obs, render_ascii_map(session.world())));
                let _ = respond.send(result);
            }
            SessionRequest::Reset { seed, respond } => {
                let result = match AgentSession::new(seed) {
                    Ok(fresh) => {
                        session = fresh.replacing(&session);
                        Ok(())
                    }
                    Err(e) => Err(e),
                };
                let _ = respond.send(result);
            }
            SessionRequest::ResetWithCharacter { choice, respond } => {
                let (rs, rref) = (Ruleset::vanilla(), RulesetRef::vanilla());
                let result = match AgentSession::new_with_choice(*choice, rs, rref) {
                    Ok(fresh) => {
                        session = fresh.replacing(&session);
                        Ok((session.get_observation(), render_ascii_map(session.world())))
                    }
                    Err(e) => Err(e),
                };
                let _ = respond.send(result);
            }
        }
    }
}
