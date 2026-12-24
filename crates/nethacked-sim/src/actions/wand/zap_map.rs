//! What a zap does to the place that it comes to (zap.c `zap_map`,
//! `maybe_explode_trap`), and what probing shows of it.

use nethacked_arena::ItemId;
use nethacked_core::EngravingMedium;
use nethacked_data::attack_tables::EXPL_MAGICAL;
use nethacked_data::ItemKindId as K;
use nethacked_i18n::Messages;
use nethacked_types::{Coord, Tile, TrapType};

use crate::dig::is_magical_trap;
use crate::events::GameEvent;
use crate::explode::TRAP_EXPLODE;
use crate::memory::trapname;
use crate::trap::undestroyable_trap;
use crate::world::{say, SimulationWorld};

use super::BridgeMagic;

impl SimulationWorld {
    /// C `zap_map(x, y, obj)`: before it hits monsters and objects, a wand or
    /// a spell without 'elemental' damage works on the square; `dz` is C's
    /// `u.dz`. C does not come back from the hero's death.
    // C: zap.c zap_map
    pub(super) fn zap_map(&mut self, at: Coord, obj: ItemId, dz: i32, events: &mut Vec<GameEvent>) {
        let mut learn_it = false;
        if self.trap_at(at).is_some() {
            self.maybe_explode_trap(at, obj, &mut learn_it, events);
        }
        if self.ending.game.is_some() {
            return;
        }
        if dz > 0 {
            self.zap_engraving(at, obj, events);
        } else if dz == 0 {
            // zap_updown() handles up and down
            let magic = self.otyp(obj).and_then(BridgeMagic::of);
            learn_it |= magic.is_some_and(|m| self.zap_map_bridge(at, m, events));
        }
        if self.ending.game.is_some() {
            return;
        }
        if self.otyp(obj) == Some(K::WAN_PROBING) {
            self.probe_square(at, dz, &mut learn_it, events);
        }
        if learn_it {
            self.learnwand(obj);
        }
    }

    /// C `maybe_explode_trap(ttmp, otmp, learn_it)`: cancellation that hits
    /// the magical trap at `at` makes it explode.
    // not modelled: shieldeff (M8)
    // C: zap.c maybe_explode_trap
    pub(crate) fn maybe_explode_trap(
        &mut self,
        at: Coord,
        otmp: ItemId,
        learn_it: &mut bool,
        events: &mut Vec<GameEvent>,
    ) {
        let cancels = matches!(
            self.otyp(otmp),
            Some(K::WAN_CANCELLATION | K::SPE_CANCELLATION)
        );
        let Some(ttyp) = self.trap_at(at).filter(|_| cancels) else {
            return;
        };
        let seeit = self.cansee(at);
        if undestroyable_trap(ttyp) {
            if seeit {
                self.seetrap(at);
                *learn_it = true;
            }
        } else if is_magical_trap(ttyp) {
            // note: this explosion mustn't destroy otmp
            let dam = 20 + self.d(3, 6) as i32;
            let kind = -i32::from(K::WAN_CANCELLATION.obj_index().c_otyp());
            self.explode(at, kind, dam, TRAP_EXPLODE, EXPL_MAGICAL, events);
            self.deltrap(at, events);
            *learn_it |= seeit;
        }
    }

    /// `zap_map` down at an engraving; none of this discloses the wand.
    // C: part of zap.c zap_map
    fn zap_engraving(&mut self, at: Coord, obj: ItemId, events: &mut Vec<GameEvent>) {
        let medium = self.level.engravings.get(&at).map(|e| e.medium);
        let Some(medium) = medium.filter(|m| *m != EngravingMedium::Headstone) else {
            return;
        };
        match self.otyp(obj) {
            Some(K::WAN_POLYMORPH | K::SPE_POLYMORPH) => {
                self.del_engr(at, events);
                let (text, pristine) = self.random_engraving();
                let moves = self.scheduler.turn as i64;
                self.make_engr_at(at, &text, pristine, moves, 0);
            }
            Some(K::WAN_CANCELLATION | K::SPE_CANCELLATION | K::WAN_MAKE_INVISIBLE) => {
                self.del_engr(at, events)
            }
            Some(K::WAN_TELEPORTATION | K::SPE_TELEPORT_AWAY) => {
                self.rloc_engr(at, events);
            }
            // only affects things in stone
            Some(K::SPE_STONE_TO_FLESH) if medium == EngravingMedium::Carved => {
                let line = Messages::floor_smoother(self.hallucination(), self.locale);
                say(events, line);
                self.wear_engraving(at, events);
            }
            Some(K::WAN_STRIKING | K::SPE_FORCE_BOLT) => self.wear_engraving(at, events),
            _ => {}
        }
    }

    fn wear_engraving(&mut self, at: Coord, events: &mut Vec<GameEvent>) {
        let cnt = self.d(2, 4);
        events.extend(self.wipe_engr_at(at, cnt, true));
    }

    /// `zap_map` at the drawbridge that `at` is a part of: true if the hero
    /// learns the wand by it.
    // C: part of zap.c zap_map
    pub(crate) fn zap_map_bridge(
        &mut self,
        at: Coord,
        magic: BridgeMagic,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let Some(span) = self.find_drawbridge(at) else {
            return false;
        };
        let seen = self.cansee(span) || self.cansee(at);
        match magic {
            // the "closed door" of a raised drawbridge
            BridgeMagic::Opening if self.is_db_wall(at) => {
                self.open_drawbridge(span, events);
                seen
            }
            BridgeMagic::Opening => false,
            BridgeMagic::Locking => {
                let lowered = self.is_lowered_span(span);
                self.close_drawbridge(span, events);
                seen && lowered
            }
            // not the spot in front of a raised bridge: either the span of a
            // lowered one or the portcullis
            BridgeMagic::Striking if self.is_raised_span(at) => false,
            BridgeMagic::Striking => {
                self.destroy_drawbridge(span, events);
                true
            }
        }
    }

    /// C `levl[x][y].typ == DRAWBRIDGE_DOWN`.
    pub(super) fn is_lowered_span(&self, at: Coord) -> bool {
        matches!(self.level.get_tile(at), Tile::Drawbridge { open: true, .. })
    }

    /// C `levl[x][y].typ == DRAWBRIDGE_UP`.
    pub(crate) fn is_raised_span(&self, at: Coord) -> bool {
        matches!(
            self.level.get_tile(at),
            Tile::Drawbridge { open: false, .. }
        )
    }

    /// `zap_map` of probing, up, down or lateral.
    // not modelled: force_decor, the words for ice and furniture under her
    // (display, M8)
    // C: part of zap.c zap_map
    fn probe_square(
        &mut self,
        at: Coord,
        dz: i32,
        learn_it: &mut bool,
        events: &mut Vec<GameEvent>,
    ) {
        let shown = |w: &Self| {
            (
                w.level
                    .last_seen
                    .get(&at)
                    .and_then(|s| s.ground)
                    .map(|g| g.sym),
                w.glyph_at(at),
            )
        };
        let before = shown(self);
        self.show_map_spot(at, false, events);
        *learn_it |= shown(self) != before;
        let loc = self.locale;
        match self.surface_at(at) {
            // a secret door is converted into a regular door
            Tile::SecretDoor { .. } => {
                self.cvt_sdoor_to_door(at);
                self.recalc_block_point(at);
                if self.cansee(at) {
                    say(events, Messages::probing_reveals_door(loc));
                    *learn_it = true;
                } else if self.is_rogue_level() {
                    self.draft_message(false, events); // open doorway
                }
            }
            Tile::SecretCorr => {
                self.level.set_tile(at, Tile::Corr);
                self.unblock_point(at);
                say(events, Messages::probing_exposes_corridor(loc));
                *learn_it = true;
            }
            tile if dz > 0 && (tile.is_ice() || tile.is_furniture()) => *learn_it = true,
            _ => {}
        }
        self.probe_trap(at, learn_it, events);
    }

    /// `zap_map` of probing: the trap that she did not know of.
    // C: part of zap.c zap_map
    fn probe_trap(&mut self, at: Coord, learn_it: &mut bool, events: &mut Vec<GameEvent>) {
        let Some(ttyp) = self.trap_at(at) else {
            return;
        };
        let already = self.level.traps.get(&at).is_some_and(|t| t.tseen);
        self.seetrap(at);
        let hallu = self.hallucination();
        if already && !hallu {
            return;
        }
        // not modelled: a hallucinated trap name (halu_trapnames, M8)
        let use_the = match hallu {
            false => ttyp == TrapType::VibratingSquare && self.invocation_lev(),
            true => self.rn2(4) == 0,
        };
        let line = Messages::probing_finds_trap(trapname(ttyp), use_the, self.locale);
        say(events, &line);
        *learn_it = !hallu;
    }
}
