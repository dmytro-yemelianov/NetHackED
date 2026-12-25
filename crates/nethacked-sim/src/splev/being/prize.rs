//! What `create_object` does for a name, for Medusa's statues and for a prize.

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::Prop;
use nethacked_types::ONAME_LEVEL_DEF;

use crate::events::GameEvent;
use crate::mkobj::species::Mndx;
use crate::mon_types::MmFlags;
use crate::world::SimulationWorld;

/// How often a petrified monster is tried.
const TRIES: usize = 1000;

impl SimulationWorld {
    /// C `oname(otmp, name, ONAME_LEVEL_DEF)`: the name of an artifact makes the object that
    /// artifact, if it is of its type; one that is in the game already leaves the object
    /// without a name.
    // C: do_name.c oname
    pub(super) fn oname_level_def(&mut self, otmp: ItemId, name: &str) {
        let rules = std::sync::Arc::clone(&self.ruleset);
        let otyp = self.otyp(otmp);
        // typed: C compares the artifact's name with the file's (artifact.c:363, :381)
        let called = |item| rules.item_by_id(item).is_some_and(|def| def.name == name);
        let artifact = rules
            .artifacts
            .iter()
            .find(|a| Some(a.base) == otyp && called(a.item));
        let Some(artifact) = artifact else {
            return self.oname(otmp, name);
        };
        if self.arena.items[otmp].artifact_id.is_some() {
            return;
        }
        self.register_existing_artifacts();
        let history = &mut self.arena.artiexist;
        if history.contains(&artifact.id) {
            return;
        }
        // C's oname changes neither the enchantment nor the erosion, as mk_artifact does
        let item = &mut self.arena.items[otmp];
        let kept = (item.enchantment, item.erosion);
        rules.christen_artifact(item, artifact, history);
        history.origin(&artifact.id, ONAME_LEVEL_DEF);
        (item.enchantment, item.erosion) = kept;
    }

    /// C `Is_medusa_level(&u.uz)`.
    // C: dungeon.h Is_medusa_level
    pub(super) fn on_medusa_level(&self) -> bool {
        self.at_level(self.dungeon.topology.medusa_level)
    }

    /// Medusa's statue is a petrified monster: one that does not resist stone, with what it
    /// carried.
    // C: part of create_object (sp_lev.c)
    pub(super) fn petrified_monster(&mut self, otmp: ItemId, events: &mut Vec<GameEvent>) {
        let place = self.birthplace();
        let Some(mut wastyp) = self.corpsenm(otmp) else {
            return;
        };
        for _ in 0..TRIES {
            let Some(was) = self.stone_victim(wastyp, events) else {
                wastyp = self.rndmonnum(place);
                continue;
            };
            self.set_corpsenm(otmp, Some(wastyp), place);
            for obj in self.minvent(was) {
                self.arena.items[obj].obj.owornmask = 0;
                self.obj_extract_self(obj);
                self.add_to_container(otmp, obj);
            }
            self.set_own_weight(otmp);
            self.mongone(was, events);
            return;
        }
    }

    /// A monster of the species that turns to stone; `None` when none is made or it resists.
    // C: part of create_object (sp_lev.c)
    fn stone_victim(&mut self, wastyp: Mndx, events: &mut Vec<GameEvent>) -> Option<ActorId> {
        let flags = MmFlags::NOCOUNTBIRTH | MmFlags::NOMSG;
        let was = self.makemon(Some(wastyp), None, flags, events)?;
        let to_golem = self.poly_when_stoned_ptr(self.ruleset.monsters.get(wastyp));
        if self.mon_resists_elem(was, Prop::StoneRes) || to_golem {
            self.mongone(was, events);
            return None;
        }
        self.propagate(wastyp, true, false);
        Some(was)
    }

    /// C `is_mines_prize(o) || is_soko_prize(o)` (obj.h:435): the prize of the Mines' end or of
    /// Sokoban, that the hero has not had yet.
    pub(crate) fn is_achievement_prize(&self, otmp: ItemId) -> bool {
        let oid = self.arena.items[otmp].obj.o_id;
        let prize = &self.achieveo;
        oid != 0 && (oid == prize.mines_prize_oid || oid == prize.soko_prize_oid)
    }

    /// The object is the prize of the Mines' end or of Sokoban; it merges with nothing until
    /// the hero has it.
    // C: part of create_object (sp_lev.c)
    pub(super) fn achievement_prize(&mut self, otmp: ItemId) {
        let top = &self.dungeon.topology;
        let mines = self.at_level(top.mineend_level);
        let soko = self.at_level(top.sokoend_level);
        let (oid, otyp) = (self.arena.items[otmp].obj.o_id, self.otyp(otmp));
        let prize = &mut self.achieveo;
        let slot = match (mines, soko) {
            (true, _) => (&mut prize.mines_prize_oid, &mut prize.mines_prize_otyp),
            (_, true) => (&mut prize.soko_prize_oid, &mut prize.soko_prize_otyp),
            // not modelled: impossible("create_object: unknown achievement") (interface, M8)
            _ => return,
        };
        // not modelled: impossible("multiple prizes on %s level") (interface, M8)
        if *slot.0 == 0 {
            (*slot.0, *slot.1) = (oid, otyp);
            self.arena.items[otmp].obj.nomerge = true;
        }
    }
}
