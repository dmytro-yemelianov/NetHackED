//! A mimic's disguise (C makemon.c `set_mimic_sym`, shknam.c `get_shop_item`).

use nethacked_arena::{ActorId, ItemId, MApType};
use nethacked_data::monster_tables::{
    MimicSym, ShopClass, ShopItem, FURNSYMS, MIMIC_SYMS, SHTYPES,
};
use nethacked_data::symbols::cmap;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, ObjIdx};
use nethacked_dungeon::room::rtype::{SHOPBASE, TEMPLE, VAULT, ZOO};
use nethacked_dungeon::room::ROOMOFFSET;
use nethacked_types::{BranchId, Coord, ItemClass, Tile, WallType};

use crate::mkobj::species::Mndx;
use crate::world::SimulationWorld;

/// C `STRANGE_OBJECT`: the object type that is none.
const STRANGE_OBJECT: u32 = 0;
/// C `align.h`: the altar masks `AM_NONE`, and `Align2amask(algn)` for the
/// alignments -1, 0 and 1.
const AM_NONE: i32 = 0;
const ALIGN_TO_AMASK: [i32; 3] = [1, 2, 4];

/// What a mimic looks like: furniture, by its map symbol, or an object, by
/// its C `otyp` (C `m_ap_type` and `mappearance`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shape {
    Furniture(usize),
    Object(u32),
}

impl Shape {
    fn of(kind: K) -> Self {
        Shape::Object(kind.obj_index().c_otyp().into())
    }
}

impl SimulationWorld {
    /// C `set_mimic_sym(mon)`: the shape a mimic takes by the place it is in.
    // C: makemon.c set_mimic_sym
    pub fn set_mimic_sym(&mut self, mon: ActorId) {
        if self.protection_from_shape_changers() {
            return;
        }
        let at = self.arena.actors[mon].coord;
        let shape = self.mimic_shape(at);
        let body = self.mimicked_body(shape);
        let m = &mut self.arena.actors[mon].mon;
        match shape {
            Shape::Furniture(sym) => m.pose(MApType::Furniture, sym as u32),
            Shape::Object(otyp) => m.pose(MApType::Object, otyp),
        }
        m.mcorpsenm = body;
        if self.does_block(at) {
            self.block_point(at);
        }
    }

    /// The shape for the square `at`: an object that lies there, a door in a
    /// wall, a boulder in a corridor, something by the kind of the room, or
    /// anything.
    // not modelled: the walls of the Rogue level; the statue and fountain of
    // Delphi: no such room (M6b)
    // C: makemon.c set_mimic_sym
    fn mimic_shape(&mut self, at: Coord) -> Shape {
        if let Some(top) = self.arena.items_at_floor(at).first() {
            return self.shape_of(*top);
        }
        if let Tile::Door { .. }
        | Tile::Wall { .. }
        | Tile::DrawbridgeWall
        | Tile::SecretDoor { .. } = self.level.get_tile(at)
        {
            return Shape::Furniture(match self.wall_from_the_left(at) {
                true => cmap::S_hcdoor,
                false => cmap::S_vcdoor,
            });
        }
        let in_minetown = self.In_mines(self.u_uz()) && self.in_town(self.hero_coord());
        let sokoban = self.current_branch == BranchId::Sokoban;
        if self.is_maze_lev() && !in_minetown && !sokoban && self.rn2(2) != 0 {
            return Shape::of(K::STATUE);
        }
        // C reads the room of the square's `roomno` alone
        let rno = self.level.roomno(at).checked_sub(ROOMOFFSET);
        let rt = rno.and_then(|i| Some(self.svr_room(usize::from(i))?.rtype));
        match rt {
            None if !self.level.traps.contains_key(&at) => Shape::of(K::BOULDER),
            Some(ZOO | VAULT) => Shape::of(K::GOLD_PIECE),
            Some(TEMPLE) => Shape::Furniture(cmap::S_altar),
            Some(rt) if rt >= SHOPBASE => self.shop_mimic_shape((rt - SHOPBASE) as usize),
            _ => {
                let sym = MIMIC_SYMS[self.rn2(MIMIC_SYMS.len() as u32) as usize];
                self.assign_sym(sym)
            }
        }
    }

    /// Whether the wall to the left of `at` connects to it.
    // C: makemon.c set_mimic_sym
    fn wall_from_the_left(&self, at: Coord) -> bool {
        let Some(left) = at.x.checked_sub(1).map(|x| Coord::new_unchecked(x, at.y)) else {
            return false;
        };
        match self.level.get_tile(left) {
            // the corners of an ordinary room, upright in the engine but `horizontal` as C's:
            // a right one, which does not connect, has its own wall to the left
            Tile::Wall {
                typ: WallType::Vertical,
            } => {
                let horizontal = |c: Coord| self.level.sq(c).horizontal;
                let beyond = left.x.checked_sub(1);
                let beyond = beyond.map(|x| Coord::new_unchecked(x, left.y));
                horizontal(left) && !beyond.is_some_and(horizontal)
            }
            Tile::Wall { typ } => matches!(
                typ,
                WallType::Horizontal
                    | WallType::TlCorner
                    | WallType::TrWall
                    | WallType::BlCorner
                    | WallType::TdWall
                    | WallType::CrossWall
                    | WallType::TuWall
            ),
            _ => false,
        }
    }

    /// The shape of this object; a pack's own type has none of C.
    fn shape_of(&self, obj: ItemId) -> Shape {
        let otyp = self.obj_idx(obj);
        Shape::Object(otyp.map_or(STRANGE_OBJECT, |i| i.c_otyp().into()))
    }

    /// C `svl.level.flags.is_maze_lev`: a level whose script has the flag `mazelevel`. The
    /// engine's own levels do not keep it: those of the Dungeons of Doom, of the Mines and of
    /// Sokoban are none.
    // C: makemon.c set_mimic_sym
    pub(crate) fn is_maze_lev(&self) -> bool {
        if self.made_dungeon().is_some() {
            return self.level.flags.is_maze_lev;
        }
        use BranchId::{DungeonsOfDoom, GnomishMines, Sokoban};
        !matches!(self.current_branch, DungeonsOfDoom | GnomishMines | Sokoban)
    }

    /// The shape in a shop: no definite thing near the surface, deeper one of
    /// its goods.
    // C: makemon.c set_mimic_sym
    fn shop_mimic_shape(&mut self, shop: usize) -> Shape {
        let depth = self.cur_depth();
        if self.rn2(10) as i32 >= depth {
            return Shape::Object(STRANGE_OBJECT);
        }
        match self.get_shop_item(shop) {
            ShopItem::Object(kind) => Shape::of(kind),
            ShopItem::Class(ShopClass::Vegetarian) => {
                let jelly = self.rn2(2) != 0;
                Shape::of(if jelly {
                    K::LUMP_OF_ROYAL_JELLY
                } else {
                    K::SLIME_MOLD
                })
            }
            ShopItem::Class(ShopClass::Class(class)) => self.assign_sym(MimicSym::Class(class)),
            ShopItem::Class(ShopClass::Random) => {
                // never furniture: the first two of the table
                let sym = self.rn2(MIMIC_SYMS.len() as u32 - 2) as usize + 2;
                self.assign_sym(MIMIC_SYMS[sym])
            }
        }
    }

    /// C `get_shop_item(type)`: a class of goods of the shop, or one of its
    /// types, by chance.
    // C: shknam.c get_shop_item
    pub fn get_shop_item(&mut self, shop: usize) -> ShopItem {
        let goods = SHTYPES[shop].goods;
        let mut j = self.rnd(100) as i32;
        for (iprob, itype) in goods {
            j -= *iprob as i32;
            if j <= 0 {
                return *itype;
            }
        }
        goods[goods.len() - 1].1
    }

    /// A shape of the kind `sym`: some furniture, gold, an object of the
    /// class, or nothing definite.
    // C: makemon.c set_mimic_sym, assign_sym
    fn assign_sym(&mut self, sym: MimicSym) -> Shape {
        match sym {
            MimicSym::Furniture => {
                Shape::Furniture(FURNSYMS[self.rn2(FURNSYMS.len() as u32) as usize])
            }
            MimicSym::MimicDef => Shape::Object(STRANGE_OBJECT),
            MimicSym::Class(ItemClass::Coin) => Shape::of(K::GOLD_PIECE),
            MimicSym::Class(class) => {
                let otmp = self.mkobj(Some(class), false);
                let shape = self.shape_of(otmp);
                // make sure container contents are free'ed
                self.obfree(otmp);
                shape
            }
        }
    }

    /// C `MCORPSENM`: whose statue, corpse, egg or tin it looks like, the
    /// fruit, or the god of the altar.
    // C: makemon.c set_mimic_sym
    fn mimicked_body(&mut self, shape: Shape) -> Option<i32> {
        let Shape::Object(otyp) = shape else {
            return (shape == Shape::Furniture(cmap::S_altar)).then(|| {
                let algn = self.rn2(3) as usize;
                let none = self.inhell() && self.rn2(3) != 0;
                if none {
                    AM_NONE
                } else {
                    ALIGN_TO_AMASK[algn]
                }
            });
        };
        let kind = ObjIdx::from_c_otyp(otyp as u16).and_then(ObjIdx::kind);
        match kind {
            Some(K::STATUE | K::FIGURINE | K::CORPSE | K::EGG | K::TIN) => {}
            Some(K::SLIME_MOLD) => return Some(1), // C current_fruit: the only fruit (M8)
            _ => return None,
        }
        let place = self.birthplace();
        let m = self.rndmonnum(place);
        let number = |w: &Self, m: Mndx| w.ruleset.monsters[m].id.map(|i| i32::from(i.0));
        match kind {
            Some(K::CORPSE) if self.mv_no_corpse(m) => {
                let roles = u32::from(M::WIZARD.0 - M::ARCHEOLOGIST.0) + 1;
                Some(self.rn1(roles, i32::from(M::ARCHEOLOGIST.0)))
            }
            // a generic egg, an empty tin
            Some(K::EGG) if self.can_be_hatched(m).is_none() => None,
            Some(K::TIN) if self.mv_no_corpse(m) => None,
            _ => number(self, m),
        }
    }
}
