//! What an explosion throws about.

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::{ItemKindId as K, Material};
use nethacked_dungeon::room::rtype::SHOPBASE;
use nethacked_i18n::{BallLine, Messages};
use nethacked_types::{Coord, Tile, TrapType};

use crate::events::GameEvent;
use crate::monmove::isok;
use crate::shk::cstr;
use crate::throw::{closed_door, zap_pos};
use crate::trap::pits::DIRS;
use crate::world::{say, SimulationWorld};

/// C hack.h:1339, the flags of `scatter`: visual effects, which the engine
/// does not draw.
pub(crate) const VIS_EFFECTS: u32 = 0x01;
/// Objects may hit monsters.
pub(crate) const MAY_HITMON: u32 = 0x02;
/// Objects may hit the hero.
pub(crate) const MAY_HITYOU: u32 = 0x04;
/// Objects may hit her or monsters.
pub(crate) const MAY_HIT: u32 = MAY_HITMON | MAY_HITYOU;
/// Objects may be destroyed at random.
pub(crate) const MAY_DESTROY: u32 = 0x08;
/// Boulders and statues may be fractured.
pub(crate) const MAY_FRACTURE: u32 = 0x10;

/// C `struct scatter_chain`: one object on its way.
struct Flying {
    /// `None` once it is used up.
    obj: Option<ItemId>,
    at: Coord,
    dir: (i32, i32),
    range: i32,
    stopped: bool,
}

impl SimulationWorld {
    /// C `scatter(sx, sy, blastforce, scflags, obj)`: the objects at `at`, or
    /// `obj` alone, fly about. How many land elsewhere.
    // C: explode.c scatter
    pub(crate) fn scatter(
        &mut self,
        at: Coord,
        blastforce: i32,
        scflags: u32,
        obj: Option<ItemId>,
        events: &mut Vec<GameEvent>,
    ) -> i64 {
        let shkp = self.scatter_shopkeeper(at, events);
        let mut chain: Vec<Flying> = Vec::new();
        let mut left = obj;
        let individual = obj.is_some();
        while let Some(pile) = match individual {
            true => left,
            false => self.arena.items_at_floor(at).first().copied(),
        } {
            if self.is_bc(pile) && self.chain_shatters(pile, events) {
                continue;
            }
            let quan = self.arena.items[pile].quantity;
            let otmp = if quan > 1 {
                let part = self.rnd((quan - 1).min(i32::MAX as u32));
                self.splitobj(pile, part)
            } else {
                left = None; // all used
                pile
            };
            self.obj_extract_self(otmp);
            if !self.used_up_in_blast(otmp, at, scflags, events) {
                let dir = DIRS[self.rn2(DIRS.len() as u32) as usize];
                let force = blastforce - (self.weight(otmp) / 40) as i32;
                chain.push(Flying {
                    obj: Some(otmp),
                    at,
                    dir,
                    range: self.rnd(force.max(1) as u32) as i32,
                    stopped: false,
                });
            }
        }
        let farthest = chain.iter().map(|s| s.range).max().unwrap_or(0);
        for _ in 0..farthest {
            for stmp in &mut chain {
                stmp.range -= 1;
                if stmp.range >= 0 && !stmp.stopped {
                    self.scattered_flies(stmp, scflags, events);
                }
            }
        }
        let total = self.scattered_land(chain, at, shkp, events);
        // not modelled: `hideunder` of a hero in the form of a hider (M7)
        if let Some(mtmp) = self.m_at(at) {
            self.arena.actors[mtmp].mon.mtrapped = false;
        }
        self.maybe_unhide_at(at, events);
        total
    }

    /// `scatter`: the keeper of the shop at `at`, whose credit is noted before the blast.
    // C: explode.c scatter
    fn scatter_shopkeeper(&mut self, at: Coord, events: &mut Vec<GameEvent>) -> Option<ActorId> {
        let room = self.in_rooms(at, SHOPBASE).first().copied().unwrap_or(0);
        let shkp = self.shop_keeper(room).filter(|_| self.costly_spot(at))?;
        self.credit_report(shkp, false, true, events); // establish baseline
        Some(shkp)
    }

    /// `scatter`: the blast frees a punished hero; whether `pile` was her chain.
    // C: explode.c scatter
    fn chain_shatters(&mut self, pile: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let waschain = self.worn.uchain == Some(pile);
        let line = Messages::ball_line(BallLine::ChainShatters, self.locale);
        say(events, line);
        self.unpunish(events);
        waschain
    }

    /// `scatter`: whether the blast breaks `obj`, which is off the floor.
    // C: explode.c scatter
    fn used_up_in_blast(
        &mut self,
        obj: ItemId,
        at: Coord,
        scflags: u32,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let otyp = self.otyp(obj);
        // 9 in 10 chance of fracturing boulders or statues
        let stone = matches!(otyp, Some(K::BOULDER | K::STATUE));
        if scflags & MAY_FRACTURE != 0 && stone && self.rn2(10) != 0 {
            self.stone_falls_apart(obj, at, events);
            return true;
        }
        // 1 in 10 chance of destruction of obj; glass, egg destruction
        let fragile = self.material(obj) == Material::Glass || otyp == Some(K::EGG);
        scflags & MAY_DESTROY != 0 && (self.rn2(10) == 0 || fragile) && self.breaks(obj, at, events)
    }

    /// `scatter`: a boulder or a statue becomes the rocks on `at`.
    // not modelled: break_statue's guilt of an archeologist about a historic
    // statue (M7)
    // C: explode.c scatter
    fn stone_falls_apart(&mut self, obj: ItemId, at: Coord, events: &mut Vec<GameEvent>) {
        let boulder = self.otyp(obj) == Some(K::BOULDER);
        if !boulder && self.trap_at(at) == Some(TrapType::Statue) {
            self.deltrap(at, events);
        }
        if self.cansee(at) {
            let name = self.tobjnam_observe(obj, None);
            let plural = self.is_plural(obj);
            let line = Messages::stone_falls_apart(&name, boulder, plural, self.locale);
            say(events, &line);
        } else if let Some(hears) = self.you_hear() {
            say(events, &Messages::hears_stone(hears, boulder, self.locale));
        }
        if !boulder {
            // zap.c break_statue: drop any objects contained inside the statue
            for item in self.arena.items_in_container(obj) {
                self.obj_extract_self(item);
                self.place_object_with(item, at, events);
            }
            self.arena.items[obj].enchantment = 0;
        }
        self.fracture_rock(obj);
        self.place_object_with(obj, at, events);
        if let Some(other) = self.sobj_here(K::BOULDER, at).filter(|_| boulder) {
            // another boulder here, restack it to the top
            self.obj_extract_self(other);
            self.place_object_with(other, at, events);
        }
    }

    /// `scatter`: one square of the flight of `stmp`.
    // C: explode.c scatter
    fn scattered_flies(&mut self, stmp: &mut Flying, scflags: u32, events: &mut Vec<GameEvent>) {
        let Some(obj) = stmp.obj else {
            return;
        };
        let (x, y) = (stmp.at.x as i32, stmp.at.y as i32);
        let next = isok(x + stmp.dir.0, y + stmp.dir.1);
        let next = next.filter(|c| {
            let tile = self.level.get_tile(*c);
            zap_pos(tile) && !closed_door(tile)
        });
        let Some(next) = next else {
            self.attack.bhitpos = Some(stmp.at);
            stmp.stopped = true;
            return;
        };
        self.attack.bhitpos = Some(next);
        self.attack.thrownobj = Some(obj); // mainly in case it kills hero
        if let Some(mtmp) = self.m_at(next) {
            if scflags & MAY_HITMON != 0 {
                stmp.range -= 1;
                if self.ohitmon(mtmp, obj, 1, false, events) {
                    stmp.obj = None;
                    stmp.stopped = true;
                }
            }
        } else if next == self.hero_coord() && scflags & MAY_HITYOU != 0 {
            self.nomul();
            self.scattered_hits_her(stmp, events);
        }
        stmp.at = next;
        stmp.stopped |= matches!(self.level.get_tile(next), Tile::Sink { .. });
        self.attack.thrownobj = None;
    }

    /// `scatter`: the object flies at the hero.
    // C: explode.c scatter
    fn scattered_hits_her(&mut self, stmp: &mut Flying, events: &mut Vec<GameEvent>) {
        let Some(weapon) = stmp.obj.and_then(|o| self.weapon_obj(o)) else {
            return;
        };
        let her = self.hero_target();
        let mut dam = self.dmgval(&weapon, &her);
        if self.half_physical_damage() {
            dam = (dam + 1) / 2;
        }
        let hitvalu = 8 + weapon.spe + i32::from(her.big);
        let hitu = self.thitu(hitvalu, dam, &mut stmp.obj, None, events);
        stmp.stopped |= stmp.obj.is_none();
        if hitu {
            stmp.range -= 3;
            self.stop_occupation(events);
        }
    }

    /// `scatter`: what flew lands; gold that leaves the shop of `shkp` goes
    /// on the bill. How many landed elsewhere than on `from`.
    // C: explode.c scatter
    fn scattered_land(
        &mut self,
        chain: Vec<Flying>,
        from: Coord,
        shkp: Option<ActorId>,
        events: &mut Vec<GameEvent>,
    ) -> i64 {
        let (mut total, mut lostgoods) = (0, false);
        for stmp in chain {
            let Some(obj) = stmp.obj else {
                continue;
            };
            let mut obj_left_shop = false;
            if stmp.at != from {
                total += i64::from(self.arena.items[obj].quantity);
                obj_left_shop = shkp.is_some() && !self.costly_spot(stmp.at);
            }
            if self.flooreffects(obj, stmp.at, "land", events) {
                continue;
            }
            if obj_left_shop && self.otyp(obj) == Some(K::GOLD_PIECE) {
                let rooms = self.in_rooms(self.hero_coord(), SHOPBASE);
                // C's strchr finds the end of urooms for no room at all
                let room = rooms.first().copied().unwrap_or(0);
                if room == 0 || cstr(&self.hero_rooms.urooms).contains(&room) {
                    // at the moment this only takes on gold
                    self.addtobill(obj, false, false, true, events);
                    lostgoods = true;
                }
            }
            self.place_object_with(obj, stmp.at, events);
            self.stackobj(obj, events);
        }
        if let Some(shkp) = shkp.filter(|_| lostgoods) {
            self.credit_report(shkp, true, false, events);
        }
        total
    }
}
