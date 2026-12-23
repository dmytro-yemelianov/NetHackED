//! The throne of Vlad's tower (sit.c `special_throne_effect`).

use nethacked_arena::{DLevel, ItemLocation};
use nethacked_data::mondata::is_vampire;
use nethacked_data::{ItemKindId as K, Prop};
use nethacked_i18n::ThroneLine as Line;
use nethacked_types::{BranchId, Buc, Coord, ItemClass, Tile};

use crate::end::Killer;
use crate::events::GameEvent;
use crate::question::WishGiver;
use crate::world::{say, SimulationWorld};
use crate::Attr;

impl SimulationWorld {
    /// C `special_throne_effect(effect)`, `effect` from 1 to 13. False when
    /// the hero is asked for a wish.
    // C: sit.c special_throne_effect
    pub(super) fn special_throne_effect(
        &mut self,
        effect: u32,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let loc = self.locale;
        match effect {
            1..=4 => {
                let at = self.hero_coord();
                self.makewish(WishGiver::VladsThrone(at), events);
                return false;
            }
            5 => self.terrible_experience(events),
            6 => self.greasy_liquid(events),
            7 => {
                self.attrcurse(events); // lose an intrinsic
                say(events, Line::Amused.text(loc));
            }
            8 => {
                // level teleport to Vibrating Square level
                let mut vs_level = DLevel::default();
                self.find_hell(&mut vs_level);
                let hell = BranchId::ALL[vs_level.dnum as usize];
                vs_level.dlevel = self.dunlevs_in_dungeon(hell) as i16 - 1;
                if self.hero_has_amulet() {
                    say(events, Line::Disoriented.text(loc));
                } else {
                    let to = (vs_level.dnum, vs_level.dlevel);
                    let post = Line::VeryOutOfPlace.text(loc);
                    self.schedule_goto(to, 0, None, Some(post));
                }
            }
            9 => {
                // summon demons as though the Wizard of Yendor did
                say(events, Line::CallsForHelp.text(loc));
                for _ in 0..3 {
                    self.msummon(None, events);
                }
            }
            10 => self.confused_remove_curse(events),
            11 if self.youmonst_data().is_some_and(is_vampire) => {
                say(events, Line::Unworthy.text(loc));
            }
            11 => {
                say(events, Line::NotMeant.text(loc));
                say(events, Line::ChangeComing.text(loc));
                // not modelled: polyself(POLY_NOFLAGS) (M7)
            }
            12 => self.acidic_chair(events),
            _ => {
                say(events, Line::StartToWarp.text(loc));
                for ability in Attr::ALL {
                    let by = self.rn2(5) as i32 - 2;
                    self.adjattrib_into(ability, by, -1, events);
                }
            }
        }
        true
    }

    // C: part of `special_throne_effect` (sit.c), case 12
    fn acidic_chair(&mut self, events: &mut Vec<GameEvent>) {
        say(events, Line::CoveredInAcid.text(self.locale));
        let most = if self.acid_resistance() { 16 } else { 80 };
        let dmg = self.rnd(most) as i32;
        if !self.losehp(dmg, Killer::an("acidic chair"), events) {
            self.exercise(Attr::Con, false, events);
        }
    }

    /// The end of the throne that granted a wish, the only one it has.
    // C: part of `special_throne_effect` (sit.c)
    pub(crate) fn throne_disintegrates(&mut self, at: Coord, events: &mut Vec<GameEvent>) {
        self.set_levltyp(at, Tile::Room);
        say(events, Line::Disintegrates.text(self.locale));
    }

    /// Permanent level drain.
    // C: part of `special_throne_effect` (sit.c), case 5
    fn terrible_experience(&mut self, events: &mut Vec<GameEvent>) {
        say(events, Line::TerribleExperience.text(self.locale));
        if self.drain_resistance() {
            return;
        }
        if self.losexp(Some("a bad experience sitting on a throne"), events) {
            return; // C: done() does not come back
        }
        if self.progress.level_max > self.hero_level() {
            self.progress.level_max -= 1;
        }
    }

    /// Greases hands and inventory: the items `grease_ok` of apply.c takes.
    // C: part of `special_throne_effect` (sit.c), case 6
    fn greasy_liquid(&mut self, events: &mut Vec<GameEvent>) {
        say(events, Line::GreasyLiquid.text(self.locale));
        for otmp in self.invent() {
            if self.oclass(otmp) != Some(ItemClass::Coin) {
                self.arena.items[otmp].obj.greased = true;
            }
        }
        let turns = self.rn1(101, 100);
        self.set_itimeout(Prop::Glib, i64::from(turns)); // C: make_glib
    }

    /// The effect of a blessed spell of remove curse on a confused hero.
    // C: read.c seffects
    fn confused_remove_curse(&mut self, events: &mut Vec<GameEvent>) {
        let (book, limbo) = (K::SPE_REMOVE_CURSE, ItemLocation::Limbo);
        let fake = (self.ruleset).create_item_record_by_id(book, limbo, Buc::Blessed);
        let Some(fake_spellbook) = fake else { return };
        let confused =
            |w: &mut Self, to| std::mem::replace(&mut w.hero.afflictions.transient.confused, to);
        let save_confusion = confused(self, 1);
        self.exercise(Attr::Wis, true, events); // `seffects`: oc_magic
        self.seffect_remove_curse(&fake_spellbook, events);
        confused(self, save_confusion);
    }
}
