//! Throwing up and down: C `toss_up` and `hitfloor`.

use nethacked_arena::ItemId;
use nethacked_core::ac::ArmorSlot;
use nethacked_data::mondata::passes_rocks;
use nethacked_data::{ItemKindId as K, Material, MonsterSpeciesId};
use nethacked_i18n::{capitalize_first, Messages, TossUpHead};
use nethacked_types::{Coord, ItemClass, Tile, TrapType};

use super::flight::is_soft;
use super::Shot;
use crate::end::{EndHow, Killer};
use crate::events::GameEvent;
use crate::missile::hero::stone_missile;
use crate::potion::POTHIT_HERO_THROW;
use crate::weapon::WeaponObj;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `harmless_missile(obj)`: does not hurt whom it falls on.
    // C: dothrow.c harmless_missile
    pub(crate) fn harmless_missile(&self, obj: ItemId) -> bool {
        let item = &self.arena.items[obj];
        match self.otyp(obj) {
            // this list is fairly arbitrary
            Some(
                K::SLING
                | K::EUCALYPTUS_LEAF
                | K::KELP_FROND
                | K::SPRIG_OF_WOLFSBANE
                | K::FORTUNE_COOKIE
                | K::PANCAKE,
            ) => true,
            Some(K::RUBBER_HOSE | K::BAG_OF_TRICKS) => item.enchantment < 1,
            Some(K::SACK | K::OILSKIN_SACK | K::BAG_OF_HOLDING) => !self.has_contents(obj),
            // scrolls but not all paper objs
            _ => item.class == ItemClass::Scroll || self.material(obj) == Material::Cloth,
        }
    }

    /// An object thrown upward comes down on the hero's head. Not
    /// modelled: a potion's `potionhit`, a cream pie's or
    /// venom's blinding and "You've got it all over your face!" (M7).
    // C: dothrow.c toss_up
    pub(crate) fn toss_up(
        &mut self,
        obj: ItemId,
        hitsroof: bool,
        shot: &mut Shot,
        events: &mut Vec<GameEvent>,
    ) {
        let name = self.obj_name_observe(obj);
        let here = self.hero_coord();
        let ceiling = self.ceiling(here);
        let roofed = self.has_ceiling();
        if roofed && hitsroof && self.breaktest(obj) {
            say(
                events,
                &Messages::toss_up_breaks(name.obj(), ceiling, self.locale),
            );
            self.breakmsg(obj, !self.blind(), events);
            shot.thrown = None;
            // crackable armor will usually stay whole
            if !self.breakobj(obj, here, true, true, events) {
                self.hitfloor(obj, false, events);
            }
            return;
        }
        say(
            events,
            &Messages::toss_up_falls(name.obj(), roofed.then_some(hitsroof), ceiling, self.locale),
        );
        let Some(wobj) = self.weapon_obj(obj) else {
            return;
        };
        shot.thrown = None;
        if wobj.class == ItemClass::Potion {
            self.potionhit(self.player_id, obj, POTHIT_HERO_THROW, events);
        } else if self.breaktest(obj) {
            self.toss_up_breaks(obj, &wobj, events);
        } else if self.harmless_missile(obj) {
            say(
                events,
                &Messages::toss_up_head(TossUpHead::DoesntHurt, self.locale),
            );
            self.hitfloor(obj, false, events);
        } else {
            self.toss_up_hits_head(obj, &wobj, events);
        }
    }

    /// A breakable object breaks on the hero's head (dothrow.c:1290-1335):
    /// a cockatrice egg stones her, a pie or venom covers her face and may
    /// blind her.
    // C: dothrow.c toss_up
    fn toss_up_breaks(&mut self, obj: ItemId, wobj: &WeaponObj, events: &mut Vec<GameEvent>) {
        let here = self.hero_coord();
        let petrifier = self.toss_up_petrifier(obj);
        let face = matches!(wobj.otyp, Some(K::CREAM_PIE | K::BLINDING_VENOM));
        // need to check for blindness result prior to destroying obj
        let blindinc = match face && self.can_blnd_obj(self.player_id, obj) {
            true => self.rnd(25),
            false => 0,
        };
        self.breakmsg(obj, !self.blind(), events);
        let gone = self.breakobj(obj, here, true, true, events);
        let egg = petrifier && wobj.otyp == Some(K::EGG);
        if egg && !self.stone_resistance() && !self.stone_golem_instead(events) {
            self.toss_up_petrify(if gone { None } else { Some(obj) }, events);
            return;
        }
        if face || wobj.otyp == Some(K::EGG) {
            say(events, Messages::toss_up_face(self.locale));
            if blindinc > 0 {
                if wobj.otyp == Some(K::BLINDING_VENOM) && !self.blind() {
                    say(events, Messages::toss_up_blinds(self.locale));
                }
                self.plight.ucreamed += blindinc;
                let xtime = self
                    .hero
                    .afflictions
                    .transient
                    .blinded
                    .saturating_add(blindinc);
                self.make_blinded(xtime, false, events);
                if !self.blind() {
                    say(events, Messages::vision_quickly_clears(self.locale));
                }
            }
        }
        if !gone {
            self.hitfloor(obj, false, events);
        }
    }

    /// C `petrifier`: a cockatrice corpse or egg.
    fn toss_up_petrifier(&self, obj: ItemId) -> bool {
        let Some(item) = self.arena.items.get(obj) else {
            return false;
        };
        let otyp = self.weapon_obj(obj).and_then(|o| o.otyp);
        matches!(otyp, Some(K::EGG | K::CORPSE))
            && self.corpse_def(item).and_then(|d| d.id).is_some_and(|id| {
                matches!(
                    id,
                    MonsterSpeciesId::COCKATRICE | MonsterSpeciesId::CHICKATRICE
                )
            })
    }

    /// "You turn to stone.", killed by "elementary physics" (dothrow.c:
    /// 1302-1307, 1399-1408); what is left of `obj` drops.
    // C: dothrow.c toss_up
    fn toss_up_petrify(&mut self, obj: Option<ItemId>, events: &mut Vec<GameEvent>) {
        if let Some(h) = self.worn_in(ArmorSlot::Helmet) {
            let helm = if self.hard_helmet(h) { "helm" } else { "hat" };
            say(events, &Messages::helm_fails(helm, self.locale));
        }
        say(events, Messages::toss_up_stoned(self.locale));
        if let Some(obj) = obj {
            self.dropy(obj, events); // bypass most of hitfloor()
        }
        events.extend(self.end_game(EndHow::Stoning, Killer::by("elementary physics")));
    }

    /// C `hard_helmet(obj)`: metal, or crackable glass.
    pub(crate) fn hard_helmet(&self, h: ItemId) -> bool {
        self.weapon_obj(h).is_some_and(|h| {
            (Material::Iron..=Material::Mithril).contains(&h.material)
                || h.material == Material::Glass
        })
    }

    /// The falling object hits the hero (dothrow.c:1340-1424).
    // C: part of dothrow.c toss_up
    fn toss_up_hits_head(&mut self, obj: ItemId, wobj: &WeaponObj, events: &mut Vec<GameEvent>) {
        let is_silver = wobj.material == Material::Silver;
        let me = self.hero_target();
        let helmet = self.worn_in(ArmorSlot::Helmet);
        let hard = helmet.is_some_and(|h| self.hard_helmet(h));
        let less_damage = hard && (!is_silver || !me.hates_silver);
        let stony = stone_missile(wobj.material, wobj.class);
        let mut harmless = stony && self.youmonst_data().is_some_and(passes_rocks);
        let (dmg, artimsg) = self.toss_up_damage((obj, wobj), harmless, less_damage, events);
        let petrifier = self.toss_up_petrifier(obj);
        if helmet.is_some() && harmless {
            // stone missile against hero in xorn form would have been
            // harmless, but hitting a worn helmet negates that
            let helm = if hard { "helm" } else { "hat" };
            let line = Messages::toss_up_head(TossUpHead::Unfortunately(helm), self.locale);
            say(events, &line);
            harmless = false;
        } else if helmet.is_some() {
            let quiet = (artimsg, !petrifier);
            self.toss_up_helmet_line(hard, quiet, less_damage, dmg, events);
        } else if petrifier && !self.stone_resistance() && !self.stone_golem_instead(events) {
            self.toss_up_petrify(Some(obj), events);
            return;
        }
        if is_silver && me.hates_silver {
            say(
                events,
                &Messages::toss_up_head(TossUpHead::SilverSears, self.locale),
            );
        }
        if harmless {
            let what = capitalize_first(&self.thesimpleoname(obj));
            let line = Messages::toss_up_head(TossUpHead::HitsHarmlessly(&what), self.locale);
            say(events, &line);
        }
        self.hitfloor(obj, true, events);
        if !harmless {
            self.losehp(dmg, Killer::an("falling object"), events);
        }
    }

    /// What the falling object does to her, and whether an artifact has said
    /// its line.
    // C: part of dothrow.c toss_up
    fn toss_up_damage(
        &mut self,
        (obj, wobj): (ItemId, &WeaponObj),
        harmless: bool,
        less_damage: bool,
        events: &mut Vec<GameEvent>,
    ) -> (i32, bool) {
        let is_silver = wobj.material == Material::Silver;
        let me = self.hero_target();
        let mut dmg = self.dmgval(wobj, &me);
        let mut artimsg = false;
        if wobj.artifact.is_some() && !harmless {
            // need a fake die roll here; rn1(18,2) avoids 1 and 20
            let (you, dieroll) = (self.player_id, self.rn1(18, 2));
            artimsg = self.artifact_hit(None, you, obj, &mut dmg, dieroll, events);
        }
        if dmg == 0 {
            dmg = (wobj.owt as i32 + 99) / 100;
            dmg = if dmg <= 1 {
                1
            } else {
                self.rnd(dmg as u32) as i32
            }
            .min(6);
            if wobj.blessed && self.mon_hates_blessings(self.player_id) {
                dmg += self.rnd(4) as i32;
            }
            if is_silver && me.hates_silver {
                dmg += self.rnd(20) as i32;
            }
        }
        if dmg > 1 && less_damage {
            dmg = 1;
        }
        if dmg > 0 {
            dmg += self.progress.udaminc;
        }
        // beware negative rings of increase damage
        dmg = dmg.max(0);
        if self.half_physical_damage() {
            dmg = (dmg + 1) / 2;
        }
        (dmg, artimsg)
    }

    /// The helmet's line when the object hits it (dothrow.c:1385-1395).
    fn toss_up_helmet_line(
        &mut self,
        hard: bool,
        (artimsg, not_petrifier): (bool, bool),
        less_damage: bool,
        dmg: i32,
        events: &mut Vec<GameEvent>,
    ) {
        let hp = self
            .arena
            .actors
            .get(self.player_id)
            .map_or(0, |p| p.hp as i32);
        if less_damage && dmg < hp {
            if !artimsg {
                let line = Messages::toss_up_head(TossUpHead::HardHelmet, self.locale);
                say(events, &line);
            }
        } else if not_petrifier {
            let helm = if hard { "helm" } else { "hat" };
            say(
                events,
                &Messages::toss_up_head(TossUpHead::NoProtect(helm), self.locale),
            );
        }
    }

    /// An object lands at the hero's feet, or in the engulfer she is inside.
    // C: dothrow.c hitfloor
    pub(crate) fn hitfloor(&mut self, obj: ItemId, verbosely: bool, events: &mut Vec<GameEvent>) {
        let here = self.hero_coord();
        let tile = self.level.get_tile(here).clone();
        if is_soft(&tile) || self.plight.uinwater || self.plight.uswallow {
            self.dropy(obj, events);
            return;
        }
        let altar = matches!(tile, Tile::Altar { .. });
        if altar {
            self.doaltarobj(obj, events);
        } else if verbosely {
            let verb = if self.weapon_obj(obj).and_then(|o| o.otyp) == Some(K::WAN_STRIKING) {
                "strike"
            } else {
                "hit"
            };
            let name = self.obj_name_observe(obj);
            let line = Messages::hits_surface(
                name.obj(),
                name.whose(),
                verb,
                self.floor_or_edge(here),
                self.locale,
            );
            say(events, &line);
        }
        if self.hero_breaks(obj, here, events) {
            return;
        }
        if self.ship_object(obj, here, false, events) {
            return;
        }
        self.dropz(obj, true, events);
    }

    /// `hitfloor`'s surface: a seen trap might keep the object where it is.
    // C: dothrow.c hitfloor
    fn floor_or_edge(&self, at: Coord) -> &'static str {
        let trap = self.level.traps.get(&at).filter(|t| t.tseen);
        match trap.map(|t| t.trap_type) {
            Some(TrapType::TrapDoor) => "trap door",
            Some(TrapType::Hole) => "edge of the hole",
            Some(TrapType::Pit | TrapType::SpikedPit) => "edge of the pit",
            _ => self.surface(at),
        }
    }
}
