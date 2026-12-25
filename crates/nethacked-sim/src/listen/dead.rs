//! What a stethoscope tells of the corpses and the statues on a square.

use nethacked_arena::{ActorSex, ItemId};
use nethacked_data::mondata::{humanoid, is_female, is_male, is_neuter, type_is_pname};
use nethacked_data::{ItemKindId as K, MonsterDef, MonsterSize, RoleId};
use nethacked_i18n::{capitalize_first, grammar, DeadJim, Messages, StatueHealth, SteSound};
use nethacked_types::{Coord, Locale, TrapType};

use crate::events::GameEvent;
use crate::object_timers::ObjectTimerKind;
use crate::uhitm::Shown;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `its_dead(rx, ry, resp)`: whether a corpse or a statue at `at` gave
    /// a line; `res` is set where that takes time.
    // C: apply.c its_dead
    pub(super) fn its_dead(
        &mut self,
        at: Coord,
        res: &mut bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let reach = self.can_reach_floor(true);
        let pile = self.arena.items_at_floor(at);
        let tiny = |s: &Self, o: ItemId| s.dead_def(o).is_some_and(|d| d.size == MonsterSize::Tiny);
        // the uppermost of them; out of reach are corpses and tiny statues
        let found = pile.iter().position(|&o| match self.otyp(o) {
            Some(K::CORPSE) => reach,
            Some(K::STATUE) => reach || !tiny(self, o),
            _ => false,
        });
        let Some(nth) = found else {
            return false;
        };
        let is_corpse = |s: &Self, o: &ItemId| s.otyp(*o) == Some(K::CORPSE);
        if !is_corpse(self, &pile[nth]) {
            self.listen_to_statue(pile[nth], at, res, events);
            return true;
        }
        let mut corpses: Vec<ItemId> = pile[nth..].to_vec();
        corpses.retain(|o| is_corpse(self, o));
        let one = corpses.len() == 1 && self.arena.items[corpses[0]].quantity == 1;
        if self.hallucination() {
            let who = if one {
                self.jims_patient(corpses[0])
            } else {
                DeadJim::They
            };
            self.ste_hears(SteSound::Dead(who), events);
            *res = true;
            return true;
        }
        let glyph = |s: &Self, o| s.map_glyph_of(o).0;
        let shown = matches!(self.glyph_at(at), Shown::Object(o)
            if glyph(self, o) == glyph(self, corpses[0]));
        if self.blind() && !shown {
            self.map_object(at, corpses[0]);
        }
        let revives = |o: &ItemId| self.obj_has_timer(*o, ObjectTimerKind::ReviveMonster);
        let reviver = self.role_is(RoleId::Healer) && corpses.iter().any(revives);
        let here = at == self.hero_coord();
        say(
            events,
            &Messages::unfortunate_being(here, one, reviver, self.locale),
        );
        true
    }

    /// The monster of a corpse or a statue.
    fn dead_def(&self, obj: ItemId) -> Option<&MonsterDef> {
        let mndx = self.corpsenm_of(&self.arena.items[obj])?;
        Some(&self.ruleset.monsters[mndx])
    }

    /// How a hallucinated voice calls the one corpse.
    // C: part of its_dead (apply.c)
    fn jims_patient(&self, corpse: ItemId) -> DeadJim {
        let ptr = self.dead_def(corpse);
        let traits = self.arena.items[corpse].saved_monster_traits.as_ref();
        let (person, female) = match traits {
            Some(mtmp) => {
                let person = |d: &MonsterDef| {
                    !is_neuter(d) && (humanoid(d) || d.is_unique || type_is_pname(d))
                };
                let female = mtmp.actor.sex == Some(ActorSex::Female);
                (ptr.is_some_and(person), female)
            }
            None => {
                let female = ptr.is_some_and(is_female);
                (female || ptr.is_some_and(is_male), female)
            }
        };
        match (person, female) {
            (false, _) => DeadJim::It,
            (true, true) => DeadJim::She,
            (true, false) => DeadJim::He,
        }
    }

    // C: part of its_dead (apply.c)
    fn listen_to_statue(
        &mut self,
        statue: ItemId,
        at: Coord,
        res: &mut bool,
        events: &mut Vec<GameEvent>,
    ) {
        if self.hallucination() {
            self.ste_hears(SteSound::Dead(DeadJim::Statue), events);
            *res = true;
            return;
        }
        let loc = self.locale;
        let ptr = self.dead_def(statue);
        let what = if self.blind() {
            let here = at == self.hero_coord();
            Messages::felt_statue(here, ptr.is_some_and(humanoid), loc).to_string()
        } else {
            let name = self.obj_pmname_of(statue);
            let proper = ptr.is_some_and(type_is_pname);
            match loc {
                Locale::En if !proper => capitalize_first(&grammar::the(&name)),
                Locale::En => name,
                Locale::Uk => capitalize_first(&name),
            }
        };
        let how = if !self.role_is(RoleId::Healer) {
            StatueHealth::Fine
        } else if self.trap_at(at) == Some(TrapType::Statue) {
            StatueHealth::Extraordinary
        } else if self.has_contents(statue) {
            StatueHealth::Remarkable
        } else {
            StatueHealth::Fine
        };
        say(events, &Messages::statue_health(&what, how, loc));
    }
}
