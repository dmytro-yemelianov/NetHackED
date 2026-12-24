//! A pile that polymorph hits: what shudders away, and the golem that rises
//! from the rest (zap.c `do_osshock`, `create_polymon`, `polyuse`).

use nethacked_arena::ItemId;
use nethacked_data::{ItemKindId as K, Material, MonsterSpeciesId as M};
use nethacked_i18n::monnam::a_monnam;
use nethacked_i18n::Messages;

use crate::events::GameEvent;
use crate::mon_types::MmFlags;
use crate::world::{say, SimulationWorld};

/// Whether a pile of `okind` becomes a stone golem or a clay one.
// C: part of zap.c create_polymon
fn lithic(okind: i32) -> bool {
    let metal = Material::Copper as i32..=Material::Platinum as i32;
    let gold = Material::Gold as i32;
    (metal.contains(&okind) && okind != gold)
        || okind == Material::Gemstone as i32
        || okind == Material::Mineral as i32
}

/// C's `pm_index` for a pile of `okind`, and the word for its stuff.
// C: part of zap.c create_polymon
fn golem_of(okind: i32) -> (M, &'static str) {
    let is = |m: Material| okind == m as i32;
    match okind {
        _ if is(Material::Iron) || is(Material::Metal) || is(Material::Mithril) => {
            (M::IRON_GOLEM, "metal ")
        }
        // there is no flesh type, but all food is type 0, so we use it
        _ if is(Material::NoMaterial) || is(Material::Flesh) => (M::FLESH_GOLEM, "organic "),
        _ if is(Material::Wood) => (M::WOOD_GOLEM, "wood "),
        _ if is(Material::Leather) => (M::LEATHER_GOLEM, "leather "),
        _ if is(Material::Cloth) => (M::ROPE_GOLEM, "cloth "),
        _ if is(Material::Bone) => (M::SKELETON, "bony "),
        _ if is(Material::Gold) => (M::GOLD_GOLEM, "gold "),
        _ if is(Material::Glass) => (M::GLASS_GOLEM, "glassy "),
        _ if is(Material::Paper) => (M::PAPER_GOLEM, "paper "),
        _ => (M::STRAW_GOLEM, ""), // if all else fails...
    }
}

impl SimulationWorld {
    /// Whether the zap under way passes by the object.
    fn is_bypassed(&self, obj: ItemId) -> bool {
        self.zapping.bypasses && self.arena.items[obj].obj.bypass
    }

    /// C `do_osshock(obj)`: polymorph destroys the object on the floor, or
    /// some of the stack; the pile may become a golem.
    // C: zap.c do_osshock
    pub(crate) fn do_osshock(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        if self.otyp(obj) == Some(K::SCR_MAIL) {
            return;
        }
        self.zapping.obj_zapped = true;
        let quan = self.arena.items[obj].quantity;
        if self.zapping.poly_zapped < 0 {
            // some may metamorphose
            let odds = (self.luck() + 45) as u32;
            if (0..quan).any(|_| self.rn2(odds) == 0) {
                self.zapping.poly_zapped = self.material(obj) as i32;
            }
        }
        // if quan > 1 then some will survive intact
        let obj = match quan {
            0 | 1 => obj,
            _ => {
                let some = self.rnd(quan - 1);
                self.splitobj(obj, some)
            }
        };
        self.polymorph_spoils(obj, events);
        self.delobj(obj, events); // zap the object
    }

    /// The shop's thing that a polymorph takes is on the bill, or stolen.
    // C: part of zap.c do_osshock and polyuse
    fn polymorph_spoils(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let Some(at) = self.get_obj_location(obj) else {
            return;
        };
        if !self.costly_spot(at) {
            return;
        }
        if self.hero_rooms.ushops[0] != 0 {
            self.addtobill(obj, false, false, false, events);
        } else {
            self.stolen_value(obj, at, false, false, events);
        }
    }

    /// C `polyuse(objhdr, mat, minwt)`: at least `minwt` things of the pile
    /// are used up, most of them of the material `mat`.
    // C: zap.c polyuse
    fn polyuse(&mut self, pile: &[ItemId], mat: i32, mut minwt: i32, events: &mut Vec<GameEvent>) {
        for &otmp in pile {
            if minwt <= 0 {
                break;
            }
            let bound = self.worn.uball == Some(otmp) || self.worn.uchain == Some(otmp);
            // preserve unique objects
            if self.is_bypassed(otmp) || bound || self.obj_resists(otmp, 0, 0) {
                continue;
            }
            if self.otyp(otmp) == Some(K::SCR_MAIL) {
                continue;
            }
            let is_mat = self.material(otmp) as i32 == mat;
            if is_mat == (self.rn2(minwt as u32 + 1) != 0) {
                self.polymorph_spoils(otmp, events);
                let quan = i32::try_from(self.arena.items[otmp].quantity);
                minwt = quan.map_or(0, |quan| minwt - quan);
                self.delobj(otmp, events);
            }
        }
    }

    /// C `create_polymon(obj, okind)`: some of the pile under `obj` becomes
    /// a monster, preferably a golem of the material `okind`.
    // C: zap.c create_polymon
    pub(crate) fn create_polymon(&mut self, obj: ItemId, okind: i32, events: &mut Vec<GameEvent>) {
        let Some(at) = self.get_obj_location(obj) else {
            return;
        };
        // bypassed objects are a group at the top of their pile
        let pile = self.arena.items_at_floor(at);
        let below = pile.iter().skip_while(|o| **o != obj);
        let pile: Vec<ItemId> = below
            .copied()
            .skip_while(|o| self.is_bypassed(*o))
            .collect();
        // no golems if you zap only one object -- not enough stuff
        match pile[..] {
            [] => return,
            [one] if self.arena.items[one].quantity == 1 => return,
            _ => {}
        }
        let (golem, material) = match lithic(okind) {
            true if self.rn2(2) != 0 => (M::STONE_GOLEM, "lithic "),
            true => (M::CLAY_GOLEM, "lithic "),
            false => golem_of(okind),
        };
        let Some(pm_index) = self.species_index(golem) else {
            return;
        };
        // a genocided golem leaves the choice to makemon
        let mdat = Some(pm_index).filter(|m| !self.is_genod(*m));
        let mtmp = self.makemon(mdat, Some(at), MmFlags::NOMSG, events);
        let cwt = self.ruleset.monsters[pm_index].body_weight as i32;
        self.polyuse(&pile, okind, cwt, events);
        if let Some(mtmp) = mtmp.filter(|m| self.cansee(self.arena.actors[*m].coord)) {
            let who = a_monnam(&self.monster_view(mtmp), self.locale);
            say(events, &Messages::objects_meld(material, &who, self.locale));
        }
    }
}
