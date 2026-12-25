//! The kick of furniture, walls and secret doors (C dokick.c `kick_nondoor`).

use nethacked_core::ac::ArmorSlot;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_i18n::KickLine;
use nethacked_types::{Coord, DoorState, Tile};

use super::Aim;
use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::mon_types::MmFlags;
use crate::peace::alignment_type;
use crate::terrain::damage::ER_NOTHING;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `kick_nondoor(x, y, avrg_attrib)`.
    // C: dokick.c kick_nondoor
    pub(super) fn kick_nondoor(
        &mut self,
        aim: Aim,
        at: Coord,
        tile: &Tile,
        events: &mut Vec<GameEvent>,
    ) {
        let floats = self.levitation();
        match *tile {
            Tile::SecretDoor { .. } | Tile::SecretCorr => {
                if floats || self.rn2(30) as i32 >= self.kick_attrib() {
                    self.kick_ouch(aim, None, events);
                } else if *tile == Tile::SecretCorr {
                    self.kick_says(KickLine::SecretPassage, events);
                    self.exercise(Attr::Dex, true, events);
                    self.level.set_tile(at, Tile::Corr);
                    self.feel_newsym(at, events); // we know it's gone
                    self.unblock_point(at);
                } else {
                    self.kick_secret_door(at, events);
                }
            }
            Tile::Throne { .. }
            | Tile::Fountain { .. }
            | Tile::Sink { .. }
            | Tile::Grave { .. }
            | Tile::Altar { .. }
                if floats =>
            {
                self.kick_dumb(aim, events)
            }
            Tile::Tree { looted, swarm } => self.kick_tree(aim, at, (looted, swarm), events),
            Tile::Throne { looted } => self.kick_throne(aim, at, looted, events),
            Tile::Altar { .. } => self.kick_altar(aim, at, events),
            Tile::Fountain { .. } => self.kick_fountain(aim, events),
            Tile::Sink {
                pudding,
                dishwasher,
                ..
            } => self.kick_sink(aim, at, (pudding, dishwasher), events),
            Tile::Grave { disturbed, .. } => self.kick_grave(aim, at, disturbed, events),
            Tile::IronBars
            | Tile::Stairs { up: true }
            | Tile::BranchStairs { up: true, .. }
            | Tile::Ladder { up: true } => self.kick_ouch(aim, None, events),
            // the stone of an arboreal level has shed and swarmed nothing yet
            _ if self.is_tree(at) => self.kick_tree(aim, at, (false, false), events),
            _ if tile.is_stwall() => self.kick_ouch(aim, None, events),
            _ => self.kick_dumb(aim, events),
        }
    }

    /// `kick_nondoor`: the secret door at `at` is found.
    // C: dokick.c kick_nondoor
    fn kick_secret_door(&mut self, at: Coord, events: &mut Vec<GameEvent>) {
        self.cvt_sdoor_to_door(at);
        let Tile::Door { state, trapped } = *self.level.get_tile(at) else {
            return;
        };
        // don't "kick open" when it's locked unless it also happens to be
        // trapped
        let uncovers = state == DoorState::Locked && !trapped;
        self.kick_says(KickLine::SecretDoor { uncovers }, events);
        self.exercise(Attr::Dex, true, events);
        let state = match state {
            _ if trapped => DoorState::NoDoor,
            DoorState::NoDoor | DoorState::Locked => state,
            _ => DoorState::Open,
        };
        let trap = false;
        self.level.set_tile(
            at,
            Tile::Door {
                state,
                trapped: trap,
            },
        );
        if trapped {
            self.b_trapped("door", true, events);
        }
        self.feel_newsym(at, events); // we know it's gone
        if state != DoorState::Locked {
            self.unblock_point(at);
        }
    }

    /// `kick_nondoor` of a throne.
    // C: dokick.c kick_nondoor
    fn kick_throne(&mut self, aim: Aim, at: Coord, looted: bool, events: &mut Vec<GameEvent>) {
        let (luck, blind) = (self.luck(), self.blind());
        if (luck < 0 || looted) && self.rn2(3) == 0 {
            self.level.set_tile(at, Tile::Room);
            let amount = self.rnd(200);
            self.mkgold(amount, at);
            self.kick_says(KickLine::ThroneDestroyed { blind }, events);
            self.exercise(Attr::Dex, true, events);
        } else if luck > 0 && self.rn2(3) == 0 && !looted {
            let amount = self.rn1(201, 300) as u32;
            self.mkgold(amount, at);
            for _ in 0..(luck + 1).min(6) {
                // LUCKSTONE - 1: the last of the gems of glass
                let gem = self.rnd_class(K::DILITHIUM_CRYSTAL, K::WORTHLESS_VIOLET_GLASS);
                self.mksobj_at(gem, at, false, true);
            }
            self.kick_says(KickLine::ThroneLoot { blind }, events);
            // prevent endless milking
            self.level.set_tile(at, Tile::Throne { looted: true });
        } else if self.rn2(4) == 0 && self.dunlev() < self.dunlevs_in_dungeon(self.current_branch) {
            self.fall_through(false, 0, events);
        } else {
            self.kick_ouch(aim, None, events);
        }
    }

    /// `kick_nondoor` of an altar, whose god minds.
    // C: dokick.c kick_nondoor
    fn kick_altar(&mut self, aim: Aim, at: Coord, events: &mut Vec<GameEvent>) {
        let blind = self.blind();
        self.kick_says(KickLine::Altar { blind }, events);
        self.altar_wrath(at, events);
        if self.rn2(3) == 0 {
            return self.kick_ouch(aim, None, events);
        }
        self.exercise(Attr::Dex, true, events);
    }

    /// `kick_nondoor` of a fountain.
    // C: dokick.c kick_nondoor
    fn kick_fountain(&mut self, aim: Aim, events: &mut Vec<GameEvent>) {
        let blind = self.blind();
        self.kick_says(KickLine::Fountain { blind }, events);
        if self.rn2(3) == 0 {
            return self.kick_ouch(aim, None, events);
        }
        // make metal boots rust
        let boots = self.worn_in(ArmorSlot::Boots);
        if boots.is_some() && self.rn2(3) != 0 {
            let er = self.water_damage(boots, Some("metal boots"), true, events);
            if er == ER_NOTHING {
                self.kick_says(KickLine::BootsGetWet, events);
            }
        }
        self.exercise(Attr::Dex, true, events);
    }

    /// `kick_nondoor` of a grave: a ghoul, or a broken headstone.
    // C: dokick.c kick_nondoor
    fn kick_grave(&mut self, aim: Aim, at: Coord, disturbed: bool, events: &mut Vec<GameEvent>) {
        if self.rn2(4) != 0 {
            return self.kick_ouch(aim, None, events); // minor injury
        }
        if !disturbed && self.rn2(2) == 0 {
            return self.disturb_grave(at, events);
        }
        // destroy the headstone, implicitly destroying any not-yet-created
        // contents
        self.exercise(Attr::Wis, false, events);
        let sign = alignment_type(self.hero_alignment()).signum();
        let minds = self.role_id == Some(nethacked_data::RoleId::Archaeologist)
            || self.role_is(nethacked_data::RoleId::Samurai);
        if minds || (sign == 1 && self.alignment_record > -10) {
            self.adjalign_now(-sign);
        }
        self.level.set_tile(at, Tile::Room);
        self.mksobj_at(K::ROCK, at, true, false);
        self.level.remove_engraving(at); // del_engr_at
        let blind = self.blind();
        self.kick_says(KickLine::HeadstoneBreaks { blind }, events);
    }

    /// C `disturb_grave(x, y)`: the ghoul of the grave at `at`, once.
    // C: engrave.c disturb_grave
    pub(crate) fn disturb_grave(&mut self, at: Coord, events: &mut Vec<GameEvent>) {
        self.kick_says(KickLine::DisturbsUndead, events);
        if let Tile::Grave { disturbed, .. } = self.level.get_tile_mut(at) {
            *disturbed = true;
        }
        let ghoul = self.species_index(M::GHOUL);
        self.makemon(ghoul, Some(at), MmFlags::NONE, events);
        self.exercise(Attr::Wis, false, events);
    }

    /// `kick_nondoor` of a sink, from which a pudding and the dish washer
    /// come once each.
    // C: dokick.c kick_nondoor
    fn kick_sink(
        &mut self,
        aim: Aim,
        at: Coord,
        (pudding, washer): (bool, bool),
        events: &mut Vec<GameEvent>,
    ) {
        let (gend, blind, deaf) = (self.poly_gender(), self.blind(), self.deaf());
        if self.rn2(5) != 0 {
            self.kick_says(KickLine::Klunk { deaf }, events);
            self.exercise(Attr::Dex, true, events);
        } else if !pudding && self.rn2(3) == 0 && !self.species_gone(M::BLACK_PUDDING) {
            if !blind {
                self.kick_says(KickLine::OozeGushes, events);
            } else if let Some(hears) = self.you_hear() {
                let line = nethacked_i18n::Messages::hears_gushing(hears, self.locale);
                crate::world::say(events, &line);
            }
            let kind = self.species_index(M::BLACK_PUDDING);
            self.makemon(kind, Some(at), MmFlags::NOMSG, events);
            self.exercise(Attr::Dex, true, events);
            if let Tile::Sink { pudding, .. } = self.level.get_tile_mut(at) {
                *pudding = true;
            }
        } else if !washer && self.rn2(3) == 0 && !self.species_gone(M::AMOROUS_DEMON) {
            // can't resist...
            self.kick_says(KickLine::DishWasher { blind }, events);
            let male = gend == 1 || (gend == 2 && self.rn2(2) != 0);
            let sex = if male { MmFlags::MALE } else { MmFlags::FEMALE };
            let kind = self.species_index(M::AMOROUS_DEMON);
            self.makemon(kind, Some(at), MmFlags::NOMSG | sex, events);
            if let Tile::Sink { dishwasher, .. } = self.level.get_tile_mut(at) {
                *dishwasher = true;
            }
            self.exercise(Attr::Dex, true, events);
        } else if self.rn2(3) == 0 {
            self.sink_backs_up(at, events);
        } else {
            self.kick_ouch(aim, None, events);
        }
    }
}
