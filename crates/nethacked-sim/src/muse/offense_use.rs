//! A monster uses its offensive item (C muse.c `use_offensive`): the attack
//! wands and horns and the wands that fly; the scroll of earth, the camera
//! and the potions it throws are in `scroll_earth.rs`.

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::ItemKindId as K;
use nethacked_types::{Coord, DamageType, ItemClass};

use super::defensive::{MUSE_WAN_TELEPORTATION, MUSE_WAN_UNDEAD_TURNING};
use super::offense::{
    MUSE_CAMERA, MUSE_FIRE_HORN, MUSE_FROST_HORN, MUSE_POT_ACID, MUSE_POT_BLINDNESS,
    MUSE_POT_CONFUSION, MUSE_POT_PARALYSIS, MUSE_POT_SLEEPING, MUSE_SCR_EARTH, MUSE_WAN_COLD,
    MUSE_WAN_DEATH, MUSE_WAN_FIRE, MUSE_WAN_LIGHTNING, MUSE_WAN_MAGIC_MISSILE, MUSE_WAN_SLEEP,
    MUSE_WAN_STRIKING,
};
use crate::events::GameEvent;
use crate::ray::bz_ofs_ad;
use crate::world::SimulationWorld;

/// C `BZ_OFS_WAN(otyp)` (hack.h:1477): a ray wand's kind from
/// `WAN_MAGIC_MISSILE`.
pub(crate) fn bz_ofs_wan(otyp: K) -> i32 {
    let c = |k: K| i32::from(k.obj_index().c_otyp());
    (c(otyp) - c(K::WAN_MAGIC_MISSILE)).abs() % 10
}

/// C `BZ_M_WAND(bztyp)` (hack.h:1490).
const fn bz_m_wand(bztyp: i32) -> i32 {
    -30 - bztyp
}

impl SimulationWorld {
    /// C `use_offensive(mon)`: `mon` does what `find_offensive` chose. 0:
    /// nothing (an exploded wand), 1: it died, 2: it did something and
    /// cannot attack again.
    // C: muse.c use_offensive
    pub fn use_offensive(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> i32 {
        let Some(otmp) = self.attack.muse.offensive else {
            return 0; // C would crash
        };
        // offensive potions are not drunk, they're thrown
        if self.oclass(otmp) != Some(ItemClass::Potion) {
            let i = self.precheck(mon, otmp, events);
            if i != 0 {
                return i;
            }
        }
        let oseen = self.canseemon(&self.arena.actors[mon]);
        match self.attack.muse.has_offense {
            MUSE_WAN_DEATH
            | MUSE_WAN_SLEEP
            | MUSE_WAN_FIRE
            | MUSE_WAN_COLD
            | MUSE_WAN_LIGHTNING
            | MUSE_WAN_MAGIC_MISSILE => self.use_ray_wand(mon, otmp, oseen, events),
            MUSE_FIRE_HORN | MUSE_FROST_HORN => self.use_horn(mon, otmp, events),
            MUSE_WAN_TELEPORTATION | MUSE_WAN_UNDEAD_TURNING | MUSE_WAN_STRIKING => {
                self.use_flying_wand(mon, otmp, oseen, events)
            }
            MUSE_SCR_EARTH => self.use_scr_earth(mon, otmp, oseen, events),
            MUSE_CAMERA => self.flash_camera_at_hero(mon, otmp, events),
            // not modelled: MUSE_SCR_FIRE, which C has under #if 0
            MUSE_POT_PARALYSIS | MUSE_POT_BLINDNESS | MUSE_POT_CONFUSION | MUSE_POT_SLEEPING
            | MUSE_POT_ACID => self.hurl_potion(mon, otmp, events),
            // 0: an exploded wand; any other is C's impossible()
            _ => 0,
        }
    }

    /// `use_offensive`'s ray wands (muse.c:1838-1856).
    // C: muse.c use_offensive
    fn use_ray_wand(
        &mut self,
        mon: ActorId,
        otmp: ItemId,
        oseen: bool,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let otyp = self.otyp(otmp);
        self.mzapwand(mon, otmp, false, events);
        if let (true, Some(kind)) = (oseen, otyp) {
            self.makeknown(kind);
        }
        self.attack.m_using = true;
        self.attack.current_wand = Some(otmp);
        self.attack.buzzer = Some(mon);
        let nd = if otyp == Some(K::WAN_MAGIC_MISSILE) {
            2
        } else {
            6
        };
        let bztyp = otyp.map_or(0, bz_ofs_wan);
        self.buzzfn(mon, bz_m_wand(bztyp), nd, events);
        self.attack.buzzer = None;
        self.attack.current_wand = None;
        self.attack.m_using = false;
        self.wand_used(mon)
    }

    /// `use_offensive`'s fire and frost horns (muse.c:1857-1871).
    // C: muse.c use_offensive
    fn use_horn(&mut self, mon: ActorId, otmp: ItemId, events: &mut Vec<GameEvent>) -> i32 {
        self.mplayhorn(mon, otmp, false, events);
        self.attack.m_using = true;
        self.attack.buzzer = Some(mon);
        self.attack.current_wand = Some(otmp); // needed by zhitu()
        let frost = self.otyp(otmp) == Some(K::FROST_HORN);
        let ad = if frost {
            DamageType::Cold
        } else {
            DamageType::Fire
        };
        let nd = self.rn1(6, 6);
        let bztyp = bz_ofs_ad(ad).unwrap_or(0);
        self.buzzfn(mon, bz_m_wand(bztyp), nd, events);
        self.attack.buzzer = None;
        self.attack.current_wand = None;
        self.attack.m_using = false;
        self.wand_used(mon)
    }

    /// The end of a ray of `use_offensive`: `mon` has used an attack wand
    /// (C `mwandexp`); 1 when it died of the bounce, else 2.
    // C: muse.c use_offensive
    fn wand_used(&mut self, mon: ActorId) -> i32 {
        if let Some(m) = self.arena.actors.get_mut(mon) {
            m.mon.mwandexp = true;
        }
        if self.deadmonster(mon) {
            1
        } else {
            2
        }
    }

    /// C `buzzfn` of `use_offensive`: `buzz` from `mon` toward where it
    /// takes the hero to be, or `buzz_force_miss` when it has never used an
    /// attack wand before: it takes them some time to get used to holding
    /// that much power, so the first shot always misses.
    // C: muse.c use_offensive
    fn buzzfn(&mut self, mon: ActorId, kind: i32, nd: i32, events: &mut Vec<GameEvent>) {
        let m = &self.arena.actors[mon];
        let at = m.coord;
        let dx = (i32::from(m.mon.mux) - at.x as i32).signum();
        let dy = (i32::from(m.mon.muy) - at.y as i32).signum();
        if m.mon.mwandexp {
            self.buzz(kind, nd, at, dx, dy, events);
        } else {
            self.buzz_force_miss(kind, nd, at, dx, dy, events);
        }
    }

    /// C `buzz_force_miss(type, nd, sx, sy, dx, dy)`: a ray that misses
    /// whatever it passes.
    // C: muse.c buzz_force_miss
    fn buzz_force_miss(
        &mut self,
        kind: i32,
        nd: i32,
        at: Coord,
        dx: i32,
        dy: i32,
        events: &mut Vec<GameEvent>,
    ) {
        self.dobuzz(kind, nd, at, dx, dy, true, false, true, events);
    }

    /// `use_offensive`'s wands of teleportation, undead turning and striking
    /// (muse.c:1872-1887): the wand flies at the hero.
    // C: muse.c use_offensive
    fn use_flying_wand(
        &mut self,
        mon: ActorId,
        otmp: ItemId,
        oseen: bool,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        self.attack.zap_oseen = oseen;
        self.mzapwand(mon, otmp, false, events);
        self.attack.m_using = true;
        self.attack.buzzer = Some(mon);
        let range = self.rn1(8, 6);
        self.mbhit(mon, range, Self::mbhitm, Self::bhito, otmp, events);
        self.attack.buzzer = None;
        // note: 'otmp' might have been destroyed (drawbridge destruction)
        self.attack.m_using = false;
        if self.attack.muse.has_offense == MUSE_WAN_STRIKING {
            if let Some(m) = self.arena.actors.get_mut(mon) {
                m.mon.mwandexp = true;
            }
        }
        2
    }
}
