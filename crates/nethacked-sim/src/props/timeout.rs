//! C `nh_timeout`'s part for the hero's properties: the dialogues before its
//! `u.uprops[]` loop, the countdown, and the expiries of levitation, speed,
//! see invisible, sleepiness, strangling and fumbling.

use nethacked_arena::ItemId;
use nethacked_core::ac::ArmorSlot;
use nethacked_data::props::intrinsic::{FROMOUTSIDE, I_SPECIAL, TIMEOUT};
use nethacked_data::{ItemKindId, MonsterSpeciesId, Prop};
use nethacked_i18n::Messages;
use nethacked_types::Tile;

use crate::attributes::Attr;
use crate::end::{EndHow, Killer};
use crate::events::GameEvent;
use crate::helpless::{MultiReason, NoMoveMsg};
use crate::world::{say, SimulationWorld};

/// C `WT_NOISY_INV` (include/weight.h:20): past `-WT_NOISY_INV` of
/// `inv_weight()` a fumbling hero is noisy.
const WT_NOISY_INV: i64 = 500;

/// C `ACCESSIBLE(typ)` (rm.h:125): `typ >= DOOR`.
fn accessible(tile: &Tile) -> bool {
    !matches!(
        tile,
        Tile::Stone
            | Tile::Wall { .. }
            | Tile::SecretDoor { .. }
            | Tile::Moat
            | Tile::Pool { frozen: false }
            | Tile::Lava
            | Tile::Drawbridge { open: false }
    )
}

/// C `is_pool` (the engine's water: moats and unfrozen pools).
fn is_pool(tile: &Tile) -> bool {
    matches!(tile, Tile::Moat | Tile::Pool { frozen: false })
}

/// C `is_ice` (a frozen pool).
fn is_ice(tile: &Tile) -> bool {
    matches!(tile, Tile::Pool { frozen: true })
}

impl SimulationWorld {
    /// C `nh_timeout` for the hero's properties, after the afflictions'
    /// part ([`Self::tick_timeouts`]) and before `run_timers`: the
    /// strangling, levitation and sleep dialogues, then each property's
    /// timeout runs down in C's order and one that runs out takes its case.
    /// `moved` is C `u.umoved`.
    // C: timeout.c nh_timeout
    pub(crate) fn nh_timeout_props(&mut self, moved: bool, events: &mut Vec<GameEvent>) {
        // not modelled: the luck timeout (tick_luck_decay), u.uinvulnerable,
        // and the stoning, sliming, vomiting and sickness dialogues (the
        // afflictions keep them; M7).
        if self.strangled() {
            self.choke_dialogue(events);
        }
        if self.uprop(Prop::Levitation).intrinsic & TIMEOUT != 0 {
            self.levitation_dialogue(events);
        }
        // not modelled: phaze_dialogue and region_dialogue (M6).
        if self.uprop(Prop::Sleepy).intrinsic & TIMEOUT != 0 {
            self.sleep_dialogue(events);
        }
        // not modelled: u.mtimedone (M7), u.ucreamed (M5), u.usptime (the
        // spell's AC; S2 keeps uspellprot at 0), u.ugallop (M7), and
        // was_flying for the FLYING case (timed Flying is #wizintrinsic only).
        for p in Prop::ALL {
            let h = self.uprop(p).intrinsic;
            if h & TIMEOUT == 0 {
                continue;
            }
            self.hero_props.get_mut(p).intrinsic = h - 1;
            if (h - 1) & TIMEOUT == 0 {
                self.prop_timed_out(p, moved, events);
                if self.ending.game.is_some() {
                    return;
                }
            }
        }
    }

    /// The case of `nh_timeout`'s switch for `p`, whose timeout just ran out.
    // C: timeout.c nh_timeout
    fn prop_timed_out(&mut self, p: Prop, moved: bool, events: &mut Vec<GameEvent>) {
        match p {
            Prop::Fast => {
                if !self.very_fast() {
                    say(
                        events,
                        Messages::slow_down_timeout(self.fast(), self.locale),
                    );
                }
            }
            Prop::SeeInvis => {
                // not modelled: set_mimic_blocking, see_monsters, newsym (the
                // frontends draw from the predicates).
                self.stop_occupation(events);
            }
            Prop::Sleepy => self.sleepy_timed_out(events),
            Prop::Levitation => {
                if self.uprop(Prop::Flying).intrinsic & TIMEOUT == 1 {
                    self.set_itimeout(Prop::Flying, 0);
                }
                self.float_down(I_SPECIAL | TIMEOUT, 0, events);
            }
            Prop::Strangled => self.strangled_timed_out(events),
            Prop::Fumbling => self.fumbling_timed_out(moved, events),
            // not modelled: STONED, SLIMED, VOMITING, SICK, CONFUSION, STUNNED,
            // BLINDED and HALLUC (the afflictions keep those timers; M7), DEAF,
            // INVIS, WOUNDED_LEGS, FLYING, ACID_RES, STONE_RES, FIRE_RES,
            // WWALKING, DISPLACED, WARN_OF_MON, PASSES_WALLS, MAGICAL_BREATHING,
            // DETECT_MONSTERS, GLIB and PROT_FROM_SHAPE_CHANGERS (M4-M7).
            _ => {}
        }
    }

    /// C `choke_dialogue`. Stub: S4 ports the strangling lines.
    // C: timeout.c choke_dialogue
    #[allow(clippy::ptr_arg)] // the port pushes its lines
    fn choke_dialogue(&mut self, _events: &mut Vec<GameEvent>) {}

    /// C `nh_timeout`'s STRANGLED case. Stub: S4 ports the death by
    /// strangulation.
    // C: timeout.c nh_timeout (STRANGLED)
    #[allow(clippy::ptr_arg)] // the port pushes its lines
    fn strangled_timed_out(&mut self, _events: &mut Vec<GameEvent>) {}

    /// C `sleep_dialogue`. Stub: S5 ports it.
    // C: timeout.c sleep_dialogue
    #[allow(clippy::ptr_arg)] // the port pushes its lines
    fn sleep_dialogue(&mut self, _events: &mut Vec<GameEvent>) {}

    /// C `nh_timeout`'s SLEEPY case. Stub: S5 ports falling asleep.
    // C: timeout.c nh_timeout (SLEEPY)
    #[allow(clippy::ptr_arg)] // the port pushes its lines
    fn sleepy_timed_out(&mut self, _events: &mut Vec<GameEvent>) {}

    /// C `float_up`. Stub: S4 ports it with the ring and the potion.
    // C: trap.c float_up
    #[allow(dead_code, clippy::ptr_arg)]
    pub(crate) fn float_up(&mut self, _events: &mut Vec<GameEvent>) {}

    /// C `float_down(hmask, emask)`: the levitation from those sources ends
    /// and, unless the hero still levitates, she comes down. Returns C's
    /// 1 when she did. Stub until S4, which ports trap.c:4036-4177: not
    /// modelled are BLevitation and float_vs_flight, BFlying, being engulfed
    /// or held, the ball and chain, drowning and lava, the air and water
    /// levels, Sokoban's fall, steeds, the hallucinated line, the trap below
    /// and `pickup(1)`; she floats gently to the surface.
    // C: trap.c float_down
    pub(crate) fn float_down(
        &mut self,
        hmask: u32,
        emask: u32,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let w = self.hero_props.get_mut(Prop::Levitation);
        w.intrinsic &= !hmask;
        w.extrinsic &= !emask;
        if self.levitation() {
            return false;
        }
        self.nomul();
        let surface = self.surface(self.hero_coord());
        say(events, &Messages::float_gently(surface, self.locale));
        self.encumber_msg(events);
        true
    }

    /// C `levitation_dialogue`: timed levitation, not from a worn item,
    /// warns at timeouts 5 and 3 (float_down gives the last line).
    // C: timeout.c levitation_dialogue
    fn levitation_dialogue(&mut self, events: &mut Vec<GameEvent>) {
        let w = self.uprop(Prop::Levitation);
        let t = w.intrinsic & TIMEOUT;
        let i = (t - 1) / 2;
        if w.extrinsic != 0 {
            return;
        }
        let here = self.hero_coord();
        let tile = self.level.get_tile(here).clone();
        let pool_or_lava = is_pool(&tile) || tile == Tile::Lava;
        if !accessible(&tile) && !pool_or_lava {
            return;
        }
        if t % 2 == 1 && i > 0 && i <= 2 {
            // C levi_texts[SIZE(levi_texts) - i]
            let line = if i == 2 {
                Messages::float_slightly_lower(self.locale).to_string()
            } else {
                // not modelled: Is_waterlevel (M6)
                let danger = pool_or_lava.then(|| self.surface(here));
                Messages::wobble_unsteadily(danger, self.locale)
            };
            say(events, &line);
            self.stop_occupation(events);
        }
    }

    /// C `nh_timeout`'s FUMBLING case: after a move the hero trips
    /// (`slip_or_trip`) and is helpless for two turns, noisily under a
    /// heavy load; while she still fumbles the timeout is armed again.
    // C: timeout.c nh_timeout (FUMBLING)
    fn fumbling_timed_out(&mut self, moved: bool, events: &mut Vec<GameEvent>) {
        if moved && !(self.levitation() || self.flying()) {
            self.slip_or_trip(events);
            if self.ending.game.is_some() {
                return;
            }
            self.nomul_wake(2, false);
            self.moveloop.multi_reason = Some(MultiReason::Fumbling);
            self.moveloop.nomovemsg = Some(NoMoveMsg::Silent);
            let noisy = self.inv_weight() > -WT_NOISY_INV;
            if noisy && !self.deaf() {
                say(events, Messages::lot_of_noise(self.locale));
            }
            // not modelled: wake_nearby(FALSE) when noisy (sleeping monsters, M5)
        }
        // C: from outside means slippery ice; that alone does not re-arm it.
        self.clear_intrinsic(Prop::Fumbling, FROMOUTSIDE);
        if self.fumbling() {
            let n = self.rnd(20) as i32;
            self.incr_itimeout(Prop::Fumbling, n);
        }
        // not modelled: iflags.defer_decor (deferred_decor, M8)
    }

    /// C `inv_weight()`: the pack's weight less the carrying capacity.
    // C: hack.c inv_weight
    fn inv_weight(&self) -> i64 {
        i64::from(self.hero_carried_weight()) - i64::from(self.hero_weight_capacity())
    }

    /// C `slip_or_trip`: the fumbling hero trips over the top object here,
    /// slips on ice, or stumbles. She is always on foot: riding is not
    /// modelled (M7), nor is being in water (`u.uinwater`, M6).
    // C: timeout.c slip_or_trip
    fn slip_or_trip(&mut self, events: &mut Vec<GameEvent>) {
        let here = self.hero_coord();
        let tile = self.level.get_tile(here).clone();
        let mut otmp = self.arena.items_at_floor(here).last().copied();
        if otmp.is_some() && is_pool(&tile) {
            otmp = None;
        }
        if let Some(id) = otmp {
            self.trip_over(id, events);
        } else if self.uprop(Prop::Fumbling).intrinsic & FROMOUTSIDE != 0
            || (is_ice(&tile) && self.rn2(3) == 0)
        {
            let slip = self.rn2(2) != 0;
            say(
                events,
                Messages::slip_on_ice(slip, is_ice(&tile), self.locale),
            );
            // not modelled: falling from a steed (!on_foot, ice_only, rn2(3); M7)
            let dex = self.acurr(Attr::Dex).max(0) as u32;
            if self.rn2(10 + dex) == 0 {
                // C confdir(TRUE): dirs_ord[rn2(N_DIRS)]. not modelled: a
                // grid bug skips it (NODIAG, M7); hurtle(u.dx, u.dy, 1,
                // FALSE) unless back where the move began (M6).
                let _dir = self.rn2(8);
            }
        } else {
            let case = self.rn2(4);
            let halluc = self.hallucination();
            say(events, Messages::fumble_on_foot(case, halluc, self.locale));
            // not modelled: the mounted lines and dismount_steed (M7)
        }
    }

    /// C `slip_or_trip` over the object `id` on the hero's square: by name,
    /// or blind, a rock or "something"; a cockatrice corpse petrifies a hero
    /// without boots.
    // C: timeout.c slip_or_trip
    fn trip_over(&mut self, id: ItemId, events: &mut Vec<GameEvent>) {
        let Some(item) = self.arena.items.get(id).cloned() else {
            return;
        };
        // not modelled: iflags.last_msg == PLNMSG_ONE_ITEM_HERE ("it",
        // "they", "them") and otmp->dknown (M4).
        let what = if !self.blind() {
            Messages::floor_object(&item.name, item.quantity, self.locale)
        } else {
            Messages::trip_unseen(self.rocks_here(), self.locale).to_string()
        };
        if self.hallucination() {
            let line = Messages::egads_bites(&what, item.quantity == 1, self.locale);
            say(events, &line);
        } else {
            say(events, &Messages::trip_over(&what, self.locale));
        }
        let petrifies = item.is_corpse()
            && self.corpse_def(&item).is_some_and(|m| {
                m.id == Some(MonsterSpeciesId::COCKATRICE)
                    || m.id == Some(MonsterSpeciesId::CHICKATRICE)
            });
        let bare = self.equipment.worn(ArmorSlot::Boots).is_none();
        if bare && petrifies && !self.stone_resistance() {
            let name = self
                .corpse_def(&item)
                .map_or(String::new(), |m| m.name.clone());
            let killer = format!("tripping over {} corpse", nethacked_i18n::an(&name));
            self.instapetrify(&killer, events);
        }
    }

    /// The quantity of the first rock on the hero's square (C `sobj_at(ROCK,
    /// u.ux, u.uy)`), if any.
    fn rocks_here(&self) -> Option<u32> {
        let rocks = self.arena.items_at_floor(self.hero_coord());
        rocks.into_iter().rev().find_map(|id| {
            let item = self.arena.items.get(id)?;
            let def = crate::actions::equipment::resolve_item_def(item, &self.ruleset)?;
            (def.id == Some(ItemKindId::ROCK)).then_some(item.quantity)
        })
    }

    /// C `instapetrify(str)`: unless stoning resistant, "You turn to
    /// stone..." and the game ends, killed by `killer`.
    // C: trap.c instapetrify
    fn instapetrify(&mut self, killer: &str, events: &mut Vec<GameEvent>) {
        if self.stone_resistance() {
            return;
        }
        // not modelled: poly_when_stoned (polymon(PM_STONE_GOLEM), M7)
        say(events, Messages::petrification_death(self.locale));
        events.extend(self.end_game(EndHow::Stoning, Killer::by(killer)));
    }
}
