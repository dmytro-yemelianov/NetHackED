//! Light and darkness around the hero (read.c `litroom`, zap.c
//! `lightdamage`, uhitm.c `light_hits_gremlin`).

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::mondata::{digests, is_whirly};
use nethacked_data::{DamageType, ItemKindId as K, MonsterSpeciesId as M};
use nethacked_i18n::monnam::monnam_cap;
use nethacked_i18n::{LitField, Messages};
use nethacked_types::{Buc, Coord, ItemClass, Tile};

use crate::end::Killer;
use crate::events::GameEvent;
use crate::mdeath::KilledHow;
use crate::trap::parts::{mbodypart, Part};
use crate::world::{maybe_half_phys, say, KillerFormat, SimulationWorld};

impl SimulationWorld {
    /// C `litroom(on, obj)`: the scroll, the spell's book or the wand `obj`
    /// lights the place around her; without `on` it goes dark.
    // C: read.c litroom
    pub(crate) fn litroom(&mut self, on: bool, obj: Option<ItemId>, events: &mut Vec<GameEvent>) {
        let blessed_effect = obj.is_some_and(|o| {
            let item = &self.arena.items[o];
            item.class == ItemClass::Scroll && item.buc == Buc::Blessed
        });
        let no_op = self.plight.uswallow || self.plight.uinwater || self.is_waterlevel();
        if on {
            self.light_comes(blessed_effect, no_op, events);
        } else {
            self.lights_go_out(events);
        }
        if no_op {
            return;
        }
        // keeps her from remembering a ball and chain out of sight
        let moves_bc = self.punished() && !on && !self.blind();
        if moves_bc {
            self.move_bc_in_place(true, events);
        }
        let gremlins = self.litroom_area(on, obj, blessed_effect, events);
        if moves_bc {
            self.vision_recalc();
            self.move_bc_in_place(false, events);
        }
        self.vision.full_recalc = true; // delayed vision recalculation
        if !gremlins.is_empty() {
            // can't delay vision recalc after all
            self.vision_recalc();
            for gremlin in gremlins.into_iter().rev() {
                let dmg = self.rnd(5) as i32;
                self.light_hits_gremlin(gremlin, dmg, events);
            }
        }
    }

    /// `litroom`'s `move_bc(before, 0, ...)` with ball and chain in place.
    // C: part of read.c litroom
    fn move_bc_in_place(&mut self, before: bool, events: &mut Vec<GameEvent>) {
        let place = |w: &Self, o: Option<ItemId>| o.and_then(|o| w.get_obj_location(o));
        let ball = place(self, self.worn.uball);
        let chain = place(self, self.worn.uchain);
        if let (Some(ball), Some(chain)) = (ball, chain) {
            self.move_bc(before, 0, ball, chain, events);
        }
    }

    /// `litroom` that lights, before the area is lit.
    // C: part of read.c litroom
    fn light_comes(&mut self, blessed: bool, no_op: bool, events: &mut Vec<GameEvent>) {
        if blessed {
            for otmp in self.invent() {
                if self.arena.items[otmp].obj.lamplit && self.artifact_light(otmp) {
                    self.impact_arti_light(otmp, false, !self.blind(), events);
                }
            }
        }
        if self.blind() {
            return;
        }
        if let Some(mon) = self.engulfer() {
            let Some(ptr) = self.mdat(mon) else {
                return;
            };
            let stomach = digests(ptr).then(|| mbodypart(ptr, Part::Stomach));
            let whirly = is_whirly(ptr);
            let who = monnam_cap(&self.monster_view(mon), self.locale);
            let line = Messages::engulfer_lit(&who, stomach, whirly, self.locale);
            say(events, &line);
            return;
        }
        let tile = self.level.get_tile(self.hero_coord());
        if !self.is_rogue_level() || !matches!(tile, Tile::Corr) {
            let field = LitField::Around { briefly: no_op };
            say(events, Messages::lit_field(field, self.locale));
        }
    }

    /// `litroom` that darkens: what the hero carries, and what she sees of it.
    // C: part of read.c litroom
    fn lights_go_out(&mut self, events: &mut Vec<GameEvent>) {
        let mut still_lit = false;
        for otmp in self.invent() {
            if self.arena.items[otmp].obj.lamplit {
                if self.artifact_light(otmp) {
                    self.impact_arti_light(otmp, true, !self.blind(), events);
                } else {
                    self.snuff_lit(otmp, events);
                }
                still_lit |= (self.arena.items.get(otmp)).is_some_and(|item| item.obj.lamplit);
            }
        }
        if !self.blind() {
            let what = match (still_lit, self.plight.uswallow) {
                (true, _) => LitField::StillLit,
                (_, true) => LitField::EvenDarker,
                _ => LitField::Darkness,
            };
            say(events, Messages::lit_field(what, self.locale));
        }
    }

    /// The area of `litroom`, lit or dark; the gremlins that the light met.
    // C: part of read.c litroom
    fn litroom_area(
        &mut self,
        on: bool,
        obj: Option<ItemId>,
        blessed: bool,
        events: &mut Vec<GameEvent>,
    ) -> Vec<ActorId> {
        let here = self.hero_coord();
        let area: Vec<Coord> = if self.is_rogue_level() {
            // must light the entire room; hallways remain dark
            let room = self.level.rooms.iter_mut().find(|r| r.rect.within(here));
            let Some(room) = room else {
                return Vec::new();
            };
            room.rlit = i8::from(on);
            let r = room.rect;
            let square = |x| (r.y1 - 1..=r.y2 + 1).map(move |y| Coord::new_unchecked(x, y));
            (r.x1 - 1..=r.x2 + 1).flat_map(square).collect()
        } else if self.is_art(obj, "ART_SUNSWORD") {
            vec![here]
        } else {
            self.do_clear_area(here, if blessed { 9 } else { 5 })
        };
        let mut gremlins = Vec::new();
        for at in area {
            self.set_lit(at, on, &mut gremlins, events);
        }
        gremlins
    }

    /// C `set_lit(x, y, val)`.
    // C: read.c set_lit
    fn set_lit(
        &mut self,
        at: Coord,
        on: bool,
        gremlins: &mut Vec<ActorId>,
        events: &mut Vec<GameEvent>,
    ) {
        self.level.set_lit(at, on);
        if on {
            let gremlin = self
                .m_at(at)
                .filter(|m| self.monsndx(*m) == self.species_index(M::GREMLIN));
            gremlins.extend(gremlin);
        } else {
            self.snuff_light_source(at, events);
        }
    }

    /// C `impact_arti_light(obj, worsen, seeit)`: the wielded Sunsword or the
    /// worn gold dragon scales get worse or better.
    // C: potion.c impact_arti_light
    pub(crate) fn impact_arti_light(
        &mut self,
        obj: ItemId,
        worsen: bool,
        seeit: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let extreme = if worsen { Buc::Cursed } else { Buc::Blessed };
        if self.arena.items[obj].buc == extreme || self.obj_resists(obj, 25, 75) {
            return;
        }
        let otmp = self.mksobj(K::POT_WATER, true, false);
        match worsen {
            true => self.curse(otmp),
            false => self.bless(otmp),
        }
        let glow = match seeit {
            true => self.yobjnam2_observe(obj, Some("glow")),
            false => String::new(),
        };
        self.H2Opotion_dip(otmp, obj, seeit, &glow, events);
        self.arena.items.remove(otmp); // dealloc_obj
    }

    /// C `light_hits_gremlin(mon, dmg)`.
    // C: uhitm.c light_hits_gremlin
    pub(crate) fn light_hits_gremlin(
        &mut self,
        mon: ActorId,
        dmg: i32,
        events: &mut Vec<GameEvent>,
    ) {
        let (at, hp) = (
            self.arena.actors[mon].coord,
            self.arena.actors[mon].hp as i32,
        );
        let near = crate::props::effects::dist2(at, self.hero_coord()) <= 90;
        let who = monnam_cap(&self.monster_view(mon), self.locale);
        if !self.deaf() && near {
            let line = Messages::gremlin_lit(&who, Some(dmg > hp / 2), self.locale);
            say(events, &line);
        } else if self.canseemon(&self.arena.actors[mon]) {
            say(events, &Messages::gremlin_lit(&who, None, self.locale));
        }
        self.arena.actors[mon].hp = (hp - dmg).max(0) as u32;
        self.wake_nearto(at, 30, events);
        if hp <= dmg {
            if self.attack.mon_moving {
                let how = KilledHow::Attack(DamageType::Blind);
                self.monkilled(mon, None, how, events);
            } else {
                self.killed(mon, events);
            }
        } else if self.cansee(at) && !self.canspotmon(&self.arena.actors[mon]) {
            self.map_invisible(at);
        }
    }

    /// C `lightdamage(obj, ordinary, amt)`: the light of `obj` hurts a hero
    /// in a gremlin's form. The damage, for how long she is blind.
    // C: zap.c lightdamage
    pub(crate) fn lightdamage(
        &mut self,
        obj: ItemId,
        ordinary: bool,
        amt: i32,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let gremlin = self
            .youmonst_data()
            .is_some_and(|d| d.id == Some(M::GREMLIN));
        if amt == 0 || !gremlin {
            return amt;
        }
        // reduce high values (from destruction of wand with many charges)
        let mut dmg = self.rnd(amt as u32) as i32;
        if dmg > 10 {
            dmg = 10 + self.rnd(dmg as u32 - 10) as i32;
        }
        dmg = dmg.min(20);
        let badly = dmg > 2 || self.arena.actors[self.player_id].hp <= 5;
        say(events, Messages::light_hurts(badly, self.locale));
        let item = &self.arena.items[obj];
        let book = item.class == ItemClass::Spellbook;
        let zapped = ordinary && !book && item.class != ItemClass::Scroll;
        let how = match (book, item.artifact_id.is_some()) {
            (true, _) => "spell of light".to_string(),
            (_, false) => self.ansimpleoname(obj),
            (_, true) => self.bare_artifactname_observe(obj),
        };
        let verb = if zapped { "zapped" } else { "blasted" };
        let name = format!("{verb} {}self with {how}", self.uhim());
        let format = KillerFormat::NoKillerPrefix;
        let hurt = maybe_half_phys(dmg, self.half_physical_damage());
        self.losehp(hurt, Killer { format, name }, events);
        dmg
    }
}
