//! A pet that ate a mimic looks like something else for a while (G3; C
//! dogmove.c `quickmimic`).

use nethacked_arena::{ActorId, MApType};
use nethacked_data::monster_tables::{QuickMimicPet, QuickMimicShape, QM};
use nethacked_data::symbols::MAP_SYMS;
use nethacked_data::Prop;
use nethacked_i18n::{monnam::y_monnam, t_explain, t_monster, LeashLine, Messages};

use crate::events::GameEvent;
use crate::steed::Dismount;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `quickmimic(mon)`: while it eats, the pet takes the shape C's table
    /// has for it.
    // C: dogmove.c quickmimic
    pub fn quickmimic(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let meating = self.arena.actors[mon].mon.meating != 0;
        if self.h_or_e(Prop::ProtFromShapeChangers) || !meating {
            return;
        }
        if self.is_usteed(mon) {
            self.dismount_steed(Dismount::Poly, events);
        }
        let shape = QM[self.pick_shape(mon)].1;
        let view = self.monster_view(mon);
        let buf = y_monnam(&view, self.locale);
        let m = &self.arena.actors[mon];
        let (spotted, seeloc) = (self.canspotmon(m), self.cansee(m.coord));
        let before = (m.mon.m_ap_type, m.mon.mappearance);
        let after = match shape {
            QuickMimicShape::Monster(pm) => (MApType::Monster, u32::from(pm.0)),
            QuickMimicShape::Furniture(sym) => (MApType::Furniture, sym as u32),
            QuickMimicShape::Object(kind) => {
                (MApType::Object, u32::from(kind.obj_index().c_otyp()))
            }
        };
        let m = &mut self.arena.actors[mon].mon;
        m.pose(after.0, after.1);
        let m = &self.arena.actors[mon];
        if !(spotted || seeloc || self.canspotmon(m)) {
            return;
        }
        // The glyph on the map changes when she sees it with her eyes and does
        // not sense what it is (display.c display_monster). So C's "You sense
        // that a sink has appeared", for a square out of sight, never comes.
        let shows = seeloc && self.canseemon(m) && !self.sensemon(m) && before != after;
        let leashable = |w: &Self| match shape {
            QuickMimicShape::Monster(pm) => w
                .ruleset
                .monster_by_id(pm)
                .is_some_and(SimulationWorld::mnum_leashable),
            _ => false,
        };
        if self.arena.actors[mon].mon.mleashed && !leashable(self) {
            self.leash_says(LeashLine::GoesSlack, events);
            self.m_unleash(mon, false, events);
        }
        let what = self.shape_name(shape);
        let line = if shows {
            Messages::mimic_appears(&what, &buf, self.locale)
        } else {
            Messages::mimic_feels_like(&what, &buf, self.locale)
        };
        say(events, &line);
    }

    /// The row of C's `qm[]`: five tries for one that fits the pet, then the
    /// last, which fits all.
    // C: part of quickmimic (dogmove.c)
    fn pick_shape(&mut self, mon: ActorId) -> usize {
        let data = self.ruleset.monster_for_actor(&self.arena.actors[mon]);
        let (id, mlet) = (data.and_then(|d| d.id), data.map(|d| d.glyph));
        for _ in 0..5 {
            let idx = self.rn2(QM.len() as u32) as usize;
            let fits = match QM[idx].0 {
                QuickMimicPet::Species(pm) => id == Some(pm),
                QuickMimicPet::Class(class) => mlet == Some(class),
                QuickMimicPet::Any => true,
            };
            if fits {
                return idx;
            }
        }
        QM.len() - 1
    }

    /// C's `what`: "kitten", "sink", "tripe ration".
    // C: part of quickmimic (dogmove.c)
    fn shape_name(&self, shape: QuickMimicShape) -> String {
        match shape {
            QuickMimicShape::Furniture(sym) => t_explain(MAP_SYMS[sym].explain, self.locale),
            QuickMimicShape::Monster(pm) => {
                let data = self.ruleset.monster_by_id(pm);
                t_monster(data.map_or("", |d| &d.name), self.locale)
            }
            QuickMimicShape::Object(kind) => {
                // C: OBJ_DESCR, which a tripe ration has not, else OBJ_NAME
                self.simple_typename(kind.obj_index())
            }
        }
    }
}
