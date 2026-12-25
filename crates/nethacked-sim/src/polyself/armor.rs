//! What a new form does to what the hero wears and wields (C polyself.c
//! `break_armor`, `drop_weapon`).

use crate::attributes::Attr;
use nethacked_arena::ItemId;
use nethacked_data::mondata::*;
use nethacked_data::ruleset::MonsterDef;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_i18n::grammar::makeplural;
use nethacked_i18n::{FormLine as Line, Messages};

use crate::events::GameEvent;
use crate::mgear::species::{breakarm, has_horns, num_horns, sliparm, wrapping_allowed};
use crate::world::{say, SimulationWorld};

/// C `armor_to_dragon(atyp)`: the dragon that a suit of scales comes from.
// C: polyself.c armor_to_dragon
pub(crate) fn armor_to_dragon(atyp: Option<K>) -> Option<M> {
    let atyp = atyp?;
    let (mail, scales) = (K::GRAY_DRAGON_SCALE_MAIL, K::GRAY_DRAGON_SCALES);
    // the two runs of scales and the dragons are in one order
    let first = match atyp {
        a if (mail..=K::YELLOW_DRAGON_SCALE_MAIL).contains(&a) => mail,
        a if (scales..=K::YELLOW_DRAGON_SCALES).contains(&a) => scales,
        _ => return None,
    };
    Some(M(M::GRAY_DRAGON.0 + (atyp.0 - first.0)))
}

impl SimulationWorld {
    pub(super) fn form_line(&self, line: Line<'_>, events: &mut Vec<GameEvent>) {
        say(events, &Messages::form_line(line, self.locale));
    }

    /// C `dropp(obj)`: drops armor that the change itself may have taken
    /// out of the inventory.
    // C: polyself.c dropp
    fn dropp(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        if self.is_carried(obj) {
            self.dropx(obj, events);
        }
    }

    /// C's `if (donning(otmp)) cancel_don();`.
    fn interrupt_donning(&mut self, otmp: ItemId) {
        if self.donning(otmp) {
            self.worn.cancel_don();
            self.apply_cancel_don();
        }
    }

    /// C `break_armor()`: what does not fit the hero's form breaks or falls.
    /// Rings and an amulet stay worn.
    // C: polyself.c break_armor
    pub(super) fn break_armor(&mut self, uptr: &MonsterDef, events: &mut Vec<GameEvent>) {
        if breakarm(uptr) {
            self.break_out(uptr, events);
        } else if sliparm(uptr) {
            self.slip_from_armor(uptr, events);
        }
        if has_horns(uptr) {
            self.horns_meet_helmet(uptr, events);
        }
        if nohands(uptr) || verysmall(uptr) {
            self.lose_hand_armor(events);
        }
        // S_CENTAUR
        if nohands(uptr) || verysmall(uptr) || slithy(uptr) || uptr.glyph == 'C' {
            if let Some(uarmf) = self.worn.uarmf {
                self.interrupt_donning(uarmf);
                let slide = verysmall(uptr);
                let line = if is_whirly(uptr) {
                    Line::BootsFallAway
                } else {
                    Line::BootsOff { slide }
                };
                self.form_line(line, events);
                self.boots_off(events);
                self.dropp(uarmf, events);
            }
        }
        // eyewear needs a head to wear it on
        if let Some(ublindf) = self.worn.ublindf.filter(|_| !has_head(uptr)) {
            let name = self.simpleonames(ublindf);
            let eyewear = name.strip_prefix("pair of ").unwrap_or(&name); // lenses
            self.form_line(Line::EyewearFalls(eyewear), events);
            self.blindf_off(None, events); // None: skip usual off mesg
            self.dropp(ublindf, events);
        }
    }

    /// `break_armor` of a form that breaks out of armor.
    // C: part of polyself.c break_armor
    fn break_out(&mut self, uptr: &MonsterDef, events: &mut Vec<GameEvent>) {
        if let Some(uarm) = self.worn.uarm {
            self.interrupt_donning(uarm);
            // no "stops shining" after we've been told that it is destroyed
            if self.arena.items[uarm].obj.lamplit {
                self.end_artifact_light(uarm);
            }
            self.form_line(Line::BreakOut, events);
            self.exercise(Attr::Str, false, events);
            self.armor_gone(events);
            self.useup(uarm);
        }
        if let Some(uarmc) = self.ill_fitting_cloak(uptr) {
            let cloak = self.cloak_simple_name(Some(uarmc));
            let otyp = self.otyp(uarmc);
            if otyp == Some(K::MUMMY_WRAPPING) {
                // doesn't have a clasp to break open
                self.form_line(Line::CloakTears(cloak), events);
                self.cloak_off(events);
                self.useup(uarmc);
            } else {
                let line = if otyp == Some(K::ALCHEMY_SMOCK) {
                    Line::KnotPulled(cloak)
                } else {
                    Line::ClaspBreaks(cloak)
                };
                self.form_line(line, events);
                self.cloak_off(events);
                self.dropp(uarmc, events);
            }
        }
        if let Some(uarmu) = self.worn.uarmu {
            self.form_line(Line::ShirtRips, events);
            self.useup(uarmu);
        }
    }

    /// The worn cloak, but no mummy wrapping, which adapts to small and very
    /// big sizes.
    // C: part of polyself.c break_armor
    fn ill_fitting_cloak(&self, uptr: &MonsterDef) -> Option<ItemId> {
        let uarmc = self.worn.uarmc?;
        let adapts = self.otyp(uarmc) == Some(K::MUMMY_WRAPPING) && wrapping_allowed(uptr);
        (!adapts).then_some(uarmc)
    }

    /// `break_armor` of a form that slips out of armor.
    // C: part of polyself.c break_armor
    fn slip_from_armor(&mut self, uptr: &MonsterDef, events: &mut Vec<GameEvent>) {
        let you = self.player_id;
        let uarm = self.worn.uarm;
        if let Some(uarm) = uarm.filter(|&a| self.racial_exception(you, a) < 1) {
            self.interrupt_donning(uarm);
            self.form_line(Line::ArmorFalls, events);
            self.armor_gone(events);
            self.dropp(uarm, events);
        }
        let whirly = is_whirly(uptr);
        if let Some(uarmc) = self.ill_fitting_cloak(uptr) {
            let cloak = self.cloak_simple_name(Some(uarmc));
            let line = if whirly {
                Line::CloakFalls(cloak)
            } else {
                Line::ShrinkOutOf(cloak)
            };
            self.form_line(line, events);
            self.cloak_off(events);
            self.dropp(uarmc, events);
        }
        if let Some(uarmu) = self.worn.uarmu {
            let line = if whirly {
                Line::SeepThroughShirt
            } else {
                Line::TooSmallForShirt
            };
            self.form_line(line, events);
            self.setworn_said(None, nethacked_data::WornMask::W_ARMU, events);
            self.dropp(uarmu, events);
        }
    }

    // C: part of polyself.c break_armor
    fn horns_meet_helmet(&mut self, uptr: &MonsterDef, events: &mut Vec<GameEvent>) {
        let Some(uarmh) = self.worn.uarmh else {
            return;
        };
        if self.is_flimsy(uarmh) && !self.donning(uarmh) {
            let helmet = self.yname_observe(uarmh);
            self.form_line(Line::HornsPierce(num_horns(uptr) == 1, &helmet), events);
        } else {
            self.helmet_falls(uarmh, events);
        }
    }

    // C: part of polyself.c break_armor
    fn helmet_falls(&mut self, uarmh: ItemId, events: &mut Vec<GameEvent>) {
        self.interrupt_donning(uarmh);
        let surface = self.surface(self.hero_coord());
        let line = Line::HelmetFalls(self.helm_simple_name(uarmh), surface);
        self.form_line(line, events);
        self.helmet_off(events);
        self.dropp(uarmh, events);
    }

    /// `break_armor` of a form with no hands, or a very small one.
    // C: part of polyself.c break_armor
    fn lose_hand_armor(&mut self, events: &mut Vec<GameEvent>) {
        if let Some(uarmg) = self.worn.uarmg {
            self.interrupt_donning(uarmg);
            // Drop weapon along with gloves
            let weapon = self.uwep().is_some();
            self.form_line(Line::DropGloves { weapon }, events);
            self.drop_weapon(false, events);
            self.gloves_off(events); // ends Glib too
            self.dropp(uarmg, events);
        }
        if let Some(uarms) = self.worn.uarms {
            self.form_line(Line::ShieldLost, events);
            self.shield_off();
            self.dropp(uarms, events);
        }
        if let Some(uarmh) = self.worn.uarmh {
            self.helmet_falls(uarmh, events);
        }
    }

    /// C `drop_weapon(alone)`: a form that cannot wield drops what the hero
    /// wields; `alone`, not with its gloves, says so. What is `in_use` its
    /// caller uses up.
    // C: polyself.c drop_weapon
    pub(super) fn drop_weapon(&mut self, alone: bool, events: &mut Vec<GameEvent>) {
        let Some(uwep) = self.uwep() else {
            return;
        };
        if alone && !self.cantwield() {
            if self.worn.twoweap && !self.could_twoweap() {
                self.untwoweapon(events);
            }
            return;
        }
        let uswapwep = self.uswapwep().filter(|_| self.worn.twoweap);
        let candropwep = self.canletgo(uwep, "", events);
        let candropswapwep = uswapwep.is_none_or(|swap| self.canletgo(swap, "", events));
        if alone {
            let mut which = self.sword_or_descr(uwep);
            if uswapwep.is_some_and(|swap| self.sword_or_descr(swap) != which) {
                which = "weapon".into();
            }
            if self.arena.items[uwep].quantity != 1 || uswapwep.is_some() {
                which = makeplural(&which);
            }
            let drop = candropwep && candropswapwep;
            self.form_line(
                Line::MustDrop {
                    drop,
                    which: &which,
                },
                events,
            );
        }
        if let Some(swap) = uswapwep {
            self.uswapwepgone();
            if candropswapwep && !self.arena.items[swap].obj.in_use {
                self.dropx(swap, events);
            }
        }
        self.uwepgone(events);
        if candropwep && !self.arena.items[uwep].obj.in_use {
            self.dropx(uwep, events);
        }
    }

    // C: part of polyself.c drop_weapon
    fn sword_or_descr(&self, id: ItemId) -> String {
        if self.is_sword(Some(id)) {
            return "sword".into();
        }
        let obj = self.weapon_obj(id);
        obj.map_or_else(String::new, |o| self.weapon_descr(&o))
    }

    /// C `Armor_gone()`: the worn suit is destroyed, or no armor of this
    /// form any more; it is not the hero's own doing.
    // C: do_wear.c Armor_gone
    pub(crate) fn armor_gone(&mut self, events: &mut Vec<GameEvent>) {
        let Some(uarm) = self.worn.uarm else {
            return;
        };
        let was_arti_light = self.arena.items[uarm].obj.lamplit && self.artifact_light(uarm);
        self.worn.takeoff.mask &= !nethacked_data::WornMask::W_ARM.bits();
        self.setnotworn_said(uarm, events);
        self.worn.takeoff.cancelled_don = false;
        if was_arti_light && !self.artifact_light(uarm) {
            self.end_artifact_light(uarm);
            if !self.blind() {
                let tobj = self.tobjnam_observe(uarm, Some("stop"));
                say(events, &Messages::stops_shining(&tobj, self.locale));
            }
        }
        self.dragon_armor_handling(Some(uarm), false, false, events);
    }
}
