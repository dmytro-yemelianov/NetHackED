//! The hero's property effects at C's call sites (M3 S5): the regeneration
//! and hunger terms the turn loop reads, the sleepy timeout, searching,
//! teleportitis ([`tele`]), and which monsters the hero sees, senses or is
//! warned of.

use nethacked_arena::{ActorRecord, ItemId};
use nethacked_data::item_init::ItemInitProfile;
use nethacked_data::props::intrinsic::TIMEOUT;
use nethacked_data::{ItemKindId as K, Prop, WornMask};
use nethacked_i18n::Messages;
use nethacked_types::Coord;

use crate::actions::equipment::resolve_item_def;
use crate::events::GameEvent;
use crate::helpless::NoMoveMsg;
use crate::world::{say, SimulationWorld};

mod tele;

/// C `BOLT_LIM` (hack.h): the range of a telepathy item is `BOLT_LIM *
/// BOLT_LIM` per item.
const BOLT_LIM: i64 = 8;

/// C `WARNCOUNT - 1` (display.h): the highest warning level, `5`.
const MAX_WARNING: u32 = 5;

/// C `svc.context.warnlevel`, set to 1 by `moveloop_preamble`'s
/// `u_init` (allmain.c:774) and never changed.
const WARNLEVEL: u32 = 1;

/// C `mdistu(mon)`: the squared distance from the hero.
fn dist2(a: Coord, b: Coord) -> i64 {
    let (dx, dy) = (a.x as i64 - b.x as i64, a.y as i64 - b.y as i64);
    dx * dx + dy * dy
}

impl SimulationWorld {
    /// C `obj->otyp` of `id`, if it is a known kind.
    pub(crate) fn otyp(&self, id: impl Into<Option<ItemId>>) -> Option<K> {
        let item = self.arena.items.get(id.into()?)?;
        resolve_item_def(item, &self.ruleset)?.id
    }

    /// C `U_CAN_REGEN()` (allmain.c:621): Regeneration, or Sleepy while
    /// asleep.
    pub(crate) fn u_can_regen(&self) -> bool {
        self.regeneration() || (self.sleepy() && self.moveloop.usleep)
    }

    /// C `unconscious()`: helpless and asleep or coming round from a faint.
    // C: trap.c unconscious
    pub(crate) fn unconscious(&self) -> bool {
        if self.hero.afflictions.transient.helpless == 0 {
            return false;
        }
        // C "You awake" and "You are consci" are not engine lines.
        self.moveloop.usleep || self.moveloop.nomovemsg == Some(NoMoveMsg::RegainConsciousness)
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
        let charged = def.is_some_and(|d| {
            matches!(
                d.initialization,
                ItemInitProfile::Ring { charged: true, .. }
            )
        });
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

    /// C `moveloop_core`'s random changes once per turn (allmain.c:307-340):
    /// teleportitis (`Teleportation && !rn2(85)`), then a ring of
    /// polymorph's `!rn2(100)`.
    // C: allmain.c moveloop_core
    pub(crate) fn teleportitis_and_polymorph(&mut self, events: &mut Vec<GameEvent>) {
        // not modelled: u.uinvulnerable (prayer, M7)
        if self.teleportation() && self.rn2(85) == 0 {
            self.tele(events);
            // not modelled: check_leash when the hero moved (leashes, M5);
            // cmdq_clear (the agent keeps no command queue)
        }
        // not modelled: the delayed mvl_change, lycanthropy's rn2(80 - 20 *
        // night()), and on a change stop_occupation and polyself or
        // you_were unless Unchanging (M7)
        let _mvl_change = self.polymorph() && self.rn2(100) == 0;
    }

    /// C `moveloop_core`'s autosearch: a hero with Searching who is not
    /// helpless searches next to her each turn (`dosearch0(1)`).
    // C: allmain.c moveloop_core
    pub(crate) fn autosearch(&mut self, events: &mut Vec<GameEvent>) {
        // not modelled: svl.level.flags.noautosearch (special levels, M6)
        if self.searching() && !self.hero_helpless() {
            self.dosearch0(true, events);
        }
    }

    /// C `canseemon(mon)`: the hero sees the monster with her eyes; what she
    /// senses does not count. Not modelled: infravision (M6); a long worm's
    /// tail, an invisible or a hidden monster (M5).
    // C: display.h _canseemon
    pub(crate) fn canseemon(&self, mon: &ActorRecord) -> bool {
        self.compute_perception().0.contains(&mon.coord)
    }

    /// C `canspotmon(mon)`: the hero sees the monster or senses it.
    // C: display.h canspotmon
    pub(crate) fn canspotmon(&self, mon: &ActorRecord) -> bool {
        self.canseemon(mon) || self.sensemon(mon)
    }

    /// C `sensemon(mon)`: monster detection, or telepathy. Not modelled:
    /// being engulfed or underwater (M5, M6) and Warn_of_mon (M7).
    // C: display.h _sensemon
    pub(crate) fn sensemon(&self, mon: &ActorRecord) -> bool {
        self.h_or_e(Prop::DetectMonsters) || self.tp_sensemon(mon)
    }

    /// C `tp_sensemon(mon)`: a monster with a mind, sensed while blind
    /// with telepathy, or within `u.unblind_telepat_range` of a worn
    /// telepathy item.
    // C: display.h _tp_sensemon
    fn tp_sensemon(&self, mon: &ActorRecord) -> bool {
        let mindless = self
            .ruleset
            .monster_for_actor(mon)
            .is_some_and(|d| d.mindless);
        if mindless {
            return false;
        }
        let range = self.unblind_telepat_range();
        (self.blind() && self.blind_telepat())
            || (self.unblind_telepat() && dist2(mon.coord, self.hero_coord()) <= range)
    }

    /// C `u.unblind_telepat_range` (worn.c `recalc_telepat_range`):
    /// `BOLT_LIM * BOLT_LIM` per worn telepathy item, -1 with none.
    // C: worn.c recalc_telepat_range
    fn unblind_telepat_range(&self) -> i64 {
        let worn = WornMask(self.uprop(Prop::Telepat).extrinsic & !WornMask::W_ART.0);
        // not modelled: ETelepat & W_ART counting as one (artifacts, M7)
        match worn.0.count_ones() {
            0 => -1,
            n => BOLT_LIM * BOLT_LIM * i64::from(n),
        }
    }

    /// C `canspotself()`: the hero can see or sense herself, so the map
    /// shows her (display.h). Invisible without see invisible she cannot,
    /// unless blind or sensing herself.
    // C: display.h canspotself
    pub fn canspotself(&self) -> bool {
        // not modelled: u.uswallow, u.uundetected (M5, M7)
        let canseeself = self.blind() || !self.invisible();
        let senseself = self.unblind_telepat() || self.h_or_e(Prop::DetectMonsters);
        canseeself || senseself
    }

    /// C `display_warning` over the level: each hostile monster within
    /// `mdistu < 100` whose `m_lev / 4` reaches the warning level, and
    /// which the hero neither sees nor senses, shows as the digit of its
    /// warning level (`warning_of`, at most 5).
    // C: display.c display_warning, warning_of
    pub fn warnings(&self) -> Vec<(Coord, u32)> {
        if !self.warning() {
            return Vec::new();
        }
        let here = self.hero_coord();
        let (_, sensed) = self.compute_perception();
        // not modelled: a hallucinating hero's rn2_on_display_rng level and
        // Warn_of_mon's MATCH_WARN_OF_MON (artifacts, M7)
        let warned = self.arena.actors.iter().filter(|(id, m)| {
            *id != self.player_id
                && !m.is_dead
                && !m.is_peaceful
                && dist2(m.coord, here) < 100
                && m.level / 4 >= WARNLEVEL
                && !sensed.contains(id)
        });
        warned
            .map(|(_, m)| (m.coord, (m.level / 4).min(MAX_WARNING)))
            .collect()
    }
}
