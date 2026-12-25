//! The hero's side of C's turn loop (allmain.c moveloop_core): the steps
//! that run once per turn after the turn counter moves, and those that run
//! once per hero action after the turns it took. The monsters' side stays
//! in `turns.rs`.

use nethacked_core::inventory::EncumbranceTier as Cap;
use nethacked_core::religion::tick_prayer_timeout;
use nethacked_data::{Prop, RoleId};
use nethacked_i18n::Messages;
use serde::{Deserialize, Serialize};

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::helpless::MultiReason;
use crate::mcastu::bz_m_spell;
use crate::ray::bz_ofs_ad;
use crate::sight::UTrapType;
use crate::world::{say, SimulationWorld};
use nethacked_types::{Coord, DamageType, Tile, COLNO, MAXULEV, ROWNO};

/// C `struct tin_info` (context.h:39-43); C's `o_id` finds the tin again
/// after a save, the id here survives one.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TinInfo {
    pub tin: Option<nethacked_arena::ItemId>,
    pub usedtime: i32,
    pub reqtime: i32,
}

/// C `struct engrave_info` (context.h:77-85).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EngraveInfo {
    /// C `text`: what is being engraved.
    pub text: String,
    /// C `nextc`: where in `text` the next characters are.
    pub nextc: usize,
    /// C `stylus`: the object doing the writing.
    pub stylus: Option<nethacked_arena::ItemId>,
    /// C `type`: `DUST`, `MARK` and the like (engrave.h:26-31).
    pub kind: i8,
    /// C `pos`.
    pub pos: Option<Coord>,
    /// C `actionct`: the turns spent so far.
    pub actionct: i32,
}

/// C's `mvl_change` when it is not 0 (allmain.c `moveloop_core`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormChange {
    Polymorph,
    Were,
}

/// The context of C's turn loop that the hero's steps read.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MoveLoop {
    /// C `svc.context.seer_turn`: the turn random clairvoyance is next due.
    pub seer_turn: u64,
    /// C `gm.multi` while positive: the repeats a count has left. The caller
    /// of a counted command sets it; `interrupt_multi` clears it.
    pub multi: u32,
    /// C `iflags.debug_mongen`: no random monsters (oracle traces; off in play).
    pub debug_mongen: bool,
    /// C `iflags.debug_hunger`: no hunger (oracle traces; off in play).
    pub debug_hunger: bool,
    /// C `go.occupation` and its `occtxt`.
    pub occupation: Option<crate::occupation::Occupation>,
    /// What light and warning keep.
    pub glow: crate::glow::Glow,
    /// C `svc.context.victual`: the meal under way or left off.
    pub victual: crate::eat::Victual,
    /// C `svc.context.tin`: the tin being opened.
    pub tin: TinInfo,
    /// C `svc.context.engraving`: the writing under way.
    pub engraving: EngraveInfo,
    /// C `ga.afternmv` when it is none of the armor's, `unfaint` and the
    /// thief's, which the engine tells by their own state.
    pub afternmv: Option<crate::helpless::AfterNmv>,
    /// The rest of the turn while a question asked in it waits.
    pub turn_rest: Option<crate::turn_rest::TurnRest>,
    /// The rest of a prayer while a question asked in it waits.
    pub prayer_rest: Option<crate::turn_rest::PrayerRest>,
    /// A question of the hero's own command waited when the turn began: it
    /// does not stop the turn.
    #[serde(skip)]
    pub asked_before: bool,
    /// `stop_occupation` or `nomul(0)` ran during the last step.
    pub interrupted: bool,
    /// C `gn.nomovemsg` is `You_can_move_again` for the helplessness under
    /// way (`fall_asleep(n, FALSE)`), not "You wake up.".
    pub can_move_again: bool,
    /// C `gn.nomovemsg` when life saving or fainting set it.
    pub nomovemsg: Option<crate::helpless::NoMoveMsg>,
    /// C `gm.multi_reason` when life saving, fainting or sleep set it.
    pub multi_reason: Option<crate::helpless::MultiReason>,
    /// C `newuhs`'s `save_hs` while `saved_hs`: the hunger state a meal
    /// began in, compared at its end.
    pub save_hs: Option<nethacked_core::HungerState>,
    /// C `gf.force_save_hs`: a bite is being taken, though `occupation` does
    /// not tell it. Never set between two commands.
    #[serde(skip)]
    pub force_save_hs: bool,
    /// C `u.usleep`: the turn she was put to sleep in (`fall_asleep`), 0
    /// when she was not, until `unmul`. A save of a flag reads as turn 1.
    #[serde(deserialize_with = "turn_or_flag")]
    pub usleep: u64,
    /// C's static `mvl_change` (allmain.c): a change of form that waits until
    /// she can act (C never saves it).
    #[serde(skip)]
    pub mvl_change: Option<FormChange>,
    /// C's `CQ_CANNED` queue, as far as `dorub` fills it: the object to rub once it is
    /// wielded (C queues its letter). C clears the queue when it saves the game (save.c:1132).
    #[serde(skip)]
    pub canned_rub: Option<nethacked_arena::ItemId>,
    /// C `gl.loot_reset_justpicked`: the first thing `#loot` takes clears the marks of what
    /// was just picked up (C never saves it).
    #[serde(skip)]
    pub loot_reset_justpicked: bool,
    /// `dokick` set `kickedloc` during this command (never saved).
    #[serde(skip)]
    pub kicked_now: bool,
}

/// `MoveLoop::usleep` from a save: the turn, or a flag of an older save
/// (`true` reads as turn 1, before any turn of the game).
fn turn_or_flag<'de, D: serde::Deserializer<'de>>(d: D) -> Result<u64, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum TurnOrFlag {
        Turn(u64),
        Flag(bool),
    }
    Ok(match TurnOrFlag::deserialize(d)? {
        TurnOrFlag::Turn(t) => t,
        TurnOrFlag::Flag(f) => u64::from(f),
    })
}

impl SimulationWorld {
    /// C `moveloop_preamble` for a new game: the window port's `rndencode`,
    /// the starting gear worn (`set_wear`), the kit not just picked up, and
    /// the first random clairvoyance due on turn `rnd(30)`.
    // not modelled: `pickup` (1), the look at the starting square, and the
    // `encumber_msg` after it (allmain.c:75, 91): the engine's preamble
    // comes before C's welcome, whose lines would follow (M8); a restored
    // game's `read_engr_at` (allmain.c:87) and `fix_shop_damage`
    // (allmain.c:88) (M8)
    // C: allmain.c moveloop_preamble
    pub(crate) fn moveloop_preamble(&mut self) {
        // svc.context.rndencode: the escape of the window port's glyphs
        // (windows.c:1432), of no use to the engine
        let _ = self.rnd(9000);
        self.set_wear(None, &mut Vec::new()); // for the side effects of the kit
        self.reset_justpicked();
        self.moveloop.seer_turn = u64::from(self.rnd(30));
    }

    /// C `moveloop_core` once per turn after `nh_timeout`, the hero's side,
    /// in C's order: the prayer timeout, `regen_hp`, `overexert_hp`,
    /// `regen_pw`, teleportitis and polymorph, searching, `gethungry`,
    /// `exerchk` and the engraving wipe. `wtcap` is the burden after the
    /// monsters moved. Stops when the game ends.
    // C: allmain.c moveloop_core
    pub(crate) fn hero_turn(&mut self, wtcap: Cap, moved: bool, events: &mut Vec<GameEvent>) {
        self.gods.ublesscnt = tick_prayer_timeout(self.gods.ublesscnt);
        // while she prays she is in tiptop shape, and does not heal
        let wtcap = match self.gods.uinvulnerable {
            true => Cap::Unencumbered,
            false => {
                self.regen_hp(wtcap, moved, events);
                wtcap
            }
        };
        if wtcap > Cap::Stressed && moved {
            let period = if wtcap < Cap::Overtaxed { 30 } else { 10 };
            if self.scheduler.turn % period == 0 {
                self.overexert_hp(events);
            }
        }
        self.regen_pw(wtcap, events);
        if !self.teleportitis(events) {
            self.hero_turn_after_tele(events);
        }
    }

    /// The rest of `hero_turn` after the change of form.
    // C: allmain.c moveloop_core
    pub(crate) fn hero_turn_after_form(&mut self, events: &mut Vec<GameEvent>) {
        self.autosearch(events);
        if self.warning() {
            self.warnreveal(events);
        }
        if self.attack.were_changes != 0 {
            self.set_uasmon(events); // mainly Drain_resistance
        }
        self.mkot_trap_warn(events);
        self.dosounds(events); // allmain.c:352
        self.do_storms(events);
        if self.hero_gone() {
            return;
        }
        self.gethungry(events);
        if self.ending.game.is_some() {
            return;
        }
        self.age_spells(); // allmain.c:355
        events.extend(self.exerchk());
        self.invault(events); // allmain.c:357
        if !self.turn_waits() {
            self.hero_turn_after_invault(events);
        }
    }

    /// The rest of `hero_turn`, once the vault's guard has his answer.
    // C: allmain.c moveloop_core
    pub(crate) fn hero_turn_after_invault(&mut self, events: &mut Vec<GameEvent>) {
        if self.hero_has_amulet() {
            self.amulet(events); // allmain.c:358
        }
        let dex = self.acurr(Attr::Dex).max(0) as u32;
        if self.rn2(40 + dex * 3) == 0 {
            let cnt = self.rnd(3);
            events.extend(self.u_wipe_engr(cnt));
        }
        self.demigod_intervenes(events);
        if !self.hero_gone() {
            self.planes_move(events);
        }
    }

    /// C `moveloop_core`'s `u.udg_cnt` (allmain.c:362): a demigod's countdown
    /// to `intervene`, which sets it again to `rn1(200, 50)`.
    // C: allmain.c moveloop_core
    fn demigod_intervenes(&mut self, events: &mut Vec<GameEvent>) {
        if !self.plight.uevent.udemigod || self.gods.uinvulnerable {
            return;
        }
        self.plight.udg_cnt = self.plight.udg_cnt.saturating_sub(1);
        if self.plight.udg_cnt == 0 {
            self.intervene(events);
            self.plight.udg_cnt = self.rn1(200, 50) as u32;
        }
    }

    /// C `moveloop_core` once per hero action, after the turns it took: the
    /// burden report, the random clairvoyance, the
    /// kinds next to her seen close up and her own every-turn effect.
    // not modelled: `done` of ESCAPED at a billion turns (allmain.c:253-256,
    // M8); the Amulet's `makewish` when first picked up (allmain.c:446-451,
    // M8)
    // C: allmain.c moveloop_core
    pub(crate) fn after_hero_turns(&mut self, umoved: bool, events: &mut Vec<GameEvent>) {
        self.marks.hero_seq += 1; // moves*8 + n for n == 1..7
        self.encumber_msg(events);
        if self.scheduler.turn >= self.moveloop.seer_turn {
            let sees = self.hero_has_amulet() || self.clairvoyant();
            let blocked = self.uprop(Prop::Clairvoyant).blocked != 0;
            if sees && !self.in_endgame() && !blocked {
                self.do_vicinity_map(None, events);
            }
            self.moveloop.seer_turn = self.scheduler.turn + self.rn1(31, 15) as u64;
        }
        if self.plight.utrap != 0 && self.plight.utraptype == UTrapType::Lava {
            self.sink_into_lava(umoved, events);
        } else if !umoved {
            // when she escapes from lava, she can't just stay there
            self.pooleffects(false, events);
        }
        if self.hero_gone() {
            return;
        }
        self.see_nearby_monsters(); // allmain.c:436
        if self.redoes_monsters() || self.any_visible_region() {
            self.see_monsters(events); // allmain.c:457, 467
        }
        if self.vision.full_recalc {
            self.vision_recalc(); // allmain.c:470
        }
        self.m_everyturn_effect(self.player_id, events); // allmain.c:481
    }

    /// C `regen_hp`: below full HP, unless the hero moved while Stressed or
    /// worse and cannot regenerate (C `U_CAN_REGEN`: Regeneration, or
    /// Sleepy while asleep), `ulevel + Con > rn2(100)` heals one point,
    /// one more with `U_CAN_REGEN` and one more again asleep while Sleepy.
    /// The form of a polymorphed hero: [`Self::regen_form`].
    // C: allmain.c regen_hp
    pub(crate) fn regen_hp(&mut self, wtcap: Cap, moved: bool, events: &mut Vec<GameEvent>) {
        let encumbrance_ok = wtcap < Cap::Stressed || !moved;
        let can_regen = self.u_can_regen();
        if self.hero.upolyd() {
            return self.regen_form(can_regen, encumbrance_ok, events);
        }
        let Some(hero) = self.arena.actors.get(self.player_id) else {
            return;
        };
        if hero.is_dead || hero.hp == 0 || hero.hp >= hero.max_hp {
            return;
        }
        let heal = if encumbrance_ok || can_regen {
            let (level, con) = (hero.level, self.acurr(Attr::Con));
            let mut heal = crate::turns::natural_hp_heal(level, con, |bound| self.rn2(bound));
            heal += u32::from(can_regen);
            heal += u32::from(self.sleepy() && self.moveloop.usleep != 0);
            heal
        } else {
            0
        };
        if heal == 0 {
            return;
        }
        self.heal_a_turn(heal, events);
    }

    /// `regen_hp` of a form: one point each turn she can regenerate, else
    /// every 20 turns; an eel out of water loses one, more slowly the fewer
    /// it has.
    // C: part of allmain.c regen_hp
    fn regen_form(&mut self, can_regen: bool, encumbrance_ok: bool, events: &mut Vec<GameEvent>) {
        let (hp, max_hp) = {
            let hero = &self.arena.actors[self.player_id];
            (hero.hp, hero.max_hp)
        };
        let eel = self.youmonst_data().is_some_and(|d| d.glyph == ';');
        if hp < 1 {
            self.rehumanize(events); // shouldn't happen...
        } else if eel
            && !self.is_pool(self.hero_coord())
            && !self.is_waterlevel()
            && !self.breathless()
        {
            if hp > 1
                && !self.h_or_e(Prop::Regeneration)
                && self.rn2(hp) > self.rn2(8)
                && (!self.half_physical_damage() || self.scheduler.turn % 2 == 0)
            {
                self.arena.actors[self.player_id].hp -= 1;
            }
        } else if hp < max_hp && (can_regen || (encumbrance_ok && self.scheduler.turn % 20 == 0)) {
            self.heal_a_turn(1, events);
        }
    }

    /// The end of `regen_hp`: `heal` points, and the count stops at full health.
    // C: part of allmain.c regen_hp
    fn heal_a_turn(&mut self, heal: u32, events: &mut Vec<GameEvent>) {
        let hero = &mut self.arena.actors[self.player_id];
        hero.hp = (hero.hp + heal).min(hero.max_hp);
        if hero.hp == hero.max_hp {
            self.interrupt_multi(Messages::full_health(self.locale), events);
        }
    }

    /// C `regen_pw`: below full Pw, with Energy_regeneration or, not
    /// Stressed or worse, every `(MAXULEV + 8 - ulevel) * (Wizard ? 3 : 4) /
    /// 6` turns, the hero gains `rn1((Wis + Int) / 15 + 1, 1)`, the bound two
    /// more with magical breathing from a worn item.
    // C: allmain.c regen_pw
    fn regen_pw(&mut self, wtcap: Cap, events: &mut Vec<GameEvent>) {
        let level = self.arena.actors.get(self.player_id).map_or(1, |p| p.level);
        let wizard = self.role_is(RoleId::Wizard);
        let period = u64::from((MAXULEV + 8 - level.min(MAXULEV)) * if wizard { 3 } else { 4 } / 6);
        let due = wtcap < Cap::Stressed && self.scheduler.turn % period == 0;
        if self.player_pw >= self.player_max_pw || !(due || self.energy_regeneration()) {
            return;
        }
        let mut upper = (self.acurr(Attr::Wis) + self.acurr(Attr::Int)) / 15 + 1;
        // C EMagical_breathing: the extrinsic word only.
        if self.uprop(Prop::MagicalBreathing).extrinsic != 0 {
            upper += 2;
        }
        let gain = self.rn1(upper.max(1) as u32, 1) as u32;
        self.player_pw = (self.player_pw + gain).min(self.player_max_pw);
        if self.player_pw == self.player_max_pw {
            self.interrupt_multi(Messages::full_of_energy(self.locale), events);
        }
    }

    /// C `overexertion()`: combat increases metabolism; heavily loaded, it
    /// costs a hit point two turns in three. Whether she fainted (C
    /// `multi < 0`).
    // C: hack.c overexertion
    pub(crate) fn overexertion(&mut self, events: &mut Vec<GameEvent>) -> bool {
        self.gethungry(events);
        if self.scheduler.turn % 3 != 0 && self.hero_encumbrance() >= Cap::Strained {
            self.overexert_hp(events);
        }
        self.hero_helpless()
    }

    /// C `overexert_hp`: one hit point, or at 1 HP the hero passes out for
    /// ten turns.
    // C: hack.c overexert_hp
    fn overexert_hp(&mut self, events: &mut Vec<GameEvent>) {
        let Some(hero) = self.arena.actors.get_mut(self.player_id) else {
            return;
        };
        if hero.hp > 1 {
            hero.hp -= 1;
            return;
        }
        say(events, Messages::pass_out_from_exertion(self.locale));
        self.exercise(Attr::Con, false, events);
        self.fall_asleep(10, false, events);
    }

    /// The line the hero comes round with (C `gn.nomovemsg`), forgotten
    /// once the helplessness ends this turn.
    pub(crate) fn wake_line(&mut self) -> &'static str {
        let can_move = self.moveloop.can_move_again;
        if self.hero.afflictions.transient.helpless <= 1 {
            self.moveloop.can_move_again = false;
        }
        match self.moveloop.nomovemsg {
            Some(msg) => msg.text(self.locale),
            None if can_move => Messages::can_move_again(self.locale),
            None => "You wake up.",
        }
    }

    /// C `interrupt_multi`: a running count stops (`nomul(0)`), with `msg`.
    // C: allmain.c interrupt_multi
    fn interrupt_multi(&mut self, msg: &str, events: &mut Vec<GameEvent>) {
        if self.moveloop.multi > 0 {
            self.nomul();
            say(events, msg);
        }
    }
}

impl SimulationWorld {
    /// The bubbles of the Plane of Water and the clouds of the Plane of Air move, and a level
    /// with fumaroles puffs: at the end of a turn and as the hero arrives.
    // C: allmain.c moveloop_core; do.c goto_level
    pub(crate) fn planes_move(&mut self, events: &mut Vec<GameEvent>) {
        if self.is_waterlevel() || self.is_airlevel() {
            self.movebubbles(events);
        } else if self.level.flags.fumaroles {
            self.fumaroles(events);
        }
    }

    /// C `do_storms()`: lightning strikes from the clouds of a stormy level.
    // C: timeout.c do_storms
    fn do_storms(&mut self, events: &mut Vec<GameEvent>) {
        // no lightning if not stormy level or too often, even then
        if !self.level.flags.stormy || self.rn2(8) != 0 {
            return;
        }
        // the number of strikes is 8-log2(nstrike)
        let mut nstrike = self.rnd(64);
        while nstrike <= 64 {
            self.lightning_strikes(events);
            if self.hero_gone() {
                return;
            }
            nstrike *= 2;
        }
        if *self.level.get_tile(self.hero_coord()) == Tile::Cloud {
            // the thunder's vibrations reach a deaf hero too
            say(events, Messages::kaboom(self.locale));
            let deafness = self.rn1(20, 30);
            self.incr_itimeout(Prop::Deaf, deafness);
            if self.gods.uinvulnerable {
                return;
            }
            self.stop_occupation(events);
            self.nomul_wake(3, true);
            self.moveloop.multi_reason = Some(MultiReason::HidingFromThunderstorm);
        } else if let Some(hears) = self.you_hear() {
            say(events, &Messages::rumbling_noise(hears, self.locale));
        }
    }

    /// One strike of `do_storms`: from a cloud, if one is found, any way.
    // C: timeout.c do_storms
    fn lightning_strikes(&mut self, events: &mut Vec<GameEvent>) {
        let mut count = 0;
        let at = loop {
            let (x, y) = (self.rnd(COLNO as u32 - 1), self.rn2(ROWNO as u32));
            let at = Coord::new_unchecked(x as usize, y as usize);
            count += 1;
            if count >= 100 {
                return;
            }
            if *self.level.get_tile(at) == Tile::Cloud {
                break at;
            }
        };
        let (dx, dy) = (self.rn2(3) as i32 - 1, self.rn2(3) as i32 - 1);
        if dx == 0 && dy == 0 {
            return;
        }
        if let Some(elec) = bz_ofs_ad(DamageType::Elec) {
            self.attack.buzzer = None; // unspecified attacker
            self.buzz(bz_m_spell(elec), 8, at, dx, dy, events);
        }
    }
}
