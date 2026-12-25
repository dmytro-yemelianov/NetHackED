//! The hero's property effects at C's call sites (M3 S5): the regeneration
//! and hunger terms the turn loop reads, the sleepy timeout, searching,
//! teleportitis ([`tele`]), and which monsters the hero sees, senses or is
//! warned of.

use nethacked_arena::{ActorRecord, ItemId};
use nethacked_data::props::intrinsic::TIMEOUT;
use nethacked_data::{objclass_of, ItemKindId as K, Prop, WornMask};
use nethacked_i18n::Messages;
use nethacked_types::{Coord, BOLT_LIM};

use crate::actions::equipment::resolve_item_def;
use crate::events::GameEvent;
use crate::helpless::NoMoveMsg;
use crate::moveloop::FormChange;
use crate::polyself::POLY_NOFLAGS;
use crate::turn_rest::TurnStage;
use crate::world::{say, SimulationWorld};

mod tele;

/// C `WARNCOUNT - 1` (display.h): the highest warning level, `5`.
const MAX_WARNING: u32 = 5;

/// C `svc.context.warnlevel`, set to 1 by `moveloop_preamble`'s
/// `u_init` (allmain.c:774) and never changed.
const WARNLEVEL: u32 = 1;

/// C `mdistu(mon)`: the squared distance from the hero.
pub(crate) fn dist2(a: Coord, b: Coord) -> i64 {
    let (dx, dy) = (a.x as i64 - b.x as i64, a.y as i64 - b.y as i64);
    dx * dx + dy * dy
}

impl SimulationWorld {
    /// C `obj->otyp` of `id`, if it is a known kind.
    pub fn otyp(&self, id: impl Into<Option<ItemId>>) -> Option<K> {
        self.otyp_of(self.arena.items.get(id.into()?)?)
    }

    /// C `obj->otyp` of a record at hand.
    pub fn otyp_of(&self, item: &nethacked_arena::ItemRecord) -> Option<K> {
        resolve_item_def(item, &self.ruleset)?.id
    }

    /// C `U_CAN_REGEN()` (allmain.c:621): Regeneration, or Sleepy while
    /// asleep.
    pub(crate) fn u_can_regen(&self) -> bool {
        self.regeneration() || (self.sleepy() && self.moveloop.usleep != 0)
    }

    /// C `unconscious()`: helpless and asleep or coming round from a faint.
    // C: trap.c unconscious
    pub(crate) fn unconscious(&self) -> bool {
        if self.hero.afflictions.transient.helpless == 0 {
            return false;
        }
        let coming_to = matches!(
            self.moveloop.nomovemsg,
            Some(
                NoMoveMsg::RegainConsciousness
                    | NoMoveMsg::AwakeWithHeadache
                    | NoMoveMsg::ConsciousAgain
            )
        );
        self.moveloop.usleep != 0 || coming_to
    }

    /// C `gethungry`'s even `accessorytime` cases (eat.c:3223-3272): 0 a
    /// slow digestion that no ring gives, 4 the left ring, 8 the amulet, 12
    /// the right ring, 16 carrying the Amulet.
    // C: eat.c gethungry
    pub(crate) fn accessory_hunger(&self, accessorytime: u32) -> bool {
        let (uleft, uright) = (self.worn.uleft, self.worn.uright);
        match accessorytime {
            0 => {
                let sd = Some(K::RIN_SLOW_DIGESTION);
                self.slow_digestion() && self.otyp(uright) != sd && self.otyp(uleft) != sd
            }
            4 => uleft.is_some_and(|id| self.ring_costs(id, WornMask::W_RINGL)),
            8 => {
                self.worn.uamul.is_some()
                    && self.otyp(self.worn.uamul) != Some(K::FAKE_AMULET_OF_YENDOR)
            }
            12 => uright.is_some_and(|id| self.ring_costs(id, WornMask::W_RINGR)),
            16 => self.hero_has_amulet(),
            _ => false,
        }
    }

    /// Whether the ring `id` worn in `hand` costs its point (eat.c:3238 and
    /// 3261): not a meat ring, and charged to a non-zero `spe`, not
    /// charged at all, or a +0 ring of protection that is the only source of
    /// protection (the left one also when the other is a +0 one too).
    // C: eat.c gethungry
    fn ring_costs(&self, id: ItemId, hand: WornMask) -> bool {
        let Some(item) = self.arena.items.get(id) else {
            return false;
        };
        let def = resolve_item_def(item, &self.ruleset);
        let otyp = def.and_then(|d| d.id);
        let charged = otyp.is_some_and(|o| objclass_of(o).charged);
        if otyp == Some(K::MEAT_RING) {
            return false;
        }
        if item.enchantment != 0 || !charged {
            return true;
        }
        if otyp != Some(K::RIN_PROTECTION) {
            return false;
        }
        let others = self.uprop(Prop::Protection).extrinsic & !hand.0;
        let right = self.worn.uright;
        let plus0_right = self.otyp(right) == Some(K::RIN_PROTECTION)
            && right
                .and_then(|r| self.arena.items.get(r))
                .is_some_and(|r| r.enchantment == 0);
        others == 0 || (hand == WornMask::W_RINGL && others == WornMask::W_RINGR.0 && plus0_right)
    }

    /// C `sleep_dialogue`: "You yawn." four turns before sleepiness strikes.
    // C: timeout.c sleep_dialogue
    pub(super) fn sleep_dialogue(&mut self, events: &mut Vec<GameEvent>) {
        let i = self.uprop(Prop::Sleepy).intrinsic & TIMEOUT;
        if i == 4 {
            say(events, Messages::you_yawn(self.locale));
        }
    }

    /// C `nh_timeout`'s SLEEPY case: an unconscious or sleep resistant hero
    /// stays awake another `rnd(100)` turns; a Sleepy one falls asleep for
    /// `rnd(20)` turns and the next nap is that and `rnd(100)` away.
    // C: timeout.c nh_timeout (SLEEPY)
    pub(super) fn sleepy_timed_out(&mut self, events: &mut Vec<GameEvent>) {
        if self.unconscious() || self.sleep_resistance() {
            let n = self.rnd(100) as i32;
            self.incr_itimeout(Prop::Sleepy, n);
        } else if self.sleepy() {
            say(events, Messages::you_fall_asleep(self.locale));
            let sleeptime = self.rnd(20);
            self.fall_asleep(sleeptime, true, events);
            let n = sleeptime + self.rnd(100);
            self.incr_itimeout(Prop::Sleepy, n as i32);
        }
    }

    /// C `moveloop_core`'s teleportitis once per turn (allmain.c:307-314):
    /// `Teleportation && !rn2(85)`. Whether the turn stops in its question.
    // C: allmain.c moveloop_core
    pub(crate) fn teleportitis(&mut self, events: &mut Vec<GameEvent>) -> bool {
        if self.gods.uinvulnerable || !self.teleportation() || self.rn2(85) != 0 {
            return false;
        }
        let from = self.hero_coord();
        self.tele(events);
        if self.turn_stops(TurnStage::Teleported { from }) {
            return true;
        }
        self.teleported_from(from, events);
        false
    }

    // C: part of allmain.c moveloop_core
    pub(crate) fn teleported_from(&mut self, from: Coord, events: &mut Vec<GameEvent>) {
        if self.hero_coord() != from {
            if !self.next_to_u(events) {
                self.check_leash(from, events);
            }
            self.moveloop.canned_rub = None; // cmdq_clear
        }
    }

    /// The change of polymorphitis or of lycanthropy, C's static
    /// `mvl_change`: it waits until a helpless hero can act.
    // C: part of allmain.c moveloop_core
    pub(crate) fn change_form(&mut self, events: &mut Vec<GameEvent>) {
        if self.gods.uinvulnerable {
            return;
        }
        let were = self.plight.ulycn.is_some();
        // delayed change may not be valid anymore
        self.moveloop.mvl_change = match self.moveloop.mvl_change {
            Some(FormChange::Polymorph) if !self.polymorph() => None,
            Some(FormChange::Were) if !were => None,
            waiting => waiting,
        };
        if self.polymorph() && self.rn2(100) == 0 {
            self.moveloop.mvl_change = Some(FormChange::Polymorph);
        } else if were && !self.hero.upolyd() && self.rn2(80 - 20 * u32::from(self.night())) == 0 {
            self.moveloop.mvl_change = Some(FormChange::Were);
        }
        if self.unchanging() || self.hero_helpless() {
            return;
        }
        let Some(change) = self.moveloop.mvl_change.take() else {
            return;
        };
        self.stop_occupation(events);
        match change {
            FormChange::Polymorph => self.polyself(POLY_NOFLAGS, events),
            FormChange::Were => self.you_were(events),
        }
    }

    /// C `moveloop_core`'s autosearch: a hero with Searching who is not
    /// helpless searches next to her each turn (`dosearch0(1)`).
    // C: allmain.c moveloop_core
    pub(crate) fn autosearch(&mut self, events: &mut Vec<GameEvent>) {
        if self.searching() && !self.level.flags.noautosearch && !self.hero_helpless() {
            self.dosearch0(true, events);
        }
    }

    /// C `u.unblind_telepat_range` (worn.c `recalc_telepat_range`):
    /// `BOLT_LIM * BOLT_LIM` per worn telepathy item, -1 with none.
    // C: worn.c recalc_telepat_range
    pub(crate) fn unblind_telepat_range(&self) -> i64 {
        let worn = WornMask(self.uprop(Prop::Telepat).extrinsic & !WornMask::W_ART.0);
        // count all artifacts with SPFX_ESP as one
        let carried = self.uprop(Prop::Telepat).extrinsic & WornMask::W_ART.0 != 0;
        match worn.0.count_ones() + u32::from(carried) {
            0 => -1,
            n => i64::from(BOLT_LIM * BOLT_LIM) * i64::from(n),
        }
    }

    /// C `canspotself()`: the hero can see or sense herself, so the map
    /// shows her (display.h). Hidden, or invisible without see invisible, she cannot,
    /// unless blind or sensing herself.
    // C: display.h canspotself
    pub fn canspotself(&self) -> bool {
        let canseeself =
            self.blind() || self.plight.uswallow || (!self.invisible() && !self.plight.uundetected);
        let senseself = self.unblind_telepat() || self.h_or_e(Prop::DetectMonsters);
        canseeself || senseself
    }

    /// C `display_warning` over the level: each monster of
    /// `Self::mon_warning` which the hero neither sees nor senses shows as
    /// the digit of its warning level (`Self::warning_of`).
    // C: display.c display_warning
    pub fn warnings(&self) -> Vec<(Coord, u32)> {
        if !self.warning() {
            return Vec::new();
        }
        let (_, sensed) = self.compute_perception();
        // not modelled: a hallucinating hero's rn2_on_display_rng level (M8)
        let warned = self.arena.actors.iter().filter(|(id, m)| {
            *id != self.player_id
                && !m.is_dead
                && !crate::mtravel::is_migrating(m)
                && self.mon_warning(m)
                && !sensed.contains(id)
        });
        warned.map(|(_, m)| (m.coord, self.warning_of(m))).collect()
    }

    /// C `mon_warning(mon)` (display.h): with Warning, a hostile monster
    /// within `mdistu < 100` whose `m_lev / 4` reaches the warning level.
    // C: display.h _mon_warning
    pub(crate) fn mon_warning(&self, m: &ActorRecord) -> bool {
        self.warning()
            && !m.is_peaceful
            && dist2(m.coord, self.hero_coord()) < 100
            && m.level / 4 >= WARNLEVEL
    }

    /// C `warning_of(mon)`: its warning level, at most 5; 0 without
    /// [`Self::mon_warning`].
    // C: display.c warning_of
    pub(crate) fn warning_of(&self, m: &ActorRecord) -> u32 {
        match self.mon_warning(m) {
            true => (m.level / 4).min(MAX_WARNING),
            false => 0,
        }
    }
}
