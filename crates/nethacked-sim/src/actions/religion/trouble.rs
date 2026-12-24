//! What troubles the hero, as the gods see it (pray.c `in_trouble`).

use nethacked_arena::ItemId;
use nethacked_core::inventory::EncumbranceTier;
use nethacked_data::mondata::{nohands, nolimbs, throws_rocks};
use nethacked_data::props::intrinsic::TIMEOUT;
use nethacked_data::roles::xlev_to_rank;
use nethacked_data::{ItemKindId as K, Prop, WornMask};
use nethacked_types::{AttackType, Coord, DamageType, Tile};

use crate::attributes::Attr;
use crate::engulf::attacktype_fordmg;
use crate::monmove::isok;
use crate::sight::UTrapType;
use crate::world::SimulationWorld;

/// C's `TROUBLE_` numbers: major ones above 0, minor ones below.
// C: pray.c
pub(super) const STONED: i32 = 14;
pub(super) const SLIMED: i32 = 13;
pub(super) const STRANGLED: i32 = 12;
pub(super) const LAVA: i32 = 11;
pub(super) const SICK: i32 = 10;
pub(super) const STARVING: i32 = 9;
pub(super) const REGION: i32 = 8;
pub(super) const HIT: i32 = 7;
pub(super) const LYCANTHROPE: i32 = 6;
pub(super) const COLLAPSING: i32 = 5;
pub(super) const STUCK_IN_WALL: i32 = 4;
pub(super) const CURSED_LEVITATION: i32 = 3;
pub(super) const UNUSEABLE_HANDS: i32 = 2;
pub(super) const CURSED_BLINDFOLD: i32 = 1;
pub(super) const PUNISHED: i32 = -1;
pub(super) const FUMBLING: i32 = -2;
pub(super) const CURSED_ITEMS: i32 = -3;
pub(super) const SADDLE: i32 = -4;
pub(super) const BLIND: i32 = -5;
pub(super) const POISONED: i32 = -6;
pub(super) const WOUNDED_LEGS: i32 = -7;
pub(super) const HUNGRY: i32 = -8;
pub(super) const STUNNED: i32 = -9;
pub(super) const CONFUSED: i32 = -10;
pub(super) const HALLUCINATION: i32 = -11;

/// C `u.uhs` as `u_uhs` counts it.
const UHS_HUNGRY: i64 = 2;
const UHS_WEAK: i64 = 3;

impl SimulationWorld {
    /// C `critically_low_hp(only_if_injured)`: 5 hit points or a small part
    /// of the maximum.
    // C: pray.c critically_low_hp
    pub(crate) fn critically_low_hp(&self, only_if_injured: bool) -> bool {
        // the actor's points are the form's (C `Upolyd ? u.mh : u.uhp`)
        let you = &self.arena.actors[self.player_id];
        let (curhp, maxhp) = (you.hp as i32, you.max_hp as i32);
        if only_if_injured && curhp >= maxhp {
            return false;
        }
        // if maxhp is extremely high, use lower threshold for the division test
        let ulevel = self.hero_level();
        let maxhp = maxhp.min(15 * ulevel as i32);
        let divisor = match xlev_to_rank(ulevel) {
            0 | 1 => 5, // explvl 1 to 5
            2 | 3 => 6, // explvl 6 to 13
            4 | 5 => 7, // explvl 14 to 21
            6 | 7 => 8, // explvl 22 to 29
            _ => 9,     // explvl 30+
        };
        curhp <= 5 || curhp * divisor <= maxhp
    }

    /// C `stuck_in_wall()`: rock she cannot pass, all around her.
    // C: pray.c stuck_in_wall
    pub(crate) fn stuck_in_wall(&self) -> bool {
        if self.passes_walls() {
            return false;
        }
        let here = self.hero_coord();
        let giant = self.youmonst_data().is_some_and(throws_rocks);
        let around = (-1..=1).flat_map(|i| (-1..=1).map(move |j| (i, j)));
        around.filter(|&d| d != (0, 0)).all(|(i, j)| {
            let Some(c) = isok(here.x as i32 + i, here.y as i32 + j) else {
                return true;
            };
            let tile = self.level.get_tile(c);
            let hidden = matches!(tile, Tile::SecretDoor { .. } | Tile::SecretCorr);
            (tile.is_obstructed() && !hidden) || (self.blocked_boulder(c, (i, j)) && !giant)
        })
    }

    /// C `blocked_boulder(dx, dy)`: boulders on `at`, next to the hero by
    /// `d`, that she cannot push on.
    // C: pray.c blocked_boulder
    fn blocked_boulder(&self, at: Coord, (dx, dy): (i32, i32)) -> bool {
        let boulders = self.arena.items_at_floor(at).into_iter();
        let boulders = boulders.filter(|&o| self.otyp(o) == Some(K::BOULDER));
        let count: u32 = boulders.map(|o| self.arena.items[o].quantity).sum();
        // next spot beyond boulder(s)
        let beyond = isok(at.x as i32 + dx, at.y as i32 + dy);
        match count {
            0 => return false,
            1 => {} // possibly blocked depending on if it's pushable
            // this is only approximate since multiple boulders might sink
            2 if beyond.is_some_and(|c| self.is_pool_or_lava(c)) => {}
            _ => return true,
        }
        if dx != 0 && dy != 0 && self.sokoban_rules() {
            return true; // can't push boulder diagonally in Sokoban
        }
        beyond.is_none_or(|c| self.level.get_tile(c).is_obstructed() || self.sobj_at(K::BOULDER, c))
    }

    /// C `in_trouble()`: 0 when nothing is wrong, else the worst trouble.
    // C: pray.c in_trouble
    pub(crate) fn in_trouble(&self) -> i32 {
        match self.major_trouble() {
            0 => self.minor_trouble(),
            trouble => trouble,
        }
    }

    /// `in_trouble`'s major troubles.
    fn major_trouble(&self) -> i32 {
        let lava = self.plight.utrap != 0 && self.plight.utraptype == UTrapType::Lava;
        let (str_now, str_max) = self.strength_lost();
        let own_form = !self.hero.upolyd() || self.unchanging();
        let troubles = [
            (self.stoned_left() != 0, STONED),
            (self.slimed_left() != 0, SLIMED),
            (self.strangled(), STRANGLED),
            (lava, LAVA),
            (self.uprop(Prop::Sick).intrinsic != 0, SICK),
            (self.u_uhs() >= UHS_WEAK, STARVING),
            (self.region_danger(), REGION),
            (own_form && self.critically_low_hp(false), HIT),
            (self.plight.ulycn.is_some(), LYCANTHROPE),
            (
                self.hero_encumbrance() >= EncumbranceTier::Overtaxed && str_max - str_now > 3,
                COLLAPSING,
            ),
            (self.stuck_in_wall(), STUCK_IN_WALL),
            (self.levitation_item().is_some(), CURSED_LEVITATION),
            (self.useless_hands(), UNUSEABLE_HANDS),
            (
                self.blindfolded() && self.cursed_slot(self.worn.ublindf),
                CURSED_BLINDFOLD,
            ),
        ];
        first_of(&troubles)
    }

    /// `in_trouble`'s minor troubles.
    fn minor_trouble(&self) -> i32 {
        let buried = self.plight.utrap != 0 && self.plight.utraptype == UTrapType::BuriedBall;
        let saddle = self.usteed();
        let saddle = saddle.and_then(|s| self.which_armor(s, WornMask::W_SADDLE));
        let ill = &self.hero.afflictions.transient;
        let p = &self.progress;
        let troubles = [
            (self.punished() || buried, PUNISHED),
            (self.fumbling_item().is_some(), FUMBLING),
            (self.worst_cursed_item().is_some(), CURSED_ITEMS),
            (self.cursed_obj(saddle, K::SADDLE), SADDLE),
            (self.curable_blindness(), BLIND),
            // deafness isn't its own trouble; healing magic cures deafness
            // when it cures blindness, so do the same with trouble repair
            (self.uprop(Prop::Deaf).intrinsic & TIMEOUT > 1, BLIND),
            ((0..6).any(|i| p.attr_base[i] < p.attr_max[i]), POISONED),
            (self.wounded_legs() && self.usteed().is_none(), WOUNDED_LEGS),
            (self.u_uhs() >= UHS_HUNGRY, HUNGRY),
            (ill.stunned != 0, STUNNED),
            (ill.confused != 0, CONFUSED),
            (ill.hallucinating != 0, HALLUCINATION),
        ];
        first_of(&troubles)
    }

    /// `in_trouble`: a passing blindness, not the engulfer's doing.
    // C: part of `in_trouble` (pray.c)
    fn curable_blindness(&self) -> bool {
        let blinder = self.engulfer().and_then(|m| self.mdat(m)).is_some_and(|m| {
            attacktype_fordmg(m, AttackType::Engulf, Some(DamageType::Blind)).is_some()
        });
        self.hero.afflictions.transient.blinded > 1
            && self.uprop(Prop::Blinded).intrinsic & !TIMEOUT == 0
            && !blinder
    }

    /// `in_trouble`: hands that cannot open a bag, for a reason a god can mend.
    // C: part of `in_trouble` (pray.c)
    fn useless_hands(&self) -> bool {
        let handless = self.youmonst_data().is_some_and(nohands);
        if !handless && self.freehand() {
            return false;
        }
        let held = self.unchanger().is_some_and(|o| self.is_cursed(o));
        self.welded(self.uwep()) || (self.hero.upolyd() && handless && (!self.unchanging() || held))
    }

    /// `ABASE(A_STR)` and `AMAX(A_STR)`.
    pub(super) fn strength_lost(&self) -> (i32, i32) {
        let s = Attr::Str as usize;
        (self.progress.attr_base[s], self.progress.attr_max[s])
    }

    /// C `Cursed_obj(obj, typ)`.
    // C: obj.h Cursed_obj
    pub(super) fn cursed_obj(&self, obj: Option<ItemId>, typ: K) -> bool {
        self.cursed_slot(obj) && obj.and_then(|o| self.otyp(o)) == Some(typ)
    }

    fn cursed_slot(&self, obj: Option<ItemId>) -> bool {
        obj.is_some_and(|o| self.is_cursed(o))
    }

    /// The cursed thing that keeps her in the air: the boots, or what holds
    /// a ring of levitation on.
    // C: part of `in_trouble` and `fix_worst_trouble` (pray.c)
    pub(super) fn levitation_item(&self) -> Option<ItemId> {
        let boots = self.worn.uarmf;
        let boots = boots.filter(|_| self.cursed_obj(boots, K::LEVITATION_BOOTS));
        boots
            .or_else(|| self.stuck_ring(self.worn.uleft, K::RIN_LEVITATION))
            .or_else(|| self.stuck_ring(self.worn.uright, K::RIN_LEVITATION))
    }

    /// The cursed gauntlets or boots that make her fumble.
    // C: part of `in_trouble` and `fix_worst_trouble` (pray.c)
    pub(super) fn fumbling_item(&self) -> Option<ItemId> {
        let (gloves, boots) = (self.worn.uarmg, self.worn.uarmf);
        gloves
            .filter(|_| self.cursed_obj(gloves, K::GAUNTLETS_OF_FUMBLING))
            .or_else(|| boots.filter(|_| self.cursed_obj(boots, K::FUMBLE_BOOTS)))
    }

    /// C `stuck_ring(ring, otyp)`: what keeps her from taking off the worn
    /// `ring`, if it is of the type.
    // C: do_wear.c stuck_ring
    pub(crate) fn stuck_ring(&self, ring: Option<ItemId>, otyp: K) -> Option<ItemId> {
        let ring = ring.filter(|&r| self.otyp(r) == Some(otyp))?;
        // limbless case has extra checks because ordinarily it's temporary
        if self.youmonst_data().is_some_and(nolimbs) {
            if let Some(amul) = self.unchanger().filter(|&o| self.is_cursed(o)) {
                return Some(amul);
            }
        }
        let (uwep, gloves) = (self.uwep(), self.worn.uarmg);
        // RING_ON_PRIMARY is the right ring: the hero is right-handed
        let on_primary = Some(ring) == self.worn.uright;
        if self.welded(uwep) && (on_primary || self.bimanual(uwep)) {
            uwep
        } else if self.cursed_slot(gloves) {
            gloves
        } else if self.is_cursed(ring) {
            Some(ring)
        } else {
            // normally outermost layer is processed first, but slippery gloves
            // wears off quickly so uncurse ring itself before handling those
            gloves.filter(|_| self.glib())
        }
    }

    /// C `unchanger()`: the worn item that confers `Unchanging`.
    // C: do_wear.c unchanger
    pub(crate) fn unchanger(&self) -> Option<ItemId> {
        let amul = self.uamul();
        amul.filter(|&o| self.otyp(o) == Some(K::AMULET_OF_UNCHANGING))
    }

    /// C `worst_cursed_item()`: the item for `TROUBLE_CURSED_ITEMS`.
    // C: pray.c worst_cursed_item
    pub(crate) fn worst_cursed_item(&self) -> Option<ItemId> {
        let is = |o: ItemId, typ: K| self.otyp(o) == Some(typ);
        let cursed = |o: Option<ItemId>| o.filter(|&o| self.is_cursed(o));
        let pack = self.invent();
        // if strained or worse, check for loadstone first
        if self.hero_encumbrance() >= EncumbranceTier::Strained {
            let stone = pack
                .iter()
                .find(|&&o| self.cursed_obj(Some(o), K::LOADSTONE));
            if stone.is_some() {
                return stone.copied();
            }
        }
        let w = &self.worn;
        let uwep = self.uwep();
        let welded = uwep.filter(|_| self.welded(uwep));
        // weapon takes precedence if it is interfering with taking off a ring
        // or putting on a shield
        welded
            .filter(|_| w.uright.is_some() || self.bimanual(uwep))
            .or_else(|| cursed(w.uarmg)) // gloves come next, due to rings
            .or_else(|| cursed(w.uarms)) // then shield due to two handed weapons and spells
            .or_else(|| cursed(w.uarmc)) // then cloak due to body armor
            .or_else(|| cursed(w.uarm))
            // if worn helmet of opposite alignment is making you an adherent of
            // the current god, he/she/it won't uncurse that for you
            .or_else(|| cursed(w.uarmh).filter(|&o| !is(o, K::HELM_OF_OPPOSITE_ALIGNMENT)))
            .or_else(|| cursed(w.uarmf))
            .or_else(|| cursed(w.uarmu))
            .or_else(|| cursed(w.uamul))
            .or_else(|| cursed(w.uleft))
            .or_else(|| cursed(w.uright))
            .or_else(|| cursed(w.ublindf)) // must be non-blinding lenses
            .or(welded) // if weapon wasn't handled above, do it now
            // active secondary weapon even though it isn't welded
            .or_else(|| cursed(w.uswapwep).filter(|_| w.twoweap))
            // all worn items ought to be handled by now
            .or_else(|| {
                let mut pack = pack.iter().copied();
                pack.find(|&o| self.is_cursed(o) && (is(o, K::LOADSTONE) || self.confers_luck(o)))
            })
    }
}

/// The first trouble that is there, or 0.
fn first_of(troubles: &[(bool, i32)]) -> i32 {
    troubles.iter().find(|t| t.0).map_or(0, |t| t.1)
}
