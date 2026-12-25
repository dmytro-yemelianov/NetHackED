//! C's occupations (cmd.c set_occupation, timed_occupation; allmain.c
//! moveloop_core, stop_occupation; hack.c nomul, monster_nearby). A command
//! that takes several turns (a meal, a counted search or rest) runs inside
//! one step, a hero's move at a time, until it ends or is interrupted.

use nethacked_arena::{ActorId, ActorRecord, MApType};
use nethacked_core::{energy::NORMAL_SPEED, ActionAst};
use nethacked_data::mondata::is_hider;
use nethacked_data::ruleset::MonsterDef;
use nethacked_data::Prop;
use nethacked_i18n::{Forcing, Locale, LockAct, LockWork, Messages, SafeCmd};
use nethacked_types::AttackType;
use serde::{Deserialize, Serialize};

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

/// C `go.occupation` with its `occtxt`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Occupation {
    /// C `eatfood`, "eating `<the food>`": the food's name.
    Eating(String),
    /// C `timed_occupation` over `dosearch`, "searching".
    Searching,
    /// C `timed_occupation` over `donull`, "waiting".
    Waiting,
    /// C do_wear.c `take_off`, "disrobing" (or "disarming" when only
    /// weapons were listed).
    TakingOff { disarming: bool },
    /// C `dig`, "digging" ("chopping" with an axe), and C `gd.did_dig_msg`:
    /// she has said how hard she hits.
    Digging { chopping: bool, did_dig_msg: bool },
    /// C `picklock`: C reads `lock_action()` for its text.
    PickingLock(LockAct),
    /// C `forcelock`, "forcing the lock".
    ForcingLock,
    /// C `set_occupation(learn, "studying", 0)`: `spells.spbook`.
    Studying,
    /// C `set_occupation(opentin, "opening the tin", 0)`: `moveloop.tin`.
    OpeningTin,
    /// C `set_occupation(engrave, "engraving", 0)`: `moveloop.engraving`.
    Engraving,
    /// C `set_occupation(set_trap, "setting the trap", 0)`: `marks.trapinfo`.
    SettingTrap,
}

impl Occupation {
    /// C `go.occupation == eatfood || go.occupation == opentin`.
    pub(crate) fn is_meal(&self) -> bool {
        matches!(self, Occupation::Eating(_) | Occupation::OpeningTin)
    }

    /// The verb of C's `occtxt`.
    pub fn verb(&self) -> &'static str {
        match self {
            Occupation::Eating(_) => "eating",
            Occupation::Searching => "searching",
            Occupation::Waiting => "waiting",
            Occupation::TakingOff { disarming: false } => "disrobing",
            Occupation::TakingOff { disarming: true } => "disarming",
            Occupation::Digging { chopping, .. } if *chopping => "chopping",
            Occupation::Digging { .. } => "digging",
            Occupation::SettingTrap => "setting the trap",
            Occupation::PickingLock(act) => act.text(Locale::En),
            Occupation::ForcingLock => "forcing the lock",
            Occupation::Studying => "studying",
            Occupation::OpeningTin => "opening the tin",
            Occupation::Engraving => "engraving",
        }
    }
}

impl SimulationWorld {
    /// What the hero is busy with (C `occtxt`'s verb: "eating", "searching",
    /// "waiting"); `None` when idle. A step runs an occupation to its end,
    /// so only a step that ended the game leaves one set.
    pub fn occupation(&self) -> Option<&'static str> {
        self.moveloop.occupation.as_ref().map(Occupation::verb)
    }

    /// Whether `stop_occupation` or `nomul(0)` stopped the hero during the
    /// last step (a count or an occupation was cut short).
    pub fn interrupted(&self) -> bool {
        self.moveloop.interrupted
    }

    /// C `monster_nearby`: a hostile monster that can attack (any monster
    /// when hallucinating), next to the hero, not posing as furniture or an
    /// object, not hiding, not helpless, not scared by her square and seen
    /// or sensed.
    // C: hack.c monster_nearby
    pub fn monster_nearby(&self) -> bool {
        let Some(hero) = self.arena.actors.get(self.player_id) else {
            return false;
        };
        let hallu = self.hero.afflictions.transient.hallucinating > 0;
        let (_, spotted) = self.compute_perception();
        self.arena.actors.iter().any(|(id, m)| {
            let (dx, dy) = (
                m.coord.x.abs_diff(hero.coord.x),
                m.coord.y.abs_diff(hero.coord.y),
            );
            id != self.player_id
                && !m.is_dead
                && m.hp > 0
                && dx.max(dy) == 1
                && !matches!(m.mon.m_ap_type, MApType::Furniture | MApType::Object)
                && (hallu || (!m.is_peaceful && !m.is_tame && !self.noattacks(m)))
                && !(m.mon.mundetected && self.ruleset.monster_for_actor(m).is_some_and(is_hider))
                && !m.mon.msleeping && m.mon.mcanmove // !helpless(mtmp)
                && !self.onscary(hero.coord, id)
                && spotted.contains(&id)
        })
    }

    /// [`noattacks`] of the monster `m`.
    pub(crate) fn noattacks(&self, m: &ActorRecord) -> bool {
        self.ruleset.monster_for_actor(m).is_some_and(noattacks)
    }

    /// C `danger_uprops`: stoned, slimed, strangled or sick.
    // C: do.c danger_uprops
    fn danger_uprops(&self) -> bool {
        let sick = self.uprop(Prop::Sick).intrinsic != 0;
        self.stoned_left() != 0 || self.slimed_left() != 0 || self.strangled() || sick
    }

    /// C `cmd_safety_prevention` with `flags.safe_wait` and
    /// `iflags.cmdassist` on, their defaults: a command neither forced by
    /// the `m` prefix (`menu_requested`) nor counted is refused while a
    /// monster that may hit stands next to the hero or a deadly illness
    /// runs. The line is a `Norep`; the refused command takes no time.
    // C: do.c cmd_safety_prevention
    pub(crate) fn cmd_safety_prevention(
        &mut self,
        cmd: SafeCmd,
        menu_requested: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        if menu_requested || self.moveloop.multi != 0 {
            return false;
        }
        let line = if self.monster_nearby() {
            Messages::safety_monster_nearby(cmd, self.locale)
        } else if self.danger_uprops() {
            Messages::safety_danger(cmd, self.locale)
        } else {
            return false;
        };
        self.norep(events, line);
        true
    }

    /// The first lines of C `dosearch` and `donull`: `cmd_safety_prevention`
    /// refuses the search or the rest. A helpless hero reads no command, so
    /// the turns she waits out are not refused.
    // C: detect.c dosearch; do.c donull
    pub(crate) fn refuses_unsafe(
        &mut self,
        action: &ActionAst,
        menu_requested: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let cmd = match action {
            ActionAst::Search => SafeCmd::Search,
            ActionAst::Wait => SafeCmd::Wait,
            _ => return false,
        };
        self.hero_in_play()
            && !self.hero_helpless()
            && self.cmd_safety_prevention(cmd, menu_requested, events)
    }

    /// C `parse` and `rhack` for the step's command: a count loses one
    /// (`multi--`), and a counted search or rest becomes C's timed
    /// occupation (`set_occupation(fn, f_text, multi)`).
    // C: cmd.c rhack
    pub(crate) fn begin_command(&mut self, action: &ActionAst) {
        if !self.hero_in_play() {
            return;
        }
        // C rhack: autopickup back on, and travel off until a command sets it
        let ctx = &mut self.move_ctx;
        (ctx.nopick, ctx.travel, ctx.travel1) = (false, false, false);
        let ml = &mut self.moveloop;
        ml.interrupted = false;
        ml.multi = ml.multi.saturating_sub(1);
        let timed = match action {
            ActionAst::Search => Some(Occupation::Searching),
            ActionAst::Wait => Some(Occupation::Waiting),
            _ => None,
        };
        if ml.multi > 0 && ml.occupation.is_none() {
            ml.occupation = timed;
        }
    }

    /// The rest of C's loop for a step: while an occupation is set and the
    /// game goes on, each hero's move runs it (or, helpless, waits).
    // C: allmain.c moveloop_core
    pub(crate) fn run_occupation(&mut self, events: &mut Vec<GameEvent>) {
        // a question stops the loop where C waits for the answer
        while self.moveloop.occupation.is_some() && self.hero_in_play() && self.pending.is_none() {
            let turn = if self.hero_helpless() {
                self.act(ActionAst::Wait)
            } else {
                self.occupation_turn()
            };
            events.extend(turn);
        }
    }

    pub(crate) fn hero_in_play(&self) -> bool {
        let alive = self.arena.actors.get(self.player_id);
        self.ending.game.is_none() && alive.is_some_and(|p| !p.is_dead && p.hp > 0)
    }

    /// One pass of C `moveloop_core` with an occupation: it runs, then a
    /// monster next to the hero stops it (`stop_occupation`, `reset_eat`),
    /// then the move is spent as after any command.
    // C: allmain.c moveloop_core
    fn occupation_turn(&mut self) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let start = self.begin_hero_action();
        let going = match self.moveloop.occupation {
            Some(Occupation::Eating(_)) => self.eatfood(&mut events),
            Some(Occupation::Searching) => {
                self.dosearch0(false, &mut events);
                self.timed_occupation()
            }
            Some(Occupation::Waiting) => self.timed_occupation(),
            Some(Occupation::TakingOff { .. }) => self.take_off_step(&mut events),
            Some(Occupation::Digging { .. }) => self.dig(&mut events),
            Some(Occupation::PickingLock(_)) => self.picklock(&mut events),
            Some(Occupation::ForcingLock) => self.forcelock(&mut events),
            Some(Occupation::Studying) => self.learn(&mut events),
            Some(Occupation::Engraving) => self.engrave(&mut events),
            Some(Occupation::OpeningTin) => self.opentin(&mut events),
            Some(Occupation::SettingTrap) => self.set_trap(&mut events),
            None => false,
        };
        if !going {
            self.moveloop.occupation = None;
        }
        if self.ending.game.is_none() && self.monster_nearby() {
            self.stop_occupation(&mut events);
            self.reset_eat();
        }
        self.scheduler.hero_act(NORMAL_SPEED);
        self.hold_time_while_asked(start.0);
        self.end_hero_action(start, false, &mut events);
        events
    }

    /// C `timed_occupation` after its command: the count goes down; the
    /// occupation lasts while some is left.
    // C: cmd.c timed_occupation
    fn timed_occupation(&mut self) -> bool {
        let multi = &mut self.moveloop.multi;
        *multi = multi.saturating_sub(1);
        *multi > 0
    }

    /// C `stop_occupation`: "You stop <occtxt>." (a meal at its last bite
    /// finishes instead), then `nomul(0)`.
    // C: allmain.c stop_occupation
    pub(crate) fn stop_occupation(&mut self, events: &mut Vec<GameEvent>) {
        if let Some(occ) = self.moveloop.occupation.take() {
            if !self.maybe_finished_meal(&occ, events) {
                let line = match &occ {
                    Occupation::Eating(food) => Messages::stop_eating(food, self.locale),
                    Occupation::Searching => Messages::stop_searching(false, self.locale).into(),
                    Occupation::Waiting => Messages::stop_searching(true, self.locale).into(),
                    Occupation::TakingOff { disarming } => {
                        Messages::taking_off_all("stop", *disarming, self.locale)
                    }
                    Occupation::Digging { chopping, .. } => {
                        Messages::stop_digging(*chopping, self.locale).into()
                    }
                    Occupation::PickingLock(act) => {
                        Messages::lock_work(LockWork::Stop, *act, self.locale)
                    }
                    Occupation::ForcingLock => {
                        Messages::forcing_lock(Forcing::Stop, self.locale).into()
                    }
                    Occupation::Studying
                    | Occupation::OpeningTin
                    | Occupation::Engraving
                    | Occupation::SettingTrap => Messages::stop_working(occ.verb(), self.locale),
                };
                say(events, &line);
            }
        }
        self.nomul();
        self.moveloop.canned_rub = None; // cmdq_clear, also of a helpless hero
    }

    /// C `nomul(0)`: a count or a run stops (`end_running`), and the hero wakes; a
    /// helpless hero (C `multi < 0`) is left as she is. The engine's `nomul(-n)` is the
    /// hero's helplessness, set where C calls it.
    // not modelled: `cmdq_clear` of C's queue of repeated commands, which the engine does not
    // hold (the interface, M8)
    // C: hack.c nomul
    pub(crate) fn nomul(&mut self) {
        if self.hero_helpless() {
            return;
        }
        self.gods.uinvulnerable = false;
        self.moveloop.usleep = 0;
        self.moveloop.multi = 0;
        self.moveloop.multi_reason = None;
        self.moveloop.interrupted = true;
        self.end_running(true);
        self.moveloop.canned_rub = None; // cmdq_clear
    }

    /// C `steal`: `stop_donning(otmp)`, then "you're going to notice the
    /// theft..." (`stop_occupation`).
    // C: steal.c steal
    pub(crate) fn notice_theft(
        &mut self,
        otmp: nethacked_arena::ItemId,
        events: &mut Vec<GameEvent>,
    ) {
        self.stop_donning(Some(otmp), events);
        self.stop_occupation(events);
    }

    /// C `hitmu` and `missmu` end with `stop_occupation`: a monster's melee
    /// attack on the hero, hit or miss, interrupts her (unless it ended the
    /// game).
    // C: mhitu.c hitmu, missmu
    pub(crate) fn attacked_hero(&mut self, defender: ActorId, events: &mut Vec<GameEvent>) {
        if defender == self.player_id && self.ending.game.is_none() {
            self.stop_occupation(events);
        }
    }
}
/// C `noattacks(ptr)`: every attack is passive or an explosion at death.
// C: mondata.c noattacks
pub(crate) fn noattacks(def: &MonsterDef) -> bool {
    let idle = |at| matches!(at, AttackType::Passive | AttackType::Boom);
    def.attacks.iter().all(|a| idle(a.at))
}
