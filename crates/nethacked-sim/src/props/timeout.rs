//! C `nh_timeout`'s part for the hero's properties: the dialogues before its
//! `u.uprops[]` loop, the countdown, and the expiries of levitation, speed,
//! see invisible, sleepiness, strangling and fumbling.

use nethacked_arena::ItemId;
use nethacked_core::ac::ArmorSlot;
use nethacked_core::inventory::EncumbranceTier as Cap;
use nethacked_data::props::intrinsic::{FROMOUTSIDE, I_SPECIAL, TIMEOUT};
use nethacked_data::{ItemKindId, MonsterSpeciesId, Prop};
use nethacked_i18n::Messages;
use nethacked_types::Tile;

use crate::attributes::Attr;
use crate::end::{EndHow, Killer};
use crate::events::GameEvent;
use crate::helpless::{MultiReason, NoMoveMsg};
use crate::turn_rest::TurnStage;
use crate::world::{say, SimulationWorld};

/// C `WT_NOISY_INV` (include/weight.h:20): past `-WT_NOISY_INV` of
/// `inv_weight()` a fumbling hero is noisy.
const WT_NOISY_INV: i64 = 500;

/// C `accessible(x, y)` (monmove.c): `ACCESSIBLE(typ)` and not a closed or
/// locked door (`closed_door`).
// what a raised drawbridge spans counts: of ice, lava, a moat and the floor (C's STONE) the ice
// C: monmove.c accessible, closed_door
pub(crate) fn accessible_at(tile: &Tile) -> bool {
    match tile {
        Tile::Drawbridge { open: false, .. } => tile.is_ice(),
        _ => tile.is_passable(),
    }
}

/// C `ACCESSIBLE(typ)` (rm.h:125): `typ >= DOOR`.
pub(super) fn accessible(tile: &Tile) -> bool {
    tile.accessible()
}

impl SimulationWorld {
    /// C `nh_timeout` for the hero's properties, before `run_timers`: the
    /// stoning, sliming, strangling, sickness, levitation and sleep
    /// dialogues, then each property's timeout runs down in C's order and
    /// one that runs out takes its case. `moved` is C `u.umoved`.
    // C: timeout.c nh_timeout
    pub(crate) fn nh_timeout_props(
        &mut self,
        wtcap: Cap,
        moved: bool,
        events: &mut Vec<GameEvent>,
    ) {
        // C's luck timeout, the first thing here, is `tick_luck_decay`
        if self.gods.uinvulnerable {
            return; // things past this point could kill you
        }
        if self.stoned_left() != 0 {
            self.stoned_dialogue(events);
        }
        if self.slimed_left() != 0 {
            self.slime_dialogue(events);
        }
        if self.uprop(Prop::Vomiting).intrinsic & TIMEOUT != 0 {
            self.vomiting_dialogue(events);
        }
        if self.strangled() {
            self.choke_dialogue(events);
        }
        if self.uprop(Prop::Sick).intrinsic != 0 {
            self.sickness_dialogue(events);
        }
        if self.uprop(Prop::Levitation).intrinsic & TIMEOUT != 0 {
            self.levitation_dialogue(events);
        }
        if self.uprop(Prop::PassesWalls).intrinsic & TIMEOUT != 0 {
            self.phaze_dialogue(events);
        }
        if self.uprop(Prop::MagicalBreathing).intrinsic & TIMEOUT != 0 {
            self.region_dialogue(events);
        }
        if self.uprop(Prop::Sleepy).intrinsic & TIMEOUT != 0 {
            self.sleep_dialogue(events);
        }
        self.form_time_passes(events);
        if self.ending.game.is_some() || self.turn_stops(TurnStage::Timeouts { next: 0, wtcap }) {
            return;
        }
        self.props_time_out(0, (wtcap, moved), events);
    }

    /// `nh_timeout`'s loop over `u.uprops[]` from the property `first`, and
    /// what comes before it.
    // C: timeout.c nh_timeout
    pub(crate) fn props_time_out(
        &mut self,
        first: usize,
        (wtcap, moved): (Cap, bool),
        events: &mut Vec<GameEvent>,
    ) {
        // not modelled: was_flying for the FLYING case (timed Flying is #wizintrinsic only, M8).
        if first == 0 {
            self.plight.ucreamed = self.plight.ucreamed.saturating_sub(1);
            self.spellprot_dissipates(events);
            self.gallop_winds_down(events);
        }
        for (i, p) in Prop::ALL.into_iter().enumerate().skip(first) {
            if self.tick_prop_timeout(p) == Some(true) {
                self.prop_timed_out(p, moved, events);
                let next = i + 1;
                if self.ending.game.is_some()
                    || self.turn_stops(TurnStage::Timeouts { next, wtcap })
                {
                    return;
                }
            }
        }
    }

    /// The turns `kick_steed` set her steed galloping.
    // C: timeout.c nh_timeout
    fn gallop_winds_down(&mut self, events: &mut Vec<GameEvent>) {
        if self.hero.ugallop == 0 {
            return;
        }
        self.hero.ugallop -= 1;
        if let (0, Some(mount)) = (self.hero.ugallop, &self.hero.mount) {
            let steed = self.caster_monnam(mount.steed_id);
            say(events, &Messages::stops_galloping(&steed, self.locale));
        }
    }

    /// `nh_timeout`'s `--upp->intrinsic` of `p`: `None` when it has no
    /// timeout, else whether it ran out. This engine keeps stoning, sliming,
    /// stun, confusion, blindness and hallucination in `hero.afflictions`.
    // C: timeout.c nh_timeout
    fn tick_prop_timeout(&mut self, p: Prop) -> Option<bool> {
        if matches!(p, Prop::Stoned | Prop::Slimed) {
            let t = match p {
                Prop::Stoned => self.stoned_left(),
                _ => self.slimed_left(),
            };
            if t == 0 {
                return None;
            }
            self.set_body_timer(p, t - 1);
            return Some(t == 1);
        }
        let t = &mut self.hero.afflictions.transient;
        let timer = match p {
            Prop::Stunned => Some(&mut t.stunned),
            Prop::Confusion => Some(&mut t.confused),
            Prop::Blinded => Some(&mut t.blinded),
            Prop::Halluc => Some(&mut t.hallucinating),
            _ => None,
        };
        if let Some(t) = timer {
            if *t == 0 {
                return None;
            }
            *t -= 1;
            return Some(*t == 0);
        }
        let h = self.uprop(p).intrinsic;
        if h & TIMEOUT == 0 {
            return None;
        }
        self.hero_props.get_mut(p).intrinsic = h - 1;
        Some((h - 1) & TIMEOUT == 0)
    }

    /// The case of `nh_timeout`'s switch for `p`, whose timeout just ran out.
    // C: timeout.c nh_timeout
    fn prop_timed_out(&mut self, p: Prop, moved: bool, events: &mut Vec<GameEvent>) {
        match p {
            Prop::Confusion | Prop::Stunned | Prop::Blinded | Prop::Halluc => {
                self.sense_timed_out(p, events);
            }
            Prop::Fast => {
                if !self.very_fast() {
                    say(
                        events,
                        Messages::slow_down_timeout(self.fast(), self.locale),
                    );
                }
            }
            Prop::SeeInvis => {
                // not modelled: set_mimic_blocking, newsym (M8: the frontends
                // draw from the predicates).
                self.see_monsters(events); // make invis mons appear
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
            Prop::Stoned => self.stoned_timed_out(events),
            Prop::Slimed => self.slimed_to_death(events),
            Prop::Sick => self.sick_timed_out(events),
            Prop::WoundedLegs => {
                self.heal_legs(0, events);
                self.stop_occupation(events);
            }
            Prop::MagicalBreathing => {
                if !self.breathless() && self.region_danger() {
                    let line = match self.poison_resistance() {
                        true => Messages::you_cough_a_little(self.locale),
                        false => Messages::cough_and_spit_blood(self.locale),
                    };
                    say(events, line);
                }
            }
            Prop::Vomiting => self.make_vomiting(0, true, events),
            Prop::Glib => self.make_glib(0, events),
            Prop::Deaf => {
                self.set_itimeout(Prop::Deaf, 1); // so that make_deaf works properly
                self.make_deaf(0, true, events);
                if !self.deaf() {
                    self.stop_occupation(events);
                }
            }
            Prop::DetectMonsters => self.see_monsters(events),
            Prop::PassesWalls => self.walls_are_solid(events),
            // not modelled: FLYING, FIRE_RES, WWALKING, WARN_OF_MON and
            // PROT_FROM_SHAPE_CHANGERS (M8).
            _ => self.brief_gift_timed_out(p, events),
        }
    }

    /// `nh_timeout`'s PASSES_WALLS: she walks through walls no longer.
    // C: timeout.c nh_timeout
    fn walls_are_solid(&mut self, events: &mut Vec<GameEvent>) {
        if self.hero_passes_walls() {
            return;
        }
        let line = match self.stuck_in_wall() {
            true => Messages::hemmed_in_again(self.locale),
            false => Messages::back_to_your_self(self.hero.upolyd(), self.locale),
        };
        say(events, line);
    }

    /// `nh_timeout`'s CONFUSION, STUNNED, BLINDED and HALLUC: the timer is
    /// set back to 1 so that `make_*(0L, TRUE)` says its line, and the
    /// occupation stops when the state is gone.
    // C: timeout.c nh_timeout
    fn sense_timed_out(&mut self, p: Prop, events: &mut Vec<GameEvent>) {
        let stop = match p {
            Prop::Confusion => {
                // So make_confused works properly
                self.hero.afflictions.transient.confused = 1;
                self.make_confused(0, true, events);
                self.hero.afflictions.transient.confused == 0
            }
            Prop::Stunned => {
                self.hero.afflictions.transient.stunned = 1;
                self.make_stunned(0, true, events);
                !self.stunned()
            }
            Prop::Blinded => {
                let was_blind = self.blind();
                self.hero.afflictions.transient.blinded = 1;
                self.make_blinded(0, true, events);
                was_blind && !self.blind()
            }
            _ => {
                self.hero.afflictions.transient.hallucinating = 1;
                self.make_hallucinated(0, true, events);
                !self.hallucination()
            }
        };
        if stop {
            self.stop_occupation(events);
        }
    }

    /// C `choke_dialogue`: the strangling lines for the last five turns
    /// (`choke_texts[]`, or `choke_texts2[]` when Breathless or one time in
    /// 50), then Str is abused.
    // C: timeout.c choke_dialogue
    fn choke_dialogue(&mut self, events: &mut Vec<GameEvent>) {
        let i = self.uprop(Prop::Strangled).intrinsic & TIMEOUT;
        if i > 0 && i <= 5 {
            // not modelled: body_part(NECK) of other forms (M7); hcolor's
            // hallucinated colour on the display RNG (M8)
            if self.breathless() || self.rn2(50) == 0 {
                say(
                    events,
                    &Messages::choke_text(i, true, "neck", "blue", self.locale),
                );
            } else {
                say(
                    events,
                    &Messages::choke_text(i, false, "neck", "blue", self.locale),
                );
                self.stop_occupation(events);
            }
        }
        self.exercise(Attr::Str, false, events);
    }

    /// C `nh_timeout`'s STRANGLED case: death by strangulation; a hero
    /// saved by life saving loses the amulet.
    // C: timeout.c nh_timeout (STRANGLED)
    fn strangled_timed_out(&mut self, events: &mut Vec<GameEvent>) {
        // not modelled: u.uburied, "suffocation" (a polymorphed hero who digs herself in, M7)
        // not modelled: done_timeout's I_SPECIAL, read by the final disclosure (M8)
        events.extend(self.end_game(EndHow::Died, Killer::by("strangulation")));
        if self.ending.game.is_some() {
            return;
        }
        let Some(amul) = self.worn.uamul else { return };
        if self.otyp(amul) == Some(ItemKindId::AMULET_OF_STRANGULATION) {
            say(events, Messages::amulet_vanishes(self.locale));
            self.setnotworn_said(amul, events);
            self.arena.destroy_item(amul);
        }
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
        let pool_or_lava = tile.is_pool() || tile.is_lava();
        if !accessible(&tile) && !pool_or_lava {
            return;
        }
        if t % 2 == 1 && i > 0 && i <= 2 {
            // C levi_texts[SIZE(levi_texts) - i]
            let line = if i == 2 {
                Messages::float_slightly_lower(self.locale).to_string()
            } else {
                let danger = (pool_or_lava && !self.is_waterlevel()).then(|| self.surface(here));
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
            if noisy {
                if !self.deaf() {
                    say(events, Messages::lot_of_noise(self.locale));
                }
                self.wake_nearby(false, events);
            }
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
    pub(crate) fn inv_weight(&self) -> i64 {
        i64::from(self.hero_carried_weight()) - i64::from(self.hero_weight_capacity())
    }

    /// C `slip_or_trip`: the fumbling hero trips over the top object here,
    /// slips on ice, or stumbles. She is always on foot: riding is not
    /// modelled (M7).
    // C: timeout.c slip_or_trip
    fn slip_or_trip(&mut self, events: &mut Vec<GameEvent>) {
        let here = self.hero_coord();
        let tile = self.level.get_tile(here).clone();
        let mut otmp = self.arena.items_at_floor(here).first().copied();
        if otmp.is_some() && tile.is_pool() && !self.plight.uinwater {
            otmp = None;
        }
        if let Some(id) = otmp {
            self.trip_over(id, events);
        } else if self.uprop(Prop::Fumbling).intrinsic & FROMOUTSIDE != 0
            || (tile.is_ice() && self.rn2(3) == 0)
        {
            let slip = self.rn2(2) != 0;
            say(
                events,
                Messages::slip_on_ice(slip, tile.is_ice(), self.locale),
            );
            // not modelled: falling from a steed (!on_foot, ice_only, rn2(3); M7)
            let dex = self.acurr(Attr::Dex).max(0) as u32;
            if self.rn2(10 + dex) == 0 {
                // not modelled: a grid bug keeps its way (`NODIAG`, M7)
                let (dx, dy) = self.confdir().delta();
                let to = (here.x as isize + dx, here.y as isize + dy);
                // only if that is not back where this move started
                let u0 = self.plight.u0();
                if to != (u0.x as isize, u0.y as isize) {
                    self.hurtle(dx as i32, dy as i32, 1, false, events);
                }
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
        // "they", "them").
        let what = if item.obj.dknown || !self.blind() {
            self.doname_observe(id)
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
        let bare = self.worn_in(ArmorSlot::Boots).is_none();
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
        rocks.into_iter().find_map(|id| {
            let item = self.arena.items.get(id)?;
            let def = crate::actions::equipment::resolve_item_def(item, &self.ruleset)?;
            (def.id == Some(ItemKindId::ROCK)).then_some(item.quantity)
        })
    }

    /// C `instapetrify(str)`: unless stoning resistant, "You turn to
    /// stone..." and the game ends, killed by `killer`.
    // C: trap.c instapetrify
    pub(crate) fn instapetrify(&mut self, killer: &str, events: &mut Vec<GameEvent>) {
        if self.stone_resistance() {
            return;
        }
        if self.stone_golem_instead(events) {
            return;
        }
        say(events, Messages::petrification_death(self.locale));
        events.extend(self.end_game(EndHow::Stoning, Killer::by(killer)));
    }
}
