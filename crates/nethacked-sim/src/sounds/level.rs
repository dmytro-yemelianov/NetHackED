//! The level's sounds (card C1): sounds.c `dosounds`, and mon.c `get_iter_mons`, the walk its
//! room sounds take.

use nethacked_arena::ActorId;
use nethacked_data::mondata;
use nethacked_dungeon::room::rtype::{BARRACKS, VAULT};
use nethacked_dungeon::room::ROOMOFFSET;
use nethacked_i18n::{LevelSound, Messages, VaultSound};
use nethacked_types::{BranchId, Coord, ItemClass};

use crate::actions::stairs::SANCTUM_DEPTH;
use crate::events::GameEvent;
use crate::shk::{cstr, ANY_SHOP};
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `dosounds()`: once a turn, the sounds of the level's special rooms, each by its own
    /// chance; the first that is heard ends the turn's sounds.
    // not modelled: the option `acoustics`, on (the options, M8);
    // Soundeffect, a sound library's (M8)
    // C: sounds.c dosounds
    pub fn dosounds(&mut self, events: &mut Vec<GameEvent>) {
        if self.deaf() || self.plight.uswallow || self.plight.uinwater {
            return;
        }
        let hallu = usize::from(self.hallucination());
        self.water_sounds(hallu, events);
        let f = self.level.flags;
        if f.has_court && self.rn2(200) == 0 && self.throne_mon_sound(events) {
            return;
        }
        if f.has_swamp && self.rn2(200) == 0 {
            let i = self.rn2(2) as usize + hallu;
            say(events, &Messages::swamp_sound(i, self.locale));
            return;
        }
        if f.has_vault && self.rn2(200) == 0 {
            return self.vault_sound(hallu, events);
        }
        if f.has_beehive && self.rn2(200) == 0 && self.beehive_mon_sound(events) {
            return;
        }
        if f.has_morgue && self.rn2(200) == 0 && self.morgue_mon_sound(events) {
            return;
        }
        if f.has_barracks && self.rn2(200) == 0 && self.barracks_sound(hallu, events) {
            return;
        }
        if f.has_zoo && self.rn2(200) == 0 && self.zoo_mon_sound(events) {
            return;
        }
        if f.has_shop && self.rn2(200) == 0 {
            return self.shop_sound(hallu, events);
        }
        let endgame = self.in_endgame() || self.is_sanctum(); // C `Is_astralevel`, `Is_sanctum`
        if f.has_temple && self.rn2(200) == 0 && !endgame && self.temple_priest_sound(events) {
            return;
        }
        if self.is_oracle_level() && self.rn2(400) == 0 {
            self.oracle_sound(events);
        }
    }

    /// C `Is_sanctum(&u.uz)`: Moloch's sanctum, the bottom of Gehennom.
    pub(crate) fn is_sanctum(&self) -> bool {
        self.current_branch == BranchId::Gehennom && self.depth == SANCTUM_DEPTH
    }

    /// C `Is_oracle_level(&u.uz)`.
    // not modelled: the Oracle's level, which the engine does not build (M6b)
    fn is_oracle_level(&self) -> bool {
        false
    }

    /// `dosounds` of a vault (sounds.c:238-276): a guard's footsteps, gold counted or searched
    /// for while the hero is not inside, or Scrooge. A level whose vault is gone loses the flag.
    // C: sounds.c dosounds
    fn vault_sound(&mut self, hallu: usize, events: &mut Vec<GameEvent>) {
        let Some(sroom) = self.search_special(VAULT) else {
            self.level.flags.has_vault = false; // strange ...
            return;
        };
        if !self.gd_sound() {
            return;
        }
        let sound = match self.rn2(2) as usize + hallu {
            1 if self.vault_occupied(cstr(&self.hero_rooms.urooms)) != sroom as u8 + ROOMOFFSET => {
                if self.gold_in_room(sroom) {
                    VaultSound::Counting { hallu: hallu == 1 }
                } else {
                    VaultSound::Searching
                }
            }
            0 | 1 => VaultSound::Footsteps,
            _ => VaultSound::Scrooge,
        };
        if let Some(you) = self.you_hear() {
            let line = Messages::you_hear_sound(you, &LevelSound::Vault(sound), self.locale);
            say(events, &line);
        }
    }

    /// `dosounds` of fountains and sinks (sounds.c:211-222); neither ends the turn's sounds.
    // C: sounds.c dosounds
    fn water_sounds(&mut self, hallu: usize, events: &mut Vec<GameEvent>) {
        let f = self.level.flags;
        let fountain = f.nfountains != 0 && self.rn2(400) == 0;
        if fountain {
            let i = self.rn2(3) as usize + hallu;
            self.hear_level_sound(&LevelSound::Fountain(i), events);
        }
        if f.nsinks != 0 && self.rn2(300) == 0 {
            let i = self.rn2(2) as usize + hallu;
            self.hear_level_sound(&LevelSound::Sink(i), events);
        }
    }

    /// C `You_hear1` of a sound of the level.
    // C: sounds.c dosounds
    fn hear_level_sound(&self, sound: &LevelSound, events: &mut Vec<GameEvent>) {
        if let Some(you) = self.you_hear() {
            say(events, &Messages::you_hear_sound(you, sound, self.locale));
        }
    }

    /// Gold on a square of room `sroom` (C `g_at` over the room's rectangle).
    // C: invent.c g_at
    fn gold_in_room(&self, sroom: usize) -> bool {
        let r = &self.level.rooms[sroom];
        // C `lx..hx`, `ly..hy`: inside the walls
        let (lx, hx) = (r.rect.x1 + 1, r.rect.x2 - 1);
        let (ly, hy) = (r.rect.y1 + 1, r.rect.y2 - 1);
        (lx..=hx).any(|x| {
            (ly..=hy).any(|y| {
                let here = self.arena.items_at_floor(Coord::new_unchecked(x, y));
                here.iter()
                    .any(|&o| self.arena.items[o].class == ItemClass::Coin)
            })
        })
    }

    /// `dosounds` of barracks (sounds.c:286-308): a sleeping mercenary in them, or the sixth
    /// awake one. True when one was heard.
    // C: sounds.c dosounds
    fn barracks_sound(&mut self, hallu: usize, events: &mut Vec<GameEvent>) -> bool {
        let mut count = 0;
        for mon in self.fmon() {
            if self.deadmonster(mon) {
                continue;
            }
            let mercenary = self.mdat(mon).is_some_and(mondata::is_mercenary);
            if mercenary
                && self.mon_in_room(mon, BARRACKS)
                && (self.arena.actors[mon].mon.msleeping || {
                    count += 1;
                    count > 5
                })
            {
                let i = self.rn2(3) as usize + hallu;
                if let Some(you) = self.you_hear() {
                    let line = Messages::you_hear_sound(you, &LevelSound::Barracks(i), self.locale);
                    say(events, &line);
                }
                return true;
            }
        }
        false
    }

    /// `dosounds` of a shop (sounds.c:313-329): a tended shop the hero is not in.
    // C: sounds.c dosounds
    fn shop_sound(&mut self, hallu: usize, events: &mut Vec<GameEvent>) {
        let Some(sroom) = self.search_special(ANY_SHOP) else {
            self.level.flags.has_shop = false; // strange...
            return;
        };
        let rno = sroom as u8 + ROOMOFFSET;
        if self.tended_shop(sroom) && !cstr(&self.hero_rooms.ushops).contains(&rno) {
            let i = self.rn2(2) as usize + hallu;
            if let Some(you) = self.you_hear() {
                let line = Messages::you_hear_sound(you, &LevelSound::Shop(i), self.locale);
                say(events, &line);
            }
            self.noisy_shop(sroom, events);
        }
    }

    /// C `get_iter_mons(bfunc)`: the first living monster on the map, in `fmon`'s order, for
    /// which `bfunc` holds.
    // C: mon.c get_iter_mons
    pub fn get_iter_mons(&self, bfunc: fn(&SimulationWorld, ActorId) -> bool) -> Option<ActorId> {
        self.fmon().into_iter().find(|&m| {
            // C mon_offmap (monst.h:255): `mstate != MON_FLOOR`
            !self.deadmonster(m) && self.arena.actors[m].mon.mstate == 0 && bfunc(self, m)
        })
    }
}
