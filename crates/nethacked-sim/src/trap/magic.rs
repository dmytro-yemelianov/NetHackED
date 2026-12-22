//! The magic trap (C trap.c `trapeffect_magic_trap`, `domagictrap`), card T1.

use nethacked_arena::{ActorId, ItemLocation};
use nethacked_data::mondata::{is_neuter, pm_invisible};
use nethacked_data::props::intrinsic::FROMOUTSIDE;
use nethacked_data::{ItemKindId as K, Prop};
use nethacked_i18n::{Homesick, Messages};
use nethacked_types::{BranchId, Buc, Coord};

use super::parts::Part;
use crate::attributes::Attr;
use crate::end::Killer;
use crate::events::GameEvent;
use crate::mon_types::MTrap;
use crate::mon_types::MmFlags;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `trapeffect_magic_trap(mtmp, trap, trflags)`.
    // C: trap.c trapeffect_magic_trap
    pub(super) fn trapeffect_magic_trap(
        &mut self,
        mon: ActorId,
        trap: Coord,
        events: &mut Vec<GameEvent>,
    ) -> MTrap {
        if mon != self.player_id {
            // A magic trap. Monsters usually immune.
            if self.rn2(21) == 0 {
                return self.trapeffect_fire_trap(mon, trap, events);
            }
            return MTrap::NotCaught;
        }
        self.seetrap(trap);
        if self.rn2(30) == 0 {
            self.deltrap(trap, events);
            say(events, Messages::magical_explosion(false, self.locale));
            let dmg = self.rnd(10) as i32;
            self.losehp(dmg, Killer::an("magical explosion"), events);
            say(events, Messages::magical_explosion(true, self.locale));
            self.player_max_pw += 2;
            self.player_pw = self.player_max_pw;
            // not modelled: u.uenpeak, the most energy she ever had (M7)
            return MTrap::NotCaught;
        }
        self.domagictrap(events);
        self.steedintrap(trap, None, events);
        MTrap::NotCaught
    }

    /// C `domagictrap()`: what happened to the poor sucker?
    // C: trap.c domagictrap
    pub(crate) fn domagictrap(&mut self, events: &mut Vec<GameEvent>) {
        let locale = self.locale;
        match self.rnd(20) {
            // Most of the time, it creates some monsters.
            0..=9 => self.magic_trap_monsters(events),
            10 => {} // sometimes nothing happens
            11 => self.magic_trap_invisible(events),
            12 => self.dofiretrap(None, events), // a flash of fire
            // odd feelings
            13 => {
                let spine = self.body_part(self.player_id, Part::Spine);
                say(events, &Messages::shiver_runs(spine, locale));
            }
            14 => {
                let hallu = self.hallucination();
                if let Some(you) = self.you_hear() {
                    say(events, &Messages::hear_howling(you, hallu, locale));
                }
            }
            15 => {
                let what = self.homesick();
                say(events, Messages::yearning(what, locale));
            }
            16 => say(events, Messages::pack_shakes(locale)),
            17 => {
                let hallu = self.hallucination();
                say(events, Messages::smell_flesh(hallu, locale));
            }
            18 => say(events, Messages::feel_tired(locale)),
            // very occasionally something nice happens.
            19 => self.magic_trap_tames(events),
            _ => self.magic_trap_uncurses(events),
        }
    }

    /// Fates 1 to 9: a flash, a roar and monsters around her.
    // C: trap.c domagictrap
    fn magic_trap_monsters(&mut self, events: &mut Vec<GameEvent>) {
        let (cnt, u, locale) = (self.rnd(4), self.hero_coord(), self.locale);
        // blindness effects
        if !self.resists_blnd_hero() {
            say(events, Messages::momentarily_blinded(locale));
            let xtime = self.rn1(5, 10) as u32;
            self.make_blinded(xtime, false, events);
            if !self.blind() {
                say(events, Messages::vision_quickly_clears(locale));
            }
        } else if !self.blind() {
            let you = self.you_see();
            say(events, &Messages::see_flash_of_light(you, locale));
        }
        // deafness effects
        let deafness = if !self.deaf() {
            // not modelled: Soundeffect(se_deafening_roar_atmospheric) (M8)
            if let Some(you) = self.you_hear() {
                say(events, &Messages::deafening_roar(Some(you), locale));
            }
            self.rn1(20, 30)
        } else {
            // magic vibrations still hit you
            say(events, &Messages::deafening_roar(None, locale));
            self.rn1(5, 15)
        };
        self.incr_itimeout(Prop::Deaf, deafness);
        for _ in 0..cnt {
            self.makemon(None, Some(u), MmFlags::NONE, events);
        }
        // roar: wake monsters in vicinity, after placing trap-created ones
        self.wake_nearto(u, 7 * 7, events);
    }

    /// Fate 11: her intrinsic invisibility comes or goes.
    // C: trap.c domagictrap
    fn magic_trap_invisible(&mut self, events: &mut Vec<GameEvent>) {
        let (locale, see_invis) = (self.locale, self.see_invisible());
        // not modelled: Soundeffect(se_low_hum) (M8)
        if let Some(you) = self.you_hear() {
            say(events, &Messages::hear_low_hum(you, locale));
        }
        let word = self.uprop(Prop::Invis);
        let innate = self.youmonst_data().is_some_and(pm_invisible);
        if !self.invis() {
            if !self.blind() {
                let hallu = self.hallucination();
                say(
                    events,
                    Messages::self_invis_message(hallu, see_invis, locale),
                );
            }
        } else if word.extrinsic == 0 && !innate {
            if !self.blind() {
                say(events, Messages::see_yourself_again(see_invis, locale));
            }
        } else {
            // If we're invisible from another source
            let obvious = word.intrinsic != 0;
            say(events, Messages::feel_more_obvious(obvious, locale));
        }
        match word.intrinsic {
            0 => self.set_intrinsic(Prop::Invis, FROMOUTSIDE),
            _ => self.clear_intrinsic(Prop::Invis, u32::MAX),
        }
    }

    /// Fate 15: what the hero longs for.
    // C: trap.c domagictrap
    fn homesick(&self) -> Homesick {
        let quest = self.current_branch == BranchId::Quest;
        if quest && self.depth == 1 {
            let polyd = self.hero.polymorph.is_some();
            let neuter = polyd && self.youmonst_data().is_some_and(is_neuter);
            return Homesick::Prodigal {
                oddly: self.hero_female() || neuter,
            };
        }
        if self.hallucination() {
            return Homesick::Cleveland;
        }
        // not modelled: at_dgn_entrance("The Quest"), the level of its
        // portal, is near too (M6b)
        match quest {
            true => Homesick::Near,
            false => Homesick::Distant,
        }
    }

    /// Fate 19: tame nearby monsters.
    // C: trap.c domagictrap
    fn magic_trap_tames(&mut self, events: &mut Vec<GameEvent>) {
        self.adjattrib_into(Attr::Cha, 1, 0, events);
        let u = self.hero_coord();
        for i in -1..=1 {
            for j in -1..=1 {
                let at = crate::monmove::isok(u.x as i32 + i, u.y as i32 + j);
                if let Some(mon) = at.and_then(|c| self.m_at(c)) {
                    self.tamedog(mon, None, true, events);
                }
            }
        }
    }

    /// Fate 20: uncurse stuff, as an uncursed spell of remove curse read by a
    /// hero who is not confused.
    // C: trap.c domagictrap, read.c seffects
    fn magic_trap_uncurses(&mut self, events: &mut Vec<GameEvent>) {
        let pseudo = self.ruleset.create_item_record_by_id(
            K::SPE_REMOVE_CURSE,
            ItemLocation::Limbo,
            Buc::Uncursed,
        );
        let Some(pseudo) = pseudo else { return };
        let save_conf = self.uprop(Prop::Confusion).intrinsic;
        self.clear_intrinsic(Prop::Confusion, u32::MAX);
        self.exercise(Attr::Wis, true, events); // `seffects`: oc_magic
        self.seffect_remove_curse(&pseudo, events);
        self.set_intrinsic(Prop::Confusion, save_conf);
    }
}
