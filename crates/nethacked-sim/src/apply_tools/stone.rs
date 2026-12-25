//! Things rubbed on a gray stone (C apply.c `use_stone`).

use nethacked_arena::ItemId;
use nethacked_core::Reply;
use nethacked_data::{ItemKindId as K, Material, RaceId, RoleId};
use nethacked_i18n::{Messages, Streak, ToolLine};
use nethacked_types::{Buc, ItemClass};

use crate::events::GameEvent;
use crate::question::{Chosen, Getobj, GetobjOk, ItemsAsk};
use crate::u_init::is_graystone;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `touchstone_ok(obj)`: `getobj`'s callback for what is rubbed on a
    /// touchstone she knows; gold is suggested too.
    // C: apply.c touchstone_ok
    pub fn touchstone_ok(&self, obj: ItemId) -> GetobjOk {
        // don't suggest identified gems
        let known = self.arena.items[obj].obj.dknown
            && self.otyp(obj).is_some_and(|k| self.oc_name_known(k));
        match self.oclass(obj) {
            Some(ItemClass::Coin) => GetobjOk::Suggest,
            Some(ItemClass::Gem) if !known => GetobjOk::Suggest,
            _ => GetobjOk::Downplay,
        }
    }

    /// The callback of `use_stone`'s `getobj`: `any_obj_ok` unless `stone` is
    /// a touchstone she knows.
    // C: part of `use_stone` (apply.c)
    pub fn rubs_on_touchstone(&self, stone: ItemId) -> bool {
        self.otyp(stone) == Some(K::TOUCHSTONE)
            && self.arena.items[stone].obj.dknown
            && self.oc_name_known(K::TOUCHSTONE)
    }

    /// C `getobj("rub on the stone", .., GETOBJ_PROMPT)`.
    // C: part of `use_stone` (apply.c)
    fn stone_getobj(&self, stone: ItemId) -> Getobj {
        Getobj {
            word: match self.arena.items[stone].quantity {
                1 => "rub on the stone",
                _ => "rub on the stones",
            },
            ok: match self.rubs_on_touchstone(stone) {
                true => Self::touchstone_ok,
                false => |_, _| GetobjOk::Suggest, // any_obj_ok
            },
            gold: GetobjOk::Suggest,
            hands: GetobjOk::Exclude,
            allowcnt: false,
        }
    }

    /// Asks what is rubbed on `tstone`; the answer takes the move.
    // C: apply.c use_stone
    pub(crate) fn use_stone(&mut self, tstone: ItemId) -> bool {
        // in case it was acquired while blinded
        if !self.blind() {
            self.observe_object(tstone);
        }
        let prompt = self.getobj_question(&self.stone_getobj(tstone));
        let ask = ItemsAsk::StoneWhat { stone: tstone };
        self.ask_items(ask, prompt, Vec::new());
        false
    }

    /// The answer to "What do you want to rub on the stone?"; `false`: C asks
    /// again.
    // C: apply.c use_stone
    pub(crate) fn stone_picked(
        &mut self,
        tstone: ItemId,
        reply: &Reply,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let q = self.stone_getobj(tstone);
        let took = match self.getobj_answer(&q, reply, events) {
            Chosen::Again => return false,
            Chosen::Hands | Chosen::Nothing => false,
            Chosen::Object(obj) => self.rub_on_stone(tstone, Some(obj), events),
            Chosen::Gold => self.rub_on_stone(tstone, None, events),
        };
        self.applied(tstone, took, events);
        true
    }

    /// `obj`, or her gold, on the stone: whether it took the move.
    // C: part of `use_stone` (apply.c)
    fn rub_on_stone(
        &mut self,
        tstone: ItemId,
        obj: Option<ItemId>,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let loc = self.locale;
        if let Some(obj) = obj {
            if obj == tstone && self.arena.items[obj].quantity == 1 {
                let what = self.the_xname_observe(obj);
                say(events, &Messages::cant_rub_on_itself(&what, loc));
                return false;
            }
            if self.gem_shatters(tstone, obj, events) {
                return true;
            }
        }
        if self.blind() {
            say(events, ToolLine::Scritch.text(loc));
        } else if self.hallucination() {
            say(events, ToolLine::Fractals.text(loc));
        } else {
            match obj {
                Some(obj) => self.streak_the_stone(tstone, obj, events),
                None => self.mark_stone(tstone, true, Some(Streak::Golden), events),
            }
        }
        true
    }

    /// A gem breaks on a cursed touchstone.
    // C: part of `use_stone` (apply.c)
    fn gem_shatters(&mut self, tstone: ItemId, obj: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let cursed =
            self.otyp(tstone) == Some(K::TOUCHSTONE) && self.arena.items[tstone].buc == Buc::Cursed;
        let gem = self.oclass(obj) == Some(ItemClass::Gem) && !is_graystone(self.otyp(obj));
        if !(cursed && gem) || self.obj_resists(obj, 80, 100) {
            return false;
        }
        if self.blind() {
            say(events, ToolLine::FeelShatter.text(self.locale));
        } else if self.hallucination() {
            say(events, ToolLine::PrettyShards.text(self.locale));
        } else {
            let one = self.arena.items[obj].quantity > 1;
            let what = self.the_xname_observe(obj);
            let line = Messages::sharp_crack_shatters(&what, one, self.locale);
            say(events, &line);
        }
        self.useup(obj);
        true
    }

    /// What a gem, a ring or any other thing leaves on the stone.
    // C: part of `use_stone` (apply.c)
    fn streak_the_stone(&mut self, tstone: ItemId, obj: ItemId, events: &mut Vec<GameEvent>) {
        use Material as M;
        let (class, material) = (self.oclass(obj), self.material(obj));
        let touchstone = self.otyp(tstone) == Some(K::TOUCHSTONE);
        let color = self.otyp(obj).map(|k| Streak::Color(self.oc_color(k)));
        // rings that are no gemstone are not treated like gems
        let stony = matches!(material, M::Gemstone | M::Mineral);
        if class == Some(ItemClass::Gem) || (class == Some(ItemClass::Ring) && stony) {
            if touchstone && class == Some(ItemClass::Gem) && self.reads_touchstone(tstone) {
                self.makeknown(K::TOUCHSTONE);
                self.makeknown_obj(obj);
                let line = self.prinv(None, obj, None, 0);
                return say(events, &line);
            }
            // a ring, or the touchstone was not effective
            return match touchstone && material == M::Glass {
                true => self.mark_stone(tstone, true, None, events),
                false => self.mark_stone(tstone, !touchstone, color, events),
            };
        }
        let (scratch, color) = match material {
            M::Cloth | M::Liquid => return self.stone_is_wiped(tstone, obj, events),
            M::Wax => (false, Some(Streak::Waxy)),
            M::Wood => (false, Some(Streak::Wooden)),
            M::Gold => (true, Some(Streak::Golden)),
            M::Silver => (true, Some(Streak::Silvery)),
            // what is flimsy leaves streaks on any stone
            _ if self.is_flimsy(obj) => (false, color),
            _ => (!touchstone, None),
        };
        self.mark_stone(tstone, scratch, color, events);
    }

    /// A blessed touchstone, or one that is not cursed in the hands of an
    /// archeologist or a gnome, tells what a gem is.
    // C: part of `use_stone` (apply.c)
    fn reads_touchstone(&self, tstone: ItemId) -> bool {
        match self.arena.items[tstone].buc {
            Buc::Blessed => true,
            Buc::Cursed => false,
            Buc::Uncursed => self.role_is(RoleId::Archaeologist) || self.hero_race == RaceId::Gnome,
        }
    }

    /// Cloth polishes the stone and a liquid wets it.
    // C: part of `use_stone` (apply.c)
    fn stone_is_wiped(&mut self, tstone: ItemId, obj: ItemId, events: &mut Vec<GameEvent>) {
        let cloth = self.material(obj) == Material::Cloth;
        if !cloth && !self.arena.items[obj].obj.known {
            return say(events, ToolLine::Wetstone.text(self.locale));
        }
        let verb = if cloth { "look" } else { "are" };
        let who = self.tobjnam_observe(tstone, Some(verb));
        say(events, &Messages::stone_a_little(&who, cloth, self.locale));
    }

    /// Scratch marks or streaks on the stone, or only the sound.
    // C: part of `use_stone` (apply.c)
    fn mark_stone(
        &mut self,
        tstone: ItemId,
        scratch: bool,
        color: Option<Streak>,
        events: &mut Vec<GameEvent>,
    ) {
        let stones = self.arena.items[tstone].quantity != 1;
        match Messages::marks_on_stone(scratch, color, stones, self.locale) {
            Some(line) => say(events, &line),
            None => say(events, ToolLine::Scritch.text(self.locale)),
        }
    }
}
