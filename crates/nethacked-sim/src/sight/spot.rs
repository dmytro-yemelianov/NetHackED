//! Which monsters the hero sees, senses and spots (display.h), and how
//! (vision.c `howmonseen`).

use nethacked_arena::ActorRecord;
use nethacked_data::mondata;

use super::Vision;
use crate::props::effects::dist2;
use crate::world::SimulationWorld;

/// C `MONSEEN_NORMAL` (vision.h): normal vision.
pub const MONSEEN_NORMAL: u32 = 0x0001;
/// C `MONSEEN_SEEINVIS` (vision.h): seeing invisible.
pub const MONSEEN_SEEINVIS: u32 = 0x0002;
/// C `MONSEEN_INFRAVIS` (vision.h): via infravision.
pub const MONSEEN_INFRAVIS: u32 = 0x0004;
/// C `MONSEEN_TELEPAT` (vision.h): via telepathy.
pub const MONSEEN_TELEPAT: u32 = 0x0008;
/// C `MONSEEN_XRAYVIS` (vision.h): via Xray vision.
pub const MONSEEN_XRAYVIS: u32 = 0x0010;
/// C `MONSEEN_DETECT` (vision.h): via extended monster detection.
pub const MONSEEN_DETECT: u32 = 0x0020;
/// C `MONSEEN_WARNMON` (vision.h:71): by a warning of its kind.
pub const MONSEEN_WARNMON: u32 = 0x0040;

impl SimulationWorld {
    /// C `sticks(youmonst.data)`: the hero in her form holds what is stuck to her.
    pub fn hero_sticks(&self) -> bool {
        self.youmonst_data().is_some_and(crate::mdeath::sticks)
    }

    /// C `canseemon(mon)`: the hero sees the monster with her eyes; what she
    /// senses does not count. As in C it does not look at a disguise: it is
    /// true for a mimic in sight, and a caller tests `m_ap_type` itself.
    // C: display.h _canseemon
    pub fn canseemon(&self, mon: &ActorRecord) -> bool {
        self.mon_visible(mon) && self.seen_in(&self.view(), mon)
    }

    /// [`Self::canseemon`] in a given view.
    // C: display.h _canseemon
    pub(super) fn seen_in(&self, view: &Vision, mon: &ActorRecord) -> bool {
        let seen = if mon.mon.wormno != 0 {
            self.worm_known_in(view, mon)
        } else {
            view.cansee.contains(mon.coord) || self.see_with_infrared(view, mon)
        };
        seen && self.mon_visible(mon)
    }

    /// C `worm_known(mon)` in a given view: a square of the worm, its head's
    /// (C's segment under the head) or its tail's, is seen.
    // C: worm.c worm_known
    fn worm_known_in(&self, view: &Vision, mon: &ActorRecord) -> bool {
        let tail = self.worms.segments[usize::from(mon.mon.wormno)]
            .iter()
            .skip(1);
        let mut segs = std::iter::once(&mon.coord).chain(tail);
        segs.any(|&c| c.x != 0 && view.cansee.contains(c))
    }

    /// C `mon_visible(mon)`: in a place the hero sees the monster would be
    /// seen: it is not invisible to her and not hiding.
    // C: display.h _mon_visible
    pub(crate) fn mon_visible(&self, mon: &ActorRecord) -> bool {
        (!mon.mon.minvis || self.see_invisible()) && !mon.mon.mundetected
    }

    /// C `see_with_infrared(mon)`: a warm monster in the dark. The caller asks
    /// whether it is invisible.
    // C: display.h _see_with_infrared
    fn see_with_infrared(&self, view: &Vision, mon: &ActorRecord) -> bool {
        let is_warm = || {
            let def = self.ruleset.monster_for_actor(mon);
            def.is_some_and(mondata::infravisible)
        };
        !self.blind() && self.infravision() && view.couldsee.contains(mon.coord) && is_warm()
    }

    /// C `canspotmon(mon)`: the hero sees the monster or senses it.
    // C: display.h canspotmon
    pub(crate) fn canspotmon(&self, mon: &ActorRecord) -> bool {
        self.canseemon(mon) || self.sensemon(mon)
    }

    /// C `sensemon(mon)`: monster detection, or telepathy. Neither asks
    /// whether the monster is invisible, hiding or disguised. An engulfed
    /// hero senses the engulfer only. Under water she
    /// senses what swims next to her.
    // C: display.h _sensemon
    pub(crate) fn sensemon(&self, mon: &ActorRecord) -> bool {
        (!self.plight.uswallow || self.is_stuck_to(mon))
            && (!self.plight.uinwater
                || (dist2(mon.coord, self.hero_coord()) <= 2 && self.is_pool(mon.coord)))
            && (self.detect_monsters() || self.tp_sensemon(mon) || self.match_warn_of_mon(mon))
    }

    /// C `mon == u.ustuck`: `mon` holds or has engulfed the hero, or she
    /// holds it.
    pub(crate) fn is_stuck_to(&self, mon: &ActorRecord) -> bool {
        let stuck = self.plight.ustuck.and_then(|id| self.arena.actors.get(id));
        stuck.is_some_and(|stuck| stuck.mon.birth == mon.mon.birth)
    }

    /// C `tp_sensemon(mon)`: a monster with a mind, sensed while blind
    /// with telepathy, or within `u.unblind_telepat_range` of a worn
    /// telepathy item.
    // C: display.h _tp_sensemon
    pub(crate) fn tp_sensemon(&self, mon: &ActorRecord) -> bool {
        let senses = (self.blind() && self.blind_telepat())
            || (self.unblind_telepat()
                && dist2(mon.coord, self.hero_coord()) <= self.unblind_telepat_range());
        senses && {
            let def = self.ruleset.monster_for_actor(mon);
            !def.is_some_and(mondata::mindless)
        }
    }

    /// C `howmonseen(mon)` (vision.c): the ways the hero perceives the monster,
    /// as `MONSEEN_*` bits.
    // C: vision.c howmonseen
    pub fn howmonseen(&self, mon: &ActorRecord) -> u32 {
        let view = self.view();
        let useemon = self.seen_in(&view, mon);
        let minvis = mon.mon.minvis;
        let xray = i64::from(self.plight.xray_range.max(0)).pow(2);
        let near = dist2(mon.coord, self.hero_coord()) <= xray;
        let in_view = if mon.mon.wormno != 0 {
            self.worm_known_in(&view, mon)
        } else {
            view.cansee.contains(mon.coord) && view.couldsee.contains(mon.coord)
        };
        let ways = [
            (in_view && self.mon_visible(mon) && !minvis, MONSEEN_NORMAL),
            (useemon && minvis, MONSEEN_SEEINVIS),
            (
                (!minvis || self.see_invisible()) && self.see_with_infrared(&view, mon),
                MONSEEN_INFRAVIS,
            ),
            (self.tp_sensemon(mon), MONSEEN_TELEPAT),
            (useemon && xray > 0 && near, MONSEEN_XRAYVIS),
            (self.detect_monsters(), MONSEEN_DETECT),
            (self.match_warn_of_mon(mon), MONSEEN_WARNMON),
        ];
        ways.iter()
            .filter(|(seen, _)| *seen)
            .fold(0, |bits, (_, bit)| bits | bit)
    }
}
