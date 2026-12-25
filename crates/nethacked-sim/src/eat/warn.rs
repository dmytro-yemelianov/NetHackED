//! What a blessed scroll of food detection lets her smell, once (C eat.c
//! `edibility_prompts`).

use nethacked_arena::ItemId;
use nethacked_data::items::Material;
use nethacked_data::mondata::{acidic, poisonous, slimeproof, vegan, vegetarian};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, RoleId};
use nethacked_i18n::{MealRisk, Messages};
use nethacked_types::Buc;

use crate::events::GameEvent;
use crate::question::ItemsAsk;
use crate::trap::parts::Part;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `edibility_prompts(otmp)`: asks whether to eat what is unfit, and
    /// says whether it asked.
    // C: eat.c edibility_prompts
    pub(super) fn edibility_prompts(&mut self, otmp: ItemId) -> bool {
        let Some(risk) = self.meal_danger(otmp).or_else(|| self.meal_conduct(otmp)) else {
            return false;
        };
        let smells = self.tobjnam_observe(otmp, Some("smell"));
        let one = self.arena.items[otmp].quantity == 1;
        let prompt = Messages::meal_warning(risk, &smells, one, self.locale);
        self.ask_items(ItemsAsk::MealWarning { food: otmp }, prompt, Vec::new());
        true
    }

    /// The problems with food, in order from most detrimental to least.
    // C: part of eat.c edibility_prompts
    fn meal_danger(&self, otmp: ItemId) -> Option<MealRisk> {
        let otyp = self.otyp(otmp);
        let mnum = self.corpsenm(otmp);
        let def = mnum.map(|m| &self.ruleset.monsters[m]);
        let cadaver = otyp == Some(K::CORPSE);
        let corpse = def.filter(|_| cadaver);
        let slime = otyp == Some(K::GLOB_OF_GREEN_SLIME);
        // these checks must match those in eatcorpse()
        let deadly = if !(cadaver || slime || matches!(otyp, Some(K::EGG | K::TIN))) {
            false
        } else if slime || def.is_some_and(|d| d.id == Some(M::GREEN_SLIME)) {
            // she is warned though she turns into slime already
            !self.unchanging() && !self.youmonst_data().is_some_and(slimeproof)
        } else {
            mnum.is_some_and(|m| self.meal_petrifies(m))
        };
        // worst case rather than random in this calculation to force prompt
        let rots = cadaver && mnum.is_some_and(|m| !self.nonrotting_corpse(m));
        let rotted = if rots { self.corpse_rot(otmp, 0) } else { 0 };
        let cursed = self.arena.items[otmp].buc == Buc::Cursed;
        let monk = self.role_id == Some(RoleId::Monk);
        if rotted > 5 && !self.sick_resistance() {
            Some(MealRisk::Tainted)
        } else if deadly {
            Some(MealRisk::Dangerous)
        } else if rotted > 5 {
            Some(MealRisk::TaintedHarmless)
        } else if self.arena.items[otmp].erosion != 0 || rotted > 3 {
            // C orotten, the other name of oeroded
            Some(MealRisk::Rotten)
        } else if corpse.is_some_and(poisonous) && !self.poison_resistance() {
            Some(MealRisk::Poisonous)
        } else if otyp == Some(K::APPLE) && cursed && !self.sleep_resistance() {
            // causes sleep, for long enough to be dangerous
            Some(MealRisk::Drugged)
        } else if corpse.is_some_and(|d| !vegetarian(d)) && self.conducts.unvegetarian == 0 && monk
        {
            Some(MealRisk::Unhealthy)
        } else if corpse.is_some_and(acidic) && !self.acid_resistance() {
            Some(MealRisk::Acidic)
        } else {
            self.meal_disgusts(otmp).then_some(MealRisk::Disgusting)
        }
    }

    // C: part of eat.c edibility_prompts
    fn meal_disgusts(&self, otmp: ItemId) -> bool {
        self.hero.upolyd()
            && self.ruleset.monsters[self.hero.umonnum].id == Some(M::RUST_MONSTER)
            && self.is_metallic(otmp)
            && self.arena.items[otmp].proofed
    }

    /// Breaks conduct, but otherwise safe.
    // C: part of eat.c edibility_prompts
    fn meal_conduct(&self, otmp: ItemId) -> Option<MealRisk> {
        let corpse = (self.otyp(otmp) == Some(K::CORPSE)).then(|| self.corpsenm(otmp));
        let corpse = corpse.flatten().map(|m| &self.ruleset.monsters[m]);
        let material = self.material(otmp);
        let flesh = matches!(
            material,
            Material::Leather | Material::Bone | Material::DragonHide
        );
        let animal = flesh || material == Material::Wax || corpse.is_some_and(|d| !vegan(d));
        if self.conducts.unvegan == 0 && animal {
            return Some(MealRisk::Foul);
        }
        let meat = flesh || corpse.is_some_and(|d| !vegetarian(d));
        (self.conducts.unvegetarian == 0 && meat).then_some(MealRisk::Unfamiliar)
    }

    /// The answer to the warning, which was hers once.
    // C: part of eat.c doeat
    pub(crate) fn eat_warned(&mut self, food: ItemId, eat: bool, events: &mut Vec<GameEvent>) {
        let nose = self.body_part(self.player_id, Part::Nose);
        say(events, &Messages::nose_stops_tingling(nose, self.locale));
        self.hero.uedibility = false;
        if eat {
            self.eat_unwarned(food, events);
        }
    }
}
