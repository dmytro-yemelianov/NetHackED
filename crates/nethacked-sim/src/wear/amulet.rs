//! Amulets: C do_wear.c `Amulet_on` and `Amulet_off`, with polyself.c
//! `change_sex` for the amulet of change. The amulet's property itself
//! comes and goes with `setworn` (its `oc_oprop`); these add what C adds.

use nethacked_arena::{ActorSex, ItemId};
use nethacked_data::mondata::cant_drown;
use nethacked_data::props::intrinsic::TIMEOUT;
use nethacked_data::{ItemKindId, Prop, WornMask};
use nethacked_i18n::{LiquidLine, Messages};

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

/// C `Strangled = 6L`: the turns the amulet of strangulation leaves.
pub(crate) const STRANGLE_TURNS: u32 = 6;

impl SimulationWorld {
    /// C `Amulet_on(amul)`: off any weapon slot, on the neck, then the
    /// amulet's effect and C's `on_msg` unless the effect said it.
    // C: do_wear.c Amulet_on
    pub(crate) fn amulet_on(&mut self, amul: ItemId, events: &mut Vec<GameEvent>) {
        self.remove_worn_item(amul, false, events);
        self.setworn_said(Some(amul), WornMask::W_AMUL, events);
        let Some(otyp) = self.otyp(amul) else { return };
        let on_msg_done = self.amulet_on_effect(amul, otyp, events);
        if !on_msg_done {
            self.on_msg(amul, events);
        }
    }

    /// Magical breathing, put on: known at once by a hero whom the gas round
    /// her troubled while it was off.
    // C: part of `Amulet_on` (do_wear.c)
    fn amulet_of_breathing(&mut self, amul: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let words = self.uprop(Prop::MagicalBreathing).extrinsic;
        self.hero_props.get_mut(Prop::MagicalBreathing).extrinsic &= !WornMask::W_AMUL.bits();
        let was_in_poison_gas = self.region_danger();
        self.hero_props.get_mut(Prop::MagicalBreathing).extrinsic = words;
        if was_in_poison_gas {
            self.makeknown(ItemKindId::AMULET_OF_MAGICAL_BREATHING);
            self.on_msg(amul, events);
            say(events, Messages::no_longer_bothered_by_gas(self.locale));
        }
        was_in_poison_gas
    }

    /// `Amulet_on`'s switch: every C case by name; true once `on_msg` ran.
    fn amulet_on_effect(
        &mut self,
        amul: ItemId,
        otyp: ItemKindId,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        match otyp {
            ItemKindId::AMULET_OF_ESP
            | ItemKindId::AMULET_OF_LIFE_SAVING
            | ItemKindId::AMULET_VERSUS_POISON
            | ItemKindId::AMULET_OF_REFLECTION
            | ItemKindId::FAKE_AMULET_OF_YENDOR => false,
            ItemKindId::AMULET_OF_MAGICAL_BREATHING => self.amulet_of_breathing(amul, events),
            ItemKindId::AMULET_OF_UNCHANGING => {
                // C make_slimed(0L, NULL): no message
                self.make_slimed(0, None, events);
                false
            }
            ItemKindId::AMULET_OF_CHANGE => {
                self.amulet_of_change(amul, events);
                true
            }
            ItemKindId::AMULET_OF_STRANGULATION => {
                if self.strangled() || !self.can_be_strangled(self.player_id) {
                    return false;
                }
                self.makeknown(otyp);
                self.hero_props.get_mut(Prop::Strangled).intrinsic = STRANGLE_TURNS;
                self.on_msg(amul, events);
                say(events, Messages::constricts_throat(self.locale));
                true
            }
            ItemKindId::AMULET_OF_RESTFUL_SLEEP => {
                let newnap = self.rnd(98) + 2;
                let sleepy = &mut self.hero_props.get_mut(Prop::Sleepy).intrinsic;
                let oldnap = *sleepy & TIMEOUT;
                if newnap < oldnap || oldnap == 0 {
                    *sleepy = (*sleepy & !TIMEOUT) | newnap;
                }
                false
            }
            ItemKindId::AMULET_OF_FLYING => self.amulet_of_flying_on(amul, events),
            ItemKindId::AMULET_OF_GUARDING => {
                self.makeknown(otyp);
                self.find_ac();
                false
            }
            ItemKindId::AMULET_OF_YENDOR => false,
            // Rust's match needs this arm; C's switch names every amulet above
            _ => false,
        }
    }

    /// `Amulet_on`'s amulet of change: the hero's sex flips, then the
    /// amulet crumbles.
    fn amulet_of_change(&mut self, amul: ItemId, events: &mut Vec<GameEvent>) {
        let orig_sex = self.poly_gender();
        if !self.unchanging() {
            self.change_sex(events);
        }
        let new_sex = self.poly_gender();
        if new_sex != orig_sex {
            self.makeknown(ItemKindId::AMULET_OF_CHANGE);
        }
        self.on_msg(amul, events);
        let loc = self.locale;
        if new_sex != orig_sex {
            // not modelled: newsym and disp.botl (the frontends draw each step)
            say(events, Messages::suddenly_very(self.flags_female(), loc));
        } else {
            // a form of one sex: only her own sex changed
            say(events, Messages::not_like_yourself(loc));
        }
        // not modelled: livelog_newform (M8)
        say(events, Messages::amulet_disintegrates(loc));
        if new_sex == orig_sex {
            self.trycall(amul);
        }
        self.setnotworn_said(amul, events);
        self.arena.destroy_item(amul);
    }

    /// `Amulet_on`'s amulet of flying: levitation may block it; a new
    /// flight is announced.
    fn amulet_of_flying_on(&mut self, amul: ItemId, events: &mut Vec<GameEvent>) -> bool {
        self.float_vs_flight();
        if !self.flying() {
            return false;
        }
        let amul_bit = WornMask::W_AMUL.bits();
        self.hero_props.get_mut(Prop::Flying).extrinsic &= !amul_bit;
        let already_flying = self.flying();
        self.hero_props.get_mut(Prop::Flying).extrinsic |= amul_bit;
        if already_flying {
            return false;
        }
        self.makeknown(ItemKindId::AMULET_OF_FLYING);
        self.on_msg(amul, events);
        say(events, Messages::now_in_flight(self.locale));
        true
    }

    /// C `flags.female` as the hero's record has it. `hero_female` calls a
    /// Valkyrie female always, also after an amulet of change.
    pub(crate) fn flags_female(&self) -> bool {
        let sex = self.arena.actors.get(self.player_id).and_then(|p| p.sex);
        sex.map_or_else(|| self.hero_female(), |s| s == ActorSex::Female)
    }

    /// Sets C `flags.female`.
    pub(crate) fn set_flags_female(&mut self, female: bool) {
        if let Some(hero) = self.arena.actors.get_mut(self.player_id) {
            hero.sex = Some(if female {
                ActorSex::Female
            } else {
                ActorSex::Male
            });
        }
    }

    /// C `change_sex()`: `flags.female` flips, unless the form has a sex of
    /// its own; the sex saved while she is polymorphed flips with it.
    // C: polyself.c change_sex
    pub(crate) fn change_sex(&mut self, events: &mut Vec<GameEvent>) {
        use nethacked_data::mondata::{is_female, is_male, is_neuter};
        let upolyd = self.hero.upolyd();
        let fixed = |d: &_| is_male(d) || is_female(d) || is_neuter(d);
        if !upolyd || !self.youmonst_data().is_some_and(fixed) {
            self.set_flags_female(!self.flags_female());
        }
        // not modelled: max_rank_sz and svp.pl_character; the rank title
        // reads hero_female (none)
        if !upolyd {
            return; // u.umonnum = u.umonster is the same form
        }
        self.hero.mfemale = !self.hero.mfemale;
        let form = self.youmonst_data().and_then(|d| d.id);
        if form == Some(nethacked_data::MonsterSpeciesId::AMOROUS_DEMON) {
            self.set_flags_female(!self.flags_female());
            self.set_uasmon(events);
        }
    }

    /// C `Amulet_off()`.
    // C: do_wear.c Amulet_off
    pub(crate) fn amulet_off(&mut self, events: &mut Vec<GameEvent>) {
        self.worn.takeoff.mask &= !WornMask::W_AMUL.bits();
        let Some(amul) = self.worn.uamul else { return };
        let Some(otyp) = self.otyp(amul) else { return };
        let mut mkn = false;
        let early_off_msg = self.amulet_off_effect(amul, otyp, &mut mkn, events);
        self.setworn_said(None, WornMask::W_AMUL, events);
        if !early_off_msg {
            self.off_msg(amul, events);
        }
        if mkn {
            self.makeknown(otyp);
        }
    }

    /// `Amulet_off`'s switch: every C case by name; true once `off_msg`
    /// ran. `mkn`: the hero noticed what the amulet did.
    fn amulet_off_effect(
        &mut self,
        amul: ItemId,
        otyp: ItemKindId,
        mkn: &mut bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        match otyp {
            ItemKindId::AMULET_OF_ESP => {
                self.setworn_said(None, WornMask::W_AMUL, events);
                self.off_msg(amul, events);
                self.see_monsters(events);
                true
            }
            ItemKindId::AMULET_OF_LIFE_SAVING
            | ItemKindId::AMULET_VERSUS_POISON
            | ItemKindId::AMULET_OF_REFLECTION
            | ItemKindId::AMULET_OF_CHANGE
            | ItemKindId::AMULET_OF_UNCHANGING
            | ItemKindId::FAKE_AMULET_OF_YENDOR => false,
            ItemKindId::AMULET_OF_MAGICAL_BREATHING => {
                self.setworn_said(None, WornMask::W_AMUL, events);
                self.off_msg(amul, events);
                self.breath_ends(mkn, events);
                true
            }
            ItemKindId::AMULET_OF_STRANGULATION => {
                self.setworn_said(None, WornMask::W_AMUL, events);
                self.off_msg(amul, events);
                if self.strangled() {
                    self.hero_props.get_mut(Prop::Strangled).intrinsic = 0;
                    let text = Messages::throat_freed(self.breathless(), "neck", self.locale);
                    say(events, &text);
                    *mkn = true;
                }
                true
            }
            ItemKindId::AMULET_OF_RESTFUL_SLEEP => {
                self.setworn_said(None, WornMask::W_AMUL, events);
                let w = self.uprop(Prop::Sleepy);
                if w.extrinsic == 0 && w.intrinsic & !TIMEOUT == 0 {
                    self.hero_props.get_mut(Prop::Sleepy).intrinsic &= !TIMEOUT;
                }
                false
            }
            ItemKindId::AMULET_OF_FLYING => self.amulet_of_flying_off(amul, mkn, events),
            ItemKindId::AMULET_OF_GUARDING => {
                // C finds the AC while the amulet is still on
                self.find_ac();
                false
            }
            ItemKindId::AMULET_OF_YENDOR => false,
            // Rust's match needs this arm; C's switch names every amulet above
            _ => false,
        }
    }

    /// `Amulet_off`'s amulet of magical breathing: under water, or in a
    /// cloud of gas, the hero notices.
    // C: do_wear.c Amulet_off
    fn breath_ends(&mut self, mkn: &mut bool, events: &mut Vec<GameEvent>) {
        let cant = self.youmonst_data().is_some_and(cant_drown);
        if self.plight.uinwater && !cant && !self.swimming() {
            say(events, LiquidLine::InhaleWater.text(self.locale));
            *mkn = true; // in case of life-saving
            self.drown(events);
        }
        if self.region_danger() {
            // "breathing": wouldn't get here otherwise
            say(events, LiquidLine::PoisonGas.text(self.locale));
            *mkn = true;
        }
    }

    /// `Amulet_off`'s amulet of flying: the hero lands unless something
    /// else keeps her up.
    fn amulet_of_flying_off(
        &mut self,
        amul: ItemId,
        mkn: &mut bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let was_flying = self.flying();
        self.setworn_said(None, WornMask::W_AMUL, events);
        self.off_msg(amul, events);
        self.float_vs_flight();
        if was_flying && !self.flying() {
            let tile = self.level.get_tile(self.hero_coord());
            let liquid = tile.is_pool() || tile.is_lava();
            let over = liquid || self.is_waterlevel() || self.is_airlevel();
            say(events, Messages::stop_flying(over, self.locale));
            *mkn = true;
            self.spoteffects_here(true, events);
        }
        true
    }

    /// C `Breathless`: magical breathing from any source.
    // C: youprop.h Breathless
    pub(crate) fn breathless(&self) -> bool {
        let w = self.uprop(Prop::MagicalBreathing);
        w.intrinsic != 0
            || w.extrinsic != 0
            || (self.youmonst_data()).is_some_and(nethacked_data::mondata::breathless)
    }
}
