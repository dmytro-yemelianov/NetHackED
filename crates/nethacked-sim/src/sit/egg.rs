//! The eggs a hero lays (sit.c `lay_an_egg`), in the form of a species that
//! does.

use nethacked_data::mondata::eggs_in_water;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_i18n::SitLine as Line;

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `egg_type_from_parent(mnum, force_ordinary)`: the species of the
    /// egg that `mnum` lays. C's `BREEDER_EGG`, one draw of `!rn2(77)` where
    /// `force_ordinary` is not given, is made by the caller: `lay_an_egg` is
    /// the only one that does not force it.
    // C: mon.c egg_type_from_parent
    pub(crate) fn egg_type_from_parent(&self, mnum: i32, force_ordinary: bool) -> i32 {
        let is = |id: M| usize::try_from(mnum).is_ok_and(|m| self.species_index(id) == Some(m));
        let index = |id: M| self.species_index(id).map_or(mnum, |m| m as i32);
        match force_ordinary {
            true if is(M::QUEEN_BEE) => index(M::KILLER_BEE),
            true if is(M::WINGED_GARGOYLE) => index(M::GARGOYLE),
            _ => mnum,
        }
    }

    /// C `lay_an_egg()`: whether it took a move.
    // C: sit.c lay_an_egg
    pub(super) fn lay_an_egg(&mut self, events: &mut Vec<GameEvent>) -> bool {
        let nutrition = self.ruleset.item_by_id(K::EGG).map_or(0, |d| d.nutrition) as i32;
        let form = self.youmonst_data().and_then(|d| d.id);
        let in_water = self.youmonst_data().is_some_and(eggs_in_water);
        let eel = matches!(form, Some(M::GIANT_EEL | M::ELECTRIC_EEL));
        let refusal = if !self.hero_female() {
            Some(match self.hallucination() {
                true => Line::MalePlatypus,
                false => Line::MalesCant,
            })
        } else if self.player_nutrition < nutrition {
            Some(Line::NoEnergy)
        } else if in_water && !(self.plight.uinwater || self.is_waterlevel()) {
            Some(Line::NotSplashTetra)
        } else {
            let upolyd = self.hero.polymorph.is_some();
            (in_water && upolyd && eel).then_some(Line::SargassoSea)
        };
        if let Some(line) = refusal {
            say(events, line.text(self.locale));
            return false;
        }
        let uegg = self.mksobj(K::EGG, false, false);
        let o = &mut self.arena.items[uegg];
        (o.enchantment, o.quantity) = (1, 1);
        self.set_own_weight(uegg);
        // C: BREEDER_EGG of egg_type_from_parent
        let ordinary = self.rn2(77) != 0;
        let parent = form.and_then(|id| self.species_index(id));
        let kind = parent.map(|m| self.egg_type_from_parent(m as i32, ordinary) as usize);
        // this sets hatch timers if appropriate
        let place = self.birthplace();
        self.set_corpsenm(uegg, kind, place);
        self.arena.items[uegg].obj.known = true;
        self.observe_object(uegg);
        let line = match in_water {
            true => Line::SpawnEgg,
            false => Line::LayEgg,
        };
        say(events, line.text(self.locale));
        self.dropy(uegg, events);
        self.stackobj(uegg, events);
        self.more_hungry(nutrition, events);
        true
    }
}
