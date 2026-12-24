//! Boots, gloves and helmets going on and off: C do_wear.c
//! `Boots_on`/`_off`, `Gloves_on`/`_off`, `Helmet_on`/`_off`, `adj_abon`,
//! `toggle_stealth`, `toggle_displacement` and `wielding_corpse`; polyself.c
//! `float_vs_flight`; attrib.c `uchangealign` for the helm.

use nethacked_arena::ItemId;
use nethacked_core::peace::{adjalign, alignlim};
use nethacked_data::props::intrinsic::{FROMOUTSIDE, I_SPECIAL, TIMEOUT};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId, Prop, RoleId, WornMask};
use nethacked_i18n::objnam::Cxn;
use nethacked_i18n::Messages;
use nethacked_types::{Alignment, ItemClass};

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::sight::UTrapType;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `Boots_on`.
    // C: do_wear.c Boots_on
    pub(crate) fn boots_on(&mut self, events: &mut Vec<GameEvent>) {
        let Some(uarmf) = self.worn.uarmf else {
            return;
        };
        let oldprop = self.oldprop(uarmf, WornMask::W_ARMF);
        match self.otyp(uarmf) {
            // not modelled: gw.wasinwater, by which boots that lifted her out of
            // the water while she put them on become known (M7)
            Some(K::WATER_WALKING_BOOTS) if self.plight.uinwater => {
                self.spoteffects_here(true, events);
            }
            Some(K::SPEED_BOOTS) => {
                let hfast = self.uprop(Prop::Fast).intrinsic;
                if oldprop == 0 && hfast & TIMEOUT == 0 {
                    self.makeknown(K::SPEED_BOOTS);
                    say(events, Messages::speed_up(true, hfast != 0, self.locale));
                }
            }
            Some(K::ELVEN_BOOTS) => self.toggle_stealth(uarmf, oldprop, true, events),
            Some(K::FUMBLE_BOOTS) => {
                if oldprop == 0 && self.uprop(Prop::Fumbling).intrinsic & !TIMEOUT == 0 {
                    let n = self.rnd(20) as i32;
                    self.incr_itimeout(Prop::Fumbling, n);
                }
            }
            Some(K::LEVITATION_BOOTS) => {
                let lev = self.uprop(Prop::Levitation);
                if oldprop == 0 && lev.intrinsic == 0 && lev.blocked & FROMOUTSIDE == 0 {
                    self.set_known(uarmf);
                    self.makeknown(K::LEVITATION_BOOTS);
                    self.float_up(events);
                    if self.levitation() {
                        self.spoteffects_here(false, events); // for sink effect
                    }
                } else {
                    self.float_vs_flight();
                }
            }
            // C LOW_BOOTS, IRON_SHOES, HIGH_BOOTS, JUMPING_BOOTS, KICKING_BOOTS
            _ => {}
        }
        // boots' +/- evident because of status line AC
        self.set_known(uarmf);
    }

    /// C `Boots_off`.
    // C: do_wear.c Boots_off
    pub(crate) fn boots_off(&mut self, events: &mut Vec<GameEvent>) {
        self.boots_off_in(false, events);
    }

    /// [`Self::boots_off`], `in_lava_effects` being C's
    /// `iflags.in_lava_effects`: the lava burns them off, and she is already
    /// falling.
    // C: do_wear.c Boots_off
    pub(crate) fn boots_off_in(&mut self, in_lava_effects: bool, events: &mut Vec<GameEvent>) {
        let Some(otmp) = self.worn.uarmf else {
            return;
        };
        let otyp = self.otyp(otmp);
        let oldprop = self.oldprop(otmp, WornMask::W_ARMF);
        self.worn.takeoff.mask &= !WornMask::W_ARMF.bits();
        self.setworn(None, WornMask::W_ARMF);
        let cancelled = self.worn.takeoff.cancelled_don;
        match otyp {
            Some(K::SPEED_BOOTS) => {
                if !self.very_fast() && !cancelled {
                    self.makeknown(K::SPEED_BOOTS);
                    say(
                        events,
                        Messages::slow_down_timeout(self.fast(), self.locale),
                    );
                }
            }
            Some(K::WATER_WALKING_BOOTS) if !cancelled && !in_lava_effects => {
                self.water_walking_ends(events);
            }
            Some(K::ELVEN_BOOTS) => self.toggle_stealth(otmp, oldprop, false, events),
            Some(K::FUMBLE_BOOTS) => {
                if oldprop == 0 && self.uprop(Prop::Fumbling).intrinsic & !TIMEOUT == 0 {
                    let w = self.hero_props.get_mut(Prop::Fumbling);
                    (w.intrinsic, w.extrinsic) = (0, 0);
                }
            }
            Some(K::LEVITATION_BOOTS) => {
                let lev = self.uprop(Prop::Levitation);
                if oldprop == 0
                    && lev.intrinsic == 0
                    && lev.blocked & FROMOUTSIDE == 0
                    && !cancelled
                {
                    if !in_lava_effects {
                        self.float_down(0, 0, events);
                    }
                    self.makeknown(K::LEVITATION_BOOTS);
                } else {
                    self.float_vs_flight();
                }
            }
            _ => {}
        }
        self.worn.takeoff.cancelled_don = false;
    }

    /// C `float_vs_flight`: levitation blocks flying (`BFlying`'s
    /// `I_SPECIAL`), and being stuck in the floor blocks both.
    // C: polyself.c float_vs_flight
    pub(crate) fn float_vs_flight(&mut self) {
        let stuck_in_floor = self.plight.utrap > 0 && self.plight.utraptype != UTrapType::Pit;
        let has = |w: &Self, p| w.uprop(p).intrinsic != 0 || w.uprop(p).extrinsic != 0;
        // floating overrides flight; being trapped overrides both
        let levitating = has(self, Prop::Levitation);
        let flying = has(self, Prop::Flying);
        let mut block = |p, blocks| {
            let blocked = &mut self.hero_props.get_mut(p).blocked;
            *blocked = match blocks {
                true => *blocked | I_SPECIAL,
                false => *blocked & !I_SPECIAL,
            };
        };
        block(Prop::Flying, levitating || (flying && stuck_in_floor));
        block(Prop::Levitation, levitating && stuck_in_floor);
        // not modelled: steed_vs_stealth (M7)
    }

    /// C `Gloves_on`.
    // C: do_wear.c Gloves_on
    #[allow(clippy::ptr_arg)] // every `_on` takes the lines; C Gloves_on says none
    pub(crate) fn gloves_on(&mut self, _events: &mut Vec<GameEvent>) {
        let Some(uarmg) = self.worn.uarmg else {
            return;
        };
        let oldprop = self.oldprop(uarmg, WornMask::W_ARMG);
        match self.otyp(uarmg) {
            Some(K::GAUNTLETS_OF_FUMBLING) => {
                if oldprop == 0 && self.uprop(Prop::Fumbling).intrinsic & !TIMEOUT == 0 {
                    let n = self.rnd(20) as i32;
                    self.incr_itimeout(Prop::Fumbling, n);
                }
            }
            Some(K::GAUNTLETS_OF_DEXTERITY) => {
                let spe = self.spe(uarmg);
                self.adj_abon(uarmg, spe);
            }
            // its Str is acurr's
            Some(K::GAUNTLETS_OF_POWER) => self.makeknown(K::GAUNTLETS_OF_POWER),
            // C LEATHER_GLOVES
            _ => {}
        }
        // gloves' +/- evident because of status line AC
        self.set_known(uarmg);
    }

    /// C `Gloves_off`.
    // C: do_wear.c Gloves_off
    pub(crate) fn gloves_off(&mut self, events: &mut Vec<GameEvent>) {
        let Some(gloves) = self.worn.uarmg else {
            return;
        };
        let oldprop = self.oldprop(gloves, WornMask::W_ARMG);
        // not modelled: uarmg->in_use, the engine has no such bit (M7)
        let on_purpose = !self.attack.mon_moving;
        self.worn.takeoff.mask &= !WornMask::W_ARMG.bits();
        match self.otyp(gloves) {
            Some(K::GAUNTLETS_OF_FUMBLING) => {
                if oldprop == 0 && self.uprop(Prop::Fumbling).intrinsic & !TIMEOUT == 0 {
                    let w = self.hero_props.get_mut(Prop::Fumbling);
                    (w.intrinsic, w.extrinsic) = (0, 0);
                }
            }
            Some(K::GAUNTLETS_OF_POWER) => self.makeknown(K::GAUNTLETS_OF_POWER),
            Some(K::GAUNTLETS_OF_DEXTERITY) if !self.worn.takeoff.cancelled_don => {
                let spe = self.spe(gloves);
                self.adj_abon(gloves, -spe);
            }
            _ => {}
        }
        self.setworn(None, WornMask::W_ARMG);
        self.worn.takeoff.cancelled_don = false;
        self.encumber_msg(events);
        if self.uprop(Prop::Glib).intrinsic != 0 {
            // C make_glib(0)
            self.set_itimeout(Prop::Glib, 0);
        }
        self.wielding_corpse(self.worn.uwep, Some(gloves), on_purpose, events);
        if self.worn.twoweap {
            self.wielding_corpse(self.worn.uswapwep, Some(gloves), on_purpose, events);
        }
    }

    /// The object's enchantment (C `obj->spe`).
    pub(crate) fn spe(&self, obj: ItemId) -> i32 {
        self.arena
            .items
            .get(obj)
            .map_or(0, |i| i32::from(i.enchantment))
    }

    /// C `adj_abon(otmp, delta)`: gauntlets of dexterity give Dex, the helm
    /// of brilliance Int and Wis.
    // C: do_wear.c adj_abon
    pub(crate) fn adj_abon(&mut self, otmp: ItemId, delta: i32) {
        let otyp = self.otyp(otmp);
        if self.worn.uarmg == Some(otmp) && otyp == Some(K::GAUNTLETS_OF_DEXTERITY) && delta != 0 {
            self.makeknown(K::GAUNTLETS_OF_DEXTERITY);
            self.progress.abon[Attr::Dex.index()] += delta;
        }
        if self.worn.uarmh == Some(otmp) && otyp == Some(K::HELM_OF_BRILLIANCE) && delta != 0 {
            self.makeknown(K::HELM_OF_BRILLIANCE);
            self.progress.abon[Attr::Int.index()] += delta;
            self.progress.abon[Attr::Wis.index()] += delta;
        }
        // not modelled: disp.botl, the status line is drawn every step
    }

    /// C `Helmet_on`.
    // C: do_wear.c Helmet_on
    pub(crate) fn helmet_on(&mut self, events: &mut Vec<GameEvent>) {
        let Some(uarmh) = self.worn.uarmh else {
            return;
        };
        let wizard = self.role_id == Some(RoleId::Wizard);
        match self.otyp(uarmh) {
            Some(K::FEDORA) if self.role_id == Some(RoleId::Archaeologist) => self.change_luck(1),
            Some(K::HELM_OF_BRILLIANCE) => {
                let spe = self.spe(uarmh);
                self.adj_abon(uarmh, spe);
            }
            Some(K::CORNUTHAUM) => {
                self.progress.abon[Attr::Cha.index()] += if wizard { 1 } else { -1 };
                self.makeknown(K::CORNUTHAUM);
            }
            Some(K::HELM_OF_OPPOSITE_ALIGNMENT) => {
                self.set_known(uarmh);
                let new = match self.hero_alignment() {
                    Alignment::Lawful => Alignment::Chaotic,
                    Alignment::Chaotic => Alignment::Lawful,
                    // not modelled: uarmh->o_id % 2; a neutral hero turns lawful
                    _ => Alignment::Lawful,
                };
                self.uchangealign_helm(new, true, events);
                // C falls through into DUNCE_CAP
                self.dunce_cap_on(uarmh, events);
            }
            Some(K::DUNCE_CAP) => self.dunce_cap_on(uarmh, events),
            // C HELMET, DENTED_POT, ELVEN_LEATHER_HELM, DWARVISH_IRON_HELM, ORCISH_HELM, HELM_OF_TELEPATHY; HELM_OF_CAUTION's see_monsters (drawn every step)
            _ => {}
        }
        // helmet's +/- evident because of status line AC
        self.set_known(uarmh);
    }

    /// C `Helmet_on`'s `DUNCE_CAP` case (the helm of opposite alignment
    /// falls into it): the cap curses itself.
    fn dunce_cap_on(&mut self, uarmh: ItemId, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        if !self.is_cursed(uarmh) {
            // Tobjnam (do_wear.c:478, 480) names it, blind or not
            self.observe_for_name(uarmh);
            let text = Messages::dunce_cap_curses(&self.the_xname(uarmh), self.blind(), loc);
            say(events, &text);
            // C curse(uarmh): a helm is no coin, light, bag, figurine or book
            if let Some(item) = self.arena.items.get_mut(uarmh) {
                item.buc = nethacked_types::Buc::Cursed;
            }
            if self.blind() {
                self.set_bknown(uarmh, false); // lose bknown if previously set
            } else if self.role_named("Priest") {
                self.set_bknown(uarmh, true);
            }
        }
        if self.hallucination() {
            say(events, Messages::dunce_cap_feel(true, false, loc));
        } else if self.otyp(uarmh) == Some(K::DUNCE_CAP) {
            let p = &self.progress;
            let i = Attr::Int.index();
            let corner = self.acurr(Attr::Int) <= p.attr_base[i] + p.abon[i] + p.atemp[i];
            say(events, Messages::dunce_cap_feel(false, corner, loc));
        } else {
            self.makeknown(K::HELM_OF_OPPOSITE_ALIGNMENT);
        }
    }

    /// C `Helmet_off`.
    // C: do_wear.c Helmet_off
    pub(crate) fn helmet_off(&mut self, events: &mut Vec<GameEvent>) {
        let Some(uarmh) = self.worn.uarmh else {
            return;
        };
        self.worn.takeoff.mask &= !WornMask::W_ARMH.bits();
        let cancelled = self.worn.takeoff.cancelled_don;
        let wizard = self.role_id == Some(RoleId::Wizard);
        match self.otyp(uarmh) {
            Some(K::FEDORA) if self.role_id == Some(RoleId::Archaeologist) => self.change_luck(-1),
            Some(K::CORNUTHAUM) if !cancelled => {
                self.progress.abon[Attr::Cha.index()] += if wizard { -1 } else { 1 };
            }
            Some(K::HELM_OF_TELEPATHY | K::HELM_OF_CAUTION) => {
                self.setworn(None, WornMask::W_ARMH);
                // C see_monsters: the frontends draw every step
                return;
            }
            Some(K::HELM_OF_BRILLIANCE) if !cancelled => {
                let spe = self.spe(uarmh);
                self.adj_abon(uarmh, -spe);
            }
            Some(K::HELM_OF_OPPOSITE_ALIGNMENT) => {
                let base = self.worn.takeoff.ualignbase.take();
                let base = base.unwrap_or_else(|| self.hero_alignment());
                self.uchangealign_helm(base, false, events);
            }
            _ => {}
        }
        self.setworn(None, WornMask::W_ARMH);
        self.worn.takeoff.cancelled_don = false;
    }

    /// C `uchangealign(newalign, A_CG_HELM_ON or A_CG_HELM_OFF)`.
    // C: part of uchangealign (attrib.c)
    fn uchangealign_helm(&mut self, new: Alignment, on: bool, events: &mut Vec<GameEvent>) {
        let old = self.hero_alignment();
        self.divine_protection = 0;
        if on {
            self.worn.takeoff.ualignbase = Some(old);
        }
        if let Some(hero) = self.arena.actors.get_mut(self.player_id) {
            hero.alignment = new;
        }
        let halluc = self.hallucination();
        if on {
            let lim = alignlim(self.scheduler.turn);
            self.alignment_record = adjalign(self.alignment_record, -7, lim);
            say(events, Messages::helm_mind(true, halluc, self.locale));
            let xtime = self.rn1(2, 3) as u32;
            self.make_confused(xtime, false, events);
            // C summon_furies when rn2(50) < u.ualign.abuse; abuse is not tracked and reads 0 (M8)
            let _ = self.rn2(50);
        } else {
            say(events, Messages::helm_mind(false, halluc, self.locale));
        }
        if new != old {
            self.alignment_record = 0;
            // not modelled: retouch_equipment (M7)
        }
    }

    /// C `change_luck(n)`.
    // C: attrib.c change_luck
    pub(crate) fn change_luck(&mut self, n: i32) {
        self.player_luck = nethacked_core::mines::clamp_luck(self.player_luck + n);
    }

    /// C `toggle_stealth(obj, oldprop, on)`: elven boots and cloak (and the
    /// ring of stealth) say when stealth comes or goes.
    // C: do_wear.c toggle_stealth
    pub(crate) fn toggle_stealth(
        &mut self,
        obj: ItemId,
        oldprop: u32,
        on: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let t = &self.worn.takeoff;
        if if on { t.initial_don } else { t.cancelled_don } {
            return;
        }
        let w = self.uprop(Prop::Stealth);
        if oldprop == 0 && w.intrinsic == 0 && w.blocked == 0 {
            if self.otyp(obj) == Some(K::RIN_STEALTH) {
                self.learnring(obj, true);
            } else {
                self.makeknown_obj(obj); // elven cloak or elven boots
            }
            let boots = self.oclass(obj) == Some(ItemClass::Armor) && self.worn.uarmf == Some(obj);
            let airborne = self.levitation() || self.flying();
            // not modelled: a steed's "and <steed> are noisy" (M7)
            say(
                events,
                Messages::stealth_toggled(on, boots, airborne, self.locale),
            );
        }
    }

    /// C `toggle_displacement(obj, oldprop, on)`.
    // C: do_wear.c toggle_displacement
    pub(crate) fn toggle_displacement(
        &mut self,
        obj: ItemId,
        oldprop: u32,
        on: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let t = &self.worn.takeoff;
        if if on { t.initial_don } else { t.cancelled_don } {
            return;
        }
        let w = self.uprop(Prop::Displaced);
        // not modelled: Detect_monsters and Unblind_telepat sight (M7)
        let sees = (!self.blind() && !self.plight.uswallow && !self.invisible())
            || self.unblind_telepat()
            || (self.blind_telepat() && self.blind());
        if oldprop == 0 && w.intrinsic == 0 && w.blocked == 0 && sees {
            self.makeknown_obj(obj);
            say(events, Messages::displacement_toggled(on, self.locale));
        }
    }

    /// C `wielding_corpse(obj, how, voluntary)`: a cockatrice corpse in a
    /// bare hand stones the hero.
    // C: do_wear.c wielding_corpse
    pub(crate) fn wielding_corpse(
        &mut self,
        obj: Option<ItemId>,
        how: Option<ItemId>,
        voluntary: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let Some(obj) = obj.filter(|o| self.otyp(*o) == Some(K::CORPSE)) else {
            return;
        };
        let w = &self.worn;
        if w.uarmg.is_some() || (Some(obj) != w.uwep && (Some(obj) != w.uswapwep || !w.twoweap)) {
            return;
        }
        // C touch_petrifies(&mons[obj->corpsenm])
        let species = self.arena.items.get(obj).and_then(|i| self.corpse_def(i));
        let petrifies = species.is_some_and(|m| {
            m.id == Some(MonsterSpeciesId::COCKATRICE)
                || m.id == Some(MonsterSpeciesId::CHICKATRICE)
        });
        if !petrifies || self.stone_resistance() {
            return;
        }
        let gloves = how.filter(|h| self.worn_gloves_kind(*h));
        // C corpse_xname(obj, NULL, CXN_ARTICLE) (do_wear.c:625)
        let article = Cxn {
            article: true,
            ..Cxn::default()
        };
        let corpse = self.corpse_xname(obj, "", article);
        say(
            events,
            &Messages::wielding_corpse_bare(gloves.is_some(), &corpse, self.locale),
        );
        let hbuf = match how {
            Some(h) => {
                let verb = if voluntary { "removing" } else { "losing" };
                let what = match gloves {
                    Some(g) => self.gloves_simple_name(Some(g)).to_string(),
                    // strsubst(simpleonames(how), "set of ", "") (do_wear.c:632)
                    None => self.simpleonames(h).replacen("set of ", "", 1),
                };
                format!("{verb} {what}")
            }
            None => "resistance timing out".to_string(),
        };
        let killer = format!("{hbuf} while wielding {}", self.killer_xname_observe(obj));
        self.instapetrify(&killer, events);
        if !self.stone_resistance() {
            self.remove_worn_item(obj, events);
        }
    }

    /// C `is_gloves(how)`.
    fn worn_gloves_kind(&self, obj: ItemId) -> bool {
        self.armcat(obj) == Some(nethacked_core::ac::ArmorSlot::Gloves)
    }
}
