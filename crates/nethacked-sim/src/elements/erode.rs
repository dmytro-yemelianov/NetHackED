//! C trap.c `erode_obj`, `grease_protect`, `acid_damage` and uhitm.c `erode_armor`.

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_data::{ItemKindId as K, WornMask};
use nethacked_i18n::{Erosion, Holder, Messages};
use nethacked_types::{Buc, DamageType, ItemClass};

use super::{ErodeResult, ErodeType, EF_DESTROY, EF_GREASE, EF_PAY, EF_VERBOSE, MAX_ERODE};
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

/// Who sees an erosion: C's `victim`, `uvictim`, `vismon` and `visobj`.
#[derive(Clone, Copy)]
struct Seen {
    victim: Option<ActorId>,
    uvictim: bool,
    vismon: bool,
    visobj: bool,
}

impl Seen {
    /// C `uvictim || vismon || visobj`.
    fn any(self) -> bool {
        self.uvictim || self.vismon || self.visobj
    }
}

/// What C erode_obj reads of the kind of erosion (trap.c:186-222).
struct Kind {
    vulnerable: bool,
    /// `oeroded`, else `oeroded2`.
    is_primary: bool,
    /// Grease can help.
    greasable: bool,
    words: Erosion,
    /// C `cost_type`, for the shop's bill.
    cost: i32,
}

impl SimulationWorld {
    /// C `carried(otmp) ? &youmonst : mcarried(otmp) ? otmp->ocarry : 0`.
    fn obj_carrier(&self, otmp: ItemId) -> Option<ActorId> {
        match self.arena.items[otmp].location {
            ItemLocation::CarriedBy(a) => Some(a),
            _ => None,
        }
    }

    /// C `vismon`: a monster other than the hero, seen.
    fn sees_holder(&self, victim: Option<ActorId>) -> bool {
        victim.is_some_and(|v| v != self.player_id && self.canseemon(&self.arena.actors[v]))
    }

    fn erode_seen(&self, otmp: ItemId) -> Seen {
        let victim = self.obj_carrier(otmp);
        let uvictim = victim == Some(self.player_id);
        let vismon = self.sees_holder(victim);
        let visobj = victim.is_none()
            && self.attack.bhitpos.is_some_and(|c| {
                let beside = c.chebyshev_distance(self.hero_coord()) <= 1;
                let under = beside && self.plight.uinwater; // C Underwater
                self.cansee(c) && (!self.is_pool(c) || under)
            });
        Seen {
            victim,
            uvictim,
            vismon,
            visobj,
        }
    }

    /// Says `line` of the holder: "Your", the seen monster's, or "The".
    fn say_holder(
        &self,
        seen: Seen,
        line: impl FnOnce(Holder) -> String,
        events: &mut Vec<GameEvent>,
    ) {
        let view = match (seen.uvictim, seen.vismon, seen.victim) {
            (false, true, Some(v)) => Some(self.monster_view(v)),
            _ => None,
        };
        let h = match (&view, seen.uvictim) {
            (_, true) => Holder::You,
            (Some(v), false) => Holder::Mon(v),
            (None, false) => Holder::Nobody,
        };
        say(events, &line(h));
    }

    /// C erode_obj (trap.c:186-222): `None` when what the hero wears keeps
    /// her object from fire or acid.
    fn erosion_kind(&mut self, otmp: ItemId, kind: ErodeType, uvictim: bool) -> Option<Kind> {
        let item = &self.arena.items[otmp];
        let dmg = self.damageable(item.class, self.otyp(otmp));
        let resisted = |w: &mut Self, ad| uvictim && w.inventory_resistance_check(ad) != 0;
        let (vulnerable, is_primary, greasable) = match kind {
            ErodeType::Burn if resisted(self, DamageType::Fire) => return None,
            ErodeType::Burn => (dmg.flammable, true, false),
            ErodeType::Rust => (dmg.rustprone, true, true),
            ErodeType::Rot => (dmg.rottable, false, false),
            ErodeType::Corrode if resisted(self, DamageType::Acid) => return None,
            ErodeType::Corrode => (dmg.corrodeable, false, true),
            ErodeType::Crack => (dmg.crackable, true, true),
        };
        Some(Kind {
            vulnerable,
            is_primary,
            greasable,
            words: kind.words(),
            cost: kind.cost_type(),
        })
    }

    /// C `erode_obj(otmp, ostr, type, ef_flags)` (trap.c:171): `otmp` burns,
    /// rusts, rots, corrodes or cracks one step, unless grease, proofing or a blessing
    /// saves it; at the worst it is destroyed with `EF_DESTROY`.
    // C: trap.c erode_obj
    pub fn erode_obj(
        &mut self,
        otmp: ItemId,
        ostr: Option<&str>,
        kind: ErodeType,
        ef_flags: u32,
        events: &mut Vec<GameEvent>,
    ) -> ErodeResult {
        let print = ef_flags & EF_VERBOSE != 0;
        let seen = self.erode_seen(otmp);
        let Some(k) = self.erosion_kind(otmp, kind, seen.uvictim) else {
            return ErodeResult::Nothing;
        };
        let mut name = ostr.map_or_else(|| self.cxname_observe(otmp), str::to_string);
        // typed: C's own test of the text, trap.c:243 erode_obj `!strncmpi(ostr, "the ", 4)`
        if seen.visobj && !(seen.uvictim || seen.vismon) && name.to_lowercase().starts_with("the ")
        {
            name = name[4..].to_string();
        }
        let words = kind.words();
        let item = &self.arena.items[otmp];
        if ef_flags & EF_GREASE != 0 && k.greasable && item.obj.greased {
            self.grease_protect(otmp, Some(&name), seen.victim, events);
            return ErodeResult::Greased;
        } else if !self.erosion_matters(item.class, self.otyp(otmp)) {
            return ErodeResult::Nothing;
        } else if !k.vulnerable || (item.proofed && item.obj.rknown) {
            if print && (seen.uvictim || seen.vismon) {
                let line = |h: Holder| Messages::not_affected_by(h, &name, words, self.locale);
                self.say_holder(seen, line, events);
            }
            return ErodeResult::Nothing;
        }
        let proofed = item.proofed;
        if proofed || (item.buc == Buc::Blessed && self.rnl(4) == 0) {
            if (print || proofed) && seen.any() {
                let line = |h: Holder| Messages::somehow_not_affected(h, &name, words, self.locale);
                self.say_holder(seen, line, events);
            }
            if proofed {
                self.arena.items[otmp].obj.rknown = true;
                // not modelled: update_inventory, frontends draw every step (M3)
            }
            return ErodeResult::Nothing;
        }
        self.erode_one_step(otmp, &name, &k, ef_flags, seen, events)
    }

    /// C erode_obj (trap.c:277-353): one step worse, destroyed, or "looks
    /// completely" so.
    fn erode_one_step(
        &mut self,
        otmp: ItemId,
        name: &str,
        k: &Kind,
        ef_flags: u32,
        seen: Seen,
        events: &mut Vec<GameEvent>,
    ) -> ErodeResult {
        let (words, locale) = (k.words, self.locale);
        let pay = (ef_flags & EF_PAY != 0).then_some(k.cost);
        let item = &self.arena.items[otmp];
        let erosion = if k.is_primary {
            item.erosion
        } else {
            item.obj.oeroded2
        };
        if erosion < MAX_ERODE {
            let adverb = if erosion + 1 == MAX_ERODE {
                2
            } else {
                u8::from(erosion != 0)
            };
            if seen.any() {
                let line = |h: Holder| Messages::erodes(h, name, words, adverb, locale);
                self.say_holder(seen, line, events);
            }
            if let Some(cost_type) = pay {
                self.costly_alteration(otmp, cost_type, events);
            }
            let item = &mut self.arena.items[otmp];
            match k.is_primary {
                true => item.erosion += 1,
                false => item.obj.oeroded2 += 1,
            }
            return ErodeResult::Damaged;
        } else if ef_flags & EF_DESTROY != 0 {
            self.erode_away(otmp, name, words, pay, seen, events);
            return ErodeResult::Destroyed;
        }
        if ef_flags & EF_VERBOSE != 0 && seen.any() {
            let blind = seen.uvictim && self.blind();
            let line = |h: Holder| Messages::looks_completely(h, name, words, blind, locale);
            self.say_holder(seen, line, events);
        }
        ErodeResult::Nothing
    }

    /// C erode_obj (trap.c:316-340): eroded to the end with `EF_DESTROY`,
    /// the object is gone.
    fn erode_away(
        &mut self,
        otmp: ItemId,
        name: &str,
        words: Erosion,
        pay: Option<i32>,
        seen: Seen,
        events: &mut Vec<GameEvent>,
    ) {
        self.arena.items[otmp].obj.in_use = true;
        if seen.any() {
            let line = |h: Holder| Messages::erodes_away(h, name, words, self.locale);
            self.say_holder(seen, line, events);
        }
        if let Some(cost_type) = pay {
            self.costly_alteration(otmp, cost_type, events);
        }
        // the hero's worn masks are in `self.worn`, a monster's on the object
        let worn = self.arena.items[otmp].obj.owornmask | self.worn.owornmask(otmp).bits();
        if worn != 0 {
            match seen.victim {
                Some(v) if v == self.player_id => self.remove_worn_item(otmp, true, events),
                Some(v) => self.extract_from_minvent(v, otmp, true, false, events),
                None => self.arena.items[otmp].obj.owornmask = 0,
            }
        }
        self.delobj(otmp, events);
    }

    /// C `grease_protect(otmp, ostr, victim)` (trap.c:360): the grease keeps
    /// the object whole and wears off half the time.
    // C: trap.c grease_protect
    pub(crate) fn grease_protect(
        &mut self,
        otmp: ItemId,
        ostr: Option<&str>,
        victim: Option<ActorId>,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let you = victim == Some(self.player_id);
        let vismon = self.sees_holder(victim);
        match ostr {
            Some(ostr) if you => {
                say(
                    events,
                    &Messages::protected_by_grease(Holder::You, ostr, self.locale),
                );
            }
            Some(ostr) if vismon => {
                let view = self.monster_view(victim.expect("a seen monster"));
                let text = Messages::protected_by_grease(Holder::Mon(&view), ostr, self.locale);
                say(events, &text);
            }
            None if you || vismon => {
                let are = self.yobjnam2_observe(otmp, Some(Messages::verb_are(self.locale)));
                say(events, &Messages::grease_protects(&are, self.locale));
            }
            _ => {}
        }
        if self.rn2(2) == 0 {
            self.arena.items[otmp].obj.greased = false;
            if self.obj_carrier(otmp) == Some(self.player_id) {
                say(events, Messages::grease_dissolves(self.locale));
                // not modelled: update_inventory, frontends draw every step (M3)
            }
            return true;
        }
        false
    }

    /// C `erode_armor(mdef, hurt)` (uhitm.c:126): a piece of armor at random
    /// erodes; a cloak goes before the suit and the suit before the shirt.
    // C: uhitm.c erode_armor
    pub fn erode_armor(&mut self, mdef: ActorId, hurt: ErodeType, events: &mut Vec<GameEvent>) {
        let mut try_slot = |w: &mut Self, mask: WornMask, flags: u32| -> Option<ErodeResult> {
            let target = w.which_armor(mdef, mask)?;
            let name = w.xname_observe(target);
            Some(w.erode_obj(target, Some(&name), hurt, flags, events))
        };
        loop {
            let one = match self.rn2(5) {
                0 => WornMask::W_ARMH,
                1 => {
                    let verbose = EF_GREASE | EF_VERBOSE;
                    for mask in [WornMask::W_ARMC, WornMask::W_ARM, WornMask::W_ARMU] {
                        if try_slot(self, mask, verbose).is_some() {
                            break;
                        }
                    }
                    break;
                }
                2 => WornMask::W_ARMS,
                3 => WornMask::W_ARMG,
                _ => WornMask::W_ARMF,
            };
            match try_slot(self, one, EF_GREASE) {
                None | Some(ErodeResult::Nothing) => continue,
                Some(_) => break,
            }
        }
    }

    /// C `acid_damage(obj)` (trap.c:4618): acid blanks a scroll and corrodes
    /// the rest.
    // C: trap.c acid_damage
    pub(crate) fn acid_damage(&mut self, obj: Option<ItemId>, events: &mut Vec<GameEvent>) {
        let Some(obj) = obj else { return };
        let victim = self.obj_carrier(obj);
        let vismon = self.sees_holder(victim);
        let you = victim == Some(self.player_id);
        if you && self.inventory_resistance_check(DamageType::Acid) != 0 {
            return;
        }
        let item = &self.arena.items[obj];
        if item.obj.greased {
            self.grease_protect(obj, None, victim, events);
        } else if item.class == ItemClass::Scroll && self.otyp(obj) != Some(K::SCR_BLANK_PAPER) {
            // MAIL_STRUCTURES is always defined (global.h:430): mail fades
            // without a word
            let mail = self.otyp(obj) == Some(K::SCR_MAIL);
            if !mail && !self.blind() && (you || vismon) {
                let plural = self.arena.items[obj].quantity != 1;
                let verb = Messages::verb_fade(plural, self.locale);
                let fades = self.aobjnam_observe(obj, Some(verb));
                let view = victim.filter(|_| !you).map(|v| self.monster_view(v));
                let h = view.as_ref().map_or(Holder::You, Holder::Mon);
                say(events, &Messages::scroll_fades(h, &fades, self.locale));
            }
            self.set_otyp(obj, K::SCR_BLANK_PAPER);
            let item = &mut self.arena.items[obj];
            item.enchantment = 0;
            item.obj.dknown = false;
        } else {
            self.erode_obj(
                obj,
                None,
                ErodeType::Corrode,
                EF_GREASE | EF_VERBOSE,
                events,
            );
        }
    }
}
