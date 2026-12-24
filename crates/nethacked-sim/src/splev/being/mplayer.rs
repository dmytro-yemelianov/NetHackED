//! C `mplayer.c`: a monster that is a player of a role, as a level file asks for one.

use nethacked_arena::ActorId;
use nethacked_data::{item_skill_id, mondata, ItemKindId as K, MonsterSpeciesId as M, Skill};
use nethacked_types::Coord;

use crate::events::GameEvent;
use crate::mkobj::species::Mndx;
use crate::mon_types::MmFlags;
use crate::mtravel::RLOC_NOMSG;
use crate::world::SimulationWorld;

mod special;

/// What a monster player may wear. Only the special ones of the Astral Plane get the armor;
/// the draws that choose it are everyone's.
struct Outfit {
    weapon: Option<K>,
    armor: Option<K>,
    cloak: Option<K>,
    helm: Option<K>,
    shield: Option<K>,
}

impl SimulationWorld {
    /// A monster player at `at`, a `special` one with the outfit of a hero who came to the
    /// end of the game (in the endgame alone). `None` when the species is no role's.
    // C: mplayer.c mk_mplayer
    pub(super) fn mk_mplayer(
        &mut self,
        ptr: Option<Mndx>,
        at: Coord,
        special: bool,
        events: &mut Vec<GameEvent>,
    ) -> Option<ActorId> {
        let ptr = ptr.filter(|ptr| mondata::is_mplayer(&self.ruleset.monsters[*ptr]))?;
        if let Some(there) = self.mon_at(at) {
            self.rloc(there, RLOC_NOMSG, events); // insurance
        }
        let special = special && self.in_endgame();
        let flags = if special {
            MmFlags::NOMSG
        } else {
            MmFlags::NONE
        };
        let mtmp = self.makemon(Some(ptr), Some(at), flags, events)?;
        self.mplayer_level(mtmp, special);
        if special {
            let name = self.get_mplname(mtmp);
            self.christen_monst(mtmp, &name);
            // that's why they are "stuck" in the endgame :-)
            self.mongets(mtmp, K::FAKE_AMULET_OF_YENDOR, events);
        }
        self.arena.actors[mtmp].is_peaceful = false;
        self.set_malign(mtmp); // peaceful may have changed again

        let mut outfit = self.mplayer_default_outfit();
        self.mplayer_role_outfit(ptr, &mut outfit);
        if let Some(weapon) = outfit.weapon {
            self.mplayer_weapon(mtmp, weapon, special, events);
        }
        if special {
            self.mplayer_special_outfit(mtmp, &outfit, events);
        }
        for item in [
            Self::rnd_offensive_item,
            Self::rnd_defensive_item,
            Self::rnd_misc_item,
        ] {
            for _ in 0..self.rnd(3) {
                if let Some(otyp) = item(self, mtmp) {
                    self.mongets(mtmp, otyp, events);
                }
            }
        }
        Some(mtmp)
    }

    // C: part of mk_mplayer (mplayer.c)
    fn mplayer_level(&mut self, mtmp: ActorId, special: bool) {
        let level = match special {
            true => self.rn1(16, 15) as u32,
            false => self.rnd(16),
        };
        let hp = self.d(level, 10) + 30;
        let hp = hp + if special { self.rnd(30) } else { 0 };
        let m = &mut self.arena.actors[mtmp];
        (m.level, m.hp, m.max_hp) = (level, hp, hp);
    }

    // C: part of mk_mplayer (mplayer.c)
    fn mplayer_default_outfit(&mut self) -> Outfit {
        let weapon = match self.rn2(2) {
            0 => K::LONG_SWORD,
            _ => self.rnd_class(K::SPEAR, K::BULLWHIP),
        };
        let armor = self.rnd_class(K::GRAY_DRAGON_SCALE_MAIL, K::YELLOW_DRAGON_SCALE_MAIL);
        let mut seven_in_eight = |first, last| match self.rn2(8) {
            0 => None,
            _ => Some(self.rnd_class(first, last)),
        };
        Outfit {
            weapon: Some(weapon),
            armor: Some(armor),
            cloak: seven_in_eight(K::OILSKIN_CLOAK, K::CLOAK_OF_DISPLACEMENT),
            helm: seven_in_eight(K::ELVEN_LEATHER_HELM, K::HELM_OF_TELEPATHY),
            shield: seven_in_eight(K::ELVEN_SHIELD, K::SHIELD_OF_REFLECTION),
        }
    }

    /// The switch by the role.
    // C: part of mk_mplayer (mplayer.c)
    fn mplayer_role_outfit(&mut self, ptr: Mndx, o: &mut Outfit) {
        let Some(role) = self.ruleset.monsters[ptr].id else {
            return;
        };
        match role {
            M::ARCHEOLOGIST => self.maybe(2, &mut o.weapon, K::BULLWHIP),
            M::BARBARIAN => self.outfit_barbarian(o),
            M::CAVE_DWELLER => self.outfit_cave_dweller(o),
            M::HEALER => self.outfit_healer(o),
            M::KNIGHT => {
                self.maybe(4, &mut o.weapon, K::LONG_SWORD);
                self.maybe_mail(o);
            }
            M::MONK => {
                o.weapon = (self.rn2(3) == 0).then_some(K::SHURIKEN);
                (o.armor, o.cloak) = (None, Some(K::ROBE));
                self.maybe_none(&mut o.shield);
            }
            M::CLERIC => {
                self.maybe(2, &mut o.weapon, K::MACE);
                self.maybe_mail(o);
                self.maybe(4, &mut o.cloak, K::ROBE);
                self.maybe_mind_helm(o);
                self.maybe_none(&mut o.shield);
            }
            M::RANGER => self.maybe(2, &mut o.weapon, K::ELVEN_DAGGER),
            M::ROGUE => {
                if self.rn2(2) != 0 {
                    o.weapon = Some(self.either(K::SHORT_SWORD, K::ORCISH_DAGGER));
                }
            }
            M::SAMURAI => self.maybe(2, &mut o.weapon, K::KATANA),
            M::VALKYRIE => {
                self.maybe(2, &mut o.weapon, K::WAR_HAMMER);
                self.maybe_mail(o);
            }
            M::WIZARD => self.outfit_wizard(o),
            _ => {} // a tourist's defaults are just fine
        }
    }

    /// C `if (rn2(n)) slot = kind`.
    fn maybe(&mut self, n: u32, slot: &mut Option<K>, kind: K) {
        if self.rn2(n) != 0 {
            *slot = Some(kind);
        }
    }

    /// C `if (rn2(2)) slot = STRANGE_OBJECT`.
    fn maybe_none(&mut self, slot: &mut Option<K>) {
        if self.rn2(2) != 0 {
            *slot = None;
        }
    }

    /// C `rn2(2) ? first : second`.
    fn either(&mut self, first: K, second: K) -> K {
        match self.rn2(2) {
            0 => second,
            _ => first,
        }
    }

    /// C `if (rn2(2)) armor = rnd_class(PLATE_MAIL, CHAIN_MAIL)`.
    fn maybe_mail(&mut self, o: &mut Outfit) {
        if self.rn2(2) != 0 {
            o.armor = Some(self.rnd_class(K::PLATE_MAIL, K::CHAIN_MAIL));
        }
    }

    /// The helm of a healer or a cleric.
    fn maybe_mind_helm(&mut self, o: &mut Outfit) {
        if self.rn2(4) != 0 {
            o.helm = Some(self.either(K::HELM_OF_BRILLIANCE, K::HELM_OF_TELEPATHY));
        }
    }

    // C: part of mk_mplayer (mplayer.c)
    fn outfit_barbarian(&mut self, o: &mut Outfit) {
        if self.rn2(2) != 0 {
            o.weapon = Some(self.either(K::TWO_HANDED_SWORD, K::BATTLE_AXE));
            o.shield = None;
        }
        self.maybe_mail(o);
        o.helm = o.helm.filter(|helm| *helm != K::HELM_OF_BRILLIANCE);
    }

    // C: part of mk_mplayer (mplayer.c)
    fn outfit_cave_dweller(&mut self, o: &mut Outfit) {
        if self.rn2(4) != 0 {
            o.weapon = Some(K::MACE);
        } else {
            self.maybe(2, &mut o.weapon, K::CLUB);
        }
        o.helm = o.helm.filter(|helm| *helm != K::HELM_OF_BRILLIANCE);
    }

    // C: part of mk_mplayer (mplayer.c)
    fn outfit_healer(&mut self, o: &mut Outfit) {
        if self.rn2(4) != 0 {
            o.weapon = Some(K::QUARTERSTAFF);
        } else if self.rn2(2) != 0 {
            o.weapon = Some(self.either(K::UNICORN_HORN, K::SCALPEL));
        }
        self.maybe_mind_helm(o);
        self.maybe_none(&mut o.shield);
    }

    // C: part of mk_mplayer (mplayer.c)
    fn outfit_wizard(&mut self, o: &mut Outfit) {
        if self.rn2(4) != 0 {
            o.weapon = Some(self.either(K::QUARTERSTAFF, K::ATHAME));
        }
        if self.rn2(2) != 0 {
            let (black, silver) = (K::BLACK_DRAGON_SCALE_MAIL, K::SILVER_DRAGON_SCALE_MAIL);
            o.armor = Some(self.either(black, silver));
            o.cloak = Some(K::CLOAK_OF_MAGIC_RESISTANCE);
        }
        self.maybe(4, &mut o.helm, K::HELM_OF_BRILLIANCE);
        o.shield = None;
    }

    // C: part of mk_mplayer (mplayer.c)
    fn mplayer_weapon(
        &mut self,
        mtmp: ActorId,
        weapon: K,
        special: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let otmp = self.mksobj(weapon, true, false);
        let spe = match special {
            true => self.rn1(5, 4) as i8,
            false => self.rn2(4) as i8,
        };
        let (proofed, greased) = match self.rn2(3) {
            0 => (true, false),
            _ => (false, self.rn2(2) == 0),
        };
        let item = &mut self.arena.items[otmp];
        (item.erosion, item.obj.oeroded2, item.enchantment) = (0, 0, spe);
        item.proofed |= proofed;
        item.obj.greased |= greased;
        if special && self.rn2(2) != 0 {
            self.mk_artifact(otmp, false);
        }
        if self.merges(otmp)
            && self.arena.items[otmp].artifact_id.is_none()
            && self.monmightthrowwep(otmp)
        {
            let spear = matches!(item_skill_id(weapon), Some((Skill::Spear, false)));
            let more = self.rn2(if spear { 4 } else { 8 });
            self.arena.items[otmp].quantity += more;
        }
        self.set_own_weight(otmp);
        // mplayers knew better than to overenchant Magicbane
        if self.arena.items[otmp].artifact_id.as_deref() == Some("ART_MAGICBANE") {
            self.arena.items[otmp].enchantment = self.rnd(4) as i8;
        }
        self.mpickobj(mtmp, otmp, events);
    }
}
