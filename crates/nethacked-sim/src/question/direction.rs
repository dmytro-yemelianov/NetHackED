//! The question where to dig, to pick a lock or to aim a camera (cmd.c `getdir`
//! for dig.c `use_pick_axe`, lock.c `pick_lock` and apply.c `use_camera`): its state, its prompt and its answer, a movement key as text.

use nethacked_arena::ItemId;
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_core::{ActionAst, Reply};
use nethacked_i18n::Messages;
use nethacked_types::Direction;
use serde::{Deserialize, Serialize};

use super::{PendingQuestion, QuestionKind, QuestionView};
use crate::dig::DIR_KEYS;
use crate::events::GameEvent;
use crate::monmove::flags::nodiag;
use crate::trap::pits::DIRS;
use crate::world::{say, SimulationWorld};

/// What the hero wants a direction for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Aim {
    /// dig.c `use_pick_axe`.
    #[default]
    Dig,
    /// lock.c `pick_lock`.
    PickLock,
    /// music.c `do_improvisation`: a fire or a frost horn.
    Horn,
    /// apply.c `use_camera`.
    Camera,
    /// steed.c `use_saddle`.
    Saddle,
    /// apply.c `use_leash`.
    Leash,
    /// apply.c `use_stethoscope`.
    Stethoscope,
    /// apply.c `use_figurine`.
    Figurine,
    /// apply.c `use_whip`.
    Whip,
    /// sounds.c `tiphat`.
    TipHat,
    /// polyself.c `dobreathe`.
    Breath,
    /// polyself.c `dospit`.
    Spit,
    /// pickup.c `doloot`, of a monster's saddle.
    Loot,
}

/// In what direction does the hero dig, pick a lock or blow a horn?
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirectionQuestion {
    /// C's `qbuf`, with the keys of the likely directions.
    pub prompt: String,
    /// What is applied, where the command applies something.
    pub obj: Option<ItemId>,
    #[serde(default)]
    pub aim: Aim,
}

impl DirectionQuestion {
    /// One key: `h` `j` `k` `l` `y` `u` `b` `n`, `<`, `>`, `.` or `s`.
    pub(super) fn view(&self) -> QuestionView {
        QuestionView {
            text: self.prompt.clone(),
            kind: QuestionKind::Text,
            rows: Vec::new(),
            heads: Vec::new(),
            browse: None,
        }
    }
}

/// C `movecmd` and getdir's own keys: `u.dx`, `u.dy` and `u.dz`.
fn direction_of(key: &str) -> Option<(i32, i32, i32)> {
    Some(match key.trim() {
        "." | "s" => (0, 0, 0),
        ">" => (0, 0, 1),
        "<" => (0, 0, -1),
        key => {
            let nth = DIR_KEYS.iter().position(|k| key == k.to_string())?;
            (DIRS[nth].0, DIRS[nth].1, 0)
        }
    })
}

impl SimulationWorld {
    /// The way a command takes with its key leaves `u.dx`, `u.dy` and `u.dz`,
    /// which a later spell may use.
    // C: cmd.c set_move_cmd; lock.c, dokick.c getdir
    pub(crate) fn face_command(&mut self, action: &ActionAst) {
        match action {
            ActionAst::Move(dir) | ActionAst::Run(dir, _) => self.plight.face(*dir),
            ActionAst::MeleeAttack(at)
            | ActionAst::OpenDoor(at)
            | ActionAst::CloseDoor(at)
            | ActionAst::Kick(at) => {
                let u = self.hero_coord();
                let way = |to: usize, from: usize| (to as i64 - from as i64).signum() as i32;
                self.plight.set_udir(way(at.x, u.x), way(at.y, u.y), 0);
            }
            ActionAst::Descend => self.plight.face(Direction::Down),
            ActionAst::Ascend => self.plight.face(Direction::Up),
            _ => {}
        }
    }

    /// Asks for a direction; [`Self::answer_direction`] goes on.
    pub(crate) fn ask_direction(&mut self, prompt: String, obj: ItemId, aim: Aim) {
        self.ask_aim(prompt, Some(obj), aim);
    }

    /// The same of a command that may apply nothing.
    pub(crate) fn ask_aim(&mut self, prompt: String, obj: Option<ItemId>, aim: Aim) {
        let q = DirectionQuestion { prompt, obj, aim };
        self.pending = Some(PendingQuestion::Direction(q));
    }

    /// C `getdir(prompt)` once a key is read: `u.dx`, `u.dy` and `u.dz`.
    // not modelled: its help window for a wrong key, and its mouse (M8)
    // C: cmd.c getdir
    pub(super) fn getdir_reply(
        &mut self,
        reply: Reply,
        events: &mut Vec<GameEvent>,
    ) -> Option<(i32, i32, i32)> {
        let Reply::Text(key) = reply else {
            self.plight.udz = 0;
            return None;
        };
        let Some((dx, dy, dz)) = direction_of(&key) else {
            self.plight.udz = 0;
            return None;
        };
        let dir = match dz {
            0 => Direction::all_compass()
                .into_iter()
                .find(|d| d.delta() == (dx as isize, dy as isize))
                .unwrap_or(Direction::None),
            1 => Direction::Down,
            _ => Direction::Up,
        };
        let (x, y) = self.getdir(dir, events)?.delta();
        Some((x as i32, y as i32, dz))
    }

    /// C `getdir`'s end, with the direction already named by the command:
    /// `None` where the hero's form cannot go; a stunned or a confused hero
    /// aims at random.
    // C: part of cmd.c getdir
    pub(crate) fn getdir(
        &mut self,
        dir: Direction,
        events: &mut Vec<GameEvent>,
    ) -> Option<Direction> {
        let (dx, dy) = dir.delta();
        if dx != 0 && dy != 0 && self.youmonst_data().is_some_and(nodiag) {
            self.plight.set_udir(0, 0, 0);
            say(events, Messages::cant_orient_yourself(self.locale));
            return None;
        }
        let level = !matches!(dir, Direction::Up | Direction::Down);
        let dir = match level && self.hero_moves_at_random() {
            true => self.confdir(),
            false => dir,
        };
        self.plight.face(dir);
        Some(dir)
    }

    /// The answer to where she digs or picks a lock: a key that is no
    /// direction, or no answer, ends the command and takes no time; a horn
    /// takes its time all the same.
    // C: dig.c use_pick_axe; lock.c pick_lock; music.c do_improvisation; apply.c use_camera
    pub(crate) fn answer_direction(&mut self, reply: Reply) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let Some(PendingQuestion::Direction(q)) = self.pending.take() else {
            return events;
        };
        // C draws it before its getdir
        let drowned = q.aim == Aim::Stethoscope && self.stethoscope_interferes();
        let dir = self.getdir_reply(reply, &mut events);
        let took = match (q.aim, q.obj) {
            (Aim::Stethoscope, Some(obj)) => {
                self.use_stethoscope_aimed(obj, dir, drowned, &mut events)
            }
            _ => self.aimed(q.aim, q.obj, dir, &mut events),
        };
        if took && (self.pending.is_some() || q.obj.is_none()) {
            // "Really attack?" or the shopkeeper's bill for a burnt door: that
            // question keeps the move, which `applied` leaves to an answer
            self.scheduler.hero_act(NORMAL_SPEED);
        }
        if let Some(obj) = q.obj {
            self.applied(obj, took, &mut events);
        }
        events
    }

    /// The command that asked goes on with the direction; whether it takes time.
    fn aimed(
        &mut self,
        aim: Aim,
        obj: Option<ItemId>,
        dir: Option<(i32, i32, i32)>,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        match (aim, obj) {
            (Aim::Saddle, _) => self.use_saddle_aimed(obj, dir, events),
            (Aim::Figurine, _) => self.use_figurine_aimed(obj, dir, events),
            (Aim::Whip, _) => self.use_whip_aimed(obj, dir, events),
            (Aim::TipHat, _) => self.tiphat_aimed(dir, events),
            (Aim::Breath, _) => self.dobreathe_aimed(obj, dir, events),
            (Aim::Spit, _) => self.dospit_aimed(obj, dir, events),
            (Aim::Loot, _) => self.loot_aimed(dir, events),
            (Aim::Dig | Aim::PickLock | Aim::Horn | Aim::Camera | Aim::Leash, None) => false,
            (Aim::Stethoscope, _) => false, // `answer_direction`
            (Aim::Leash, Some(obj)) => self.use_leash_aimed(obj, dir, events),
            (Aim::Dig, Some(obj)) => dir.is_some_and(|dir| {
                self.uwep() == Some(obj) && self.use_pick_axe2(obj, dir, events)
            }),
            (Aim::PickLock, Some(obj)) => {
                let (to, here) = (dir.map(|d| (d.0, d.1)), self.hero_coord());
                let dz = dir.map_or(0, |d| d.2);
                self.get_adjacent_loc(to, None, here, events)
                    .is_some_and(|at| self.pick_lock_at(obj, (at, dz), None, events) != 0)
            }
            (Aim::Horn, Some(obj)) => {
                self.horn_aimed(obj, dir, events);
                true
            }
            (Aim::Camera, Some(obj)) => {
                if let Some(dir) = dir {
                    self.camera_towards(obj, dir, events);
                }
                dir.is_some()
            }
        }
    }
}
