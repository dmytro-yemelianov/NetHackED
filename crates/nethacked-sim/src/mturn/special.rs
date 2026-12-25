//! What some monsters do in their turn (T2; C mon.c `m_respond`,
//! `m_respond_shrieker`, `m_respond_medusa`, monmove.c `mind_blast`,
//! `bee_eat_jelly`, `gelcube_digests`, `find_pmmonst`, `leppie_stash`,
//! `mon_yells`, `watch_on_duty`, `msg_mon_movement`).
#![allow(clippy::ptr_arg)] // C's `events` vector, kept where nothing is said yet

use nethacked_arena::{ActorId, ItemId, MApType};
use nethacked_data::mondata::{mindless, telepathic};
use nethacked_data::{ItemKindId as K, Material, MonsterSound, MonsterSpeciesId as M};
use nethacked_i18n::{Locks, Messages};
use nethacked_types::{AttackType, Buc, Coord, DamageType, DoorState, Tile};

use crate::end::Killer;
use crate::events::GameEvent;
use crate::mdeath::KilledHow;
use crate::mkobj::species::Mndx;
use crate::mon_types::MmFlags;
use crate::props::effects::dist2;
use crate::trap::parts::Part;
use crate::world::{say, SimulationWorld};
use nethacked_types::BOLT_LIM;

impl SimulationWorld {
    /// C `m_respond(mon)`: a shrieker next to the hero shrieks, Medusa in
    /// her sight gazes, an Erinys that sees her tells the others.
    // C: mon.c m_respond
    pub(crate) fn m_respond(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let m = &self.arena.actors[mon];
        let Some(ptr) = self.mdat(mon) else {
            return;
        };
        let (sound, id) = (ptr.msound, ptr.id);
        let next2u = m.coord.chebyshev_distance(self.hero_coord()) <= 1;
        if sound == MonsterSound::Shriek && next2u {
            self.m_respond_shrieker(mon, events);
        }
        if id == Some(M::MEDUSA) && self.couldsee(self.arena.actors[mon].coord) {
            self.m_respond_medusa(mon, events);
        }
        let m = &self.arena.actors[mon];
        if id == Some(M::ERINYS) && !m.is_peaceful && self.m_canseeu(mon) {
            self.aggravate(events);
        }
    }

    /// C `m_respond_shrieker(mon)`: it shrieks, which stops the hero; one in
    /// ten calls a new monster, a purple worm one time in thirteen.
    // C: mon.c m_respond_shrieker
    fn m_respond_shrieker(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        if !self.deaf() {
            let line = Messages::mon_shrieks(&self.monster_view(mon), self.locale);
            say(events, &line);
            self.stop_occupation(events);
        }
        if self.rn2(10) == 0 {
            let species = if self.rn2(13) != 0 {
                None
            } else {
                self.purple_worm_for_the_level()
            };
            self.makemon(species, None, MmFlags::NONE, events);
        }
        self.aggravate(events);
    }

    /// A purple worm, or a baby one where an adult is too strong (C
    /// `montoostrong(PM_PURPLE_WORM, monmax_difficulty_lev())`).
    // C: mon.c m_respond_shrieker
    fn purple_worm_for_the_level(&self) -> Option<Mndx> {
        let ulevel = self.arena.actors[self.player_id].level as i32;
        let maxmlev = (self.hero_level_difficulty() + ulevel) / 2;
        let worm = self.species_index(M::PURPLE_WORM)?;
        let too_strong = self.ruleset.monsters[worm].difficulty as i32 > maxmlev;
        if too_strong {
            self.species_index(M::BABY_PURPLE_WORM)
        } else {
            Some(worm)
        }
    }

    /// C `m_respond_medusa(mon)`: Medusa gazes at the hero with her first
    /// gaze.
    // C: mon.c m_respond_medusa
    fn m_respond_medusa(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let Some(gaze) = self
            .mdat(mon)
            .and_then(|d| d.attacks.iter().find(|a| a.at == AttackType::Gaze).cloned())
        else {
            return;
        };
        self.gazemu(mon, &gaze, events);
    }

    /// C `mind_blast(mon)`: a mind flayer's wave of psychic energy, which
    /// locks on to the hero's telepathy or mind (`rnd(15)`) and to the minds
    /// of the monsters on the other side.
    // C: monmove.c mind_blast
    pub(crate) fn mind_blast(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let locale = self.locale;
        if self.canseemon(&self.arena.actors[mon]) {
            say(
                events,
                &Messages::mon_concentrates(&self.monster_view(mon), locale),
            );
        }
        let at = self.arena.actors[mon].coord;
        if dist2(at, self.hero_coord()) > i64::from(BOLT_LIM * BOLT_LIM) {
            say(events, Messages::psychic_wave(true, false, locale));
            return;
        }
        say(events, Messages::psychic_wave(false, false, locale));
        let peaceful = self.arena.actors[mon].is_peaceful;
        if peaceful && (!self.conflict() || self.resist_conflict(mon)) {
            say(events, Messages::psychic_wave(false, true, locale));
        } else if !self.gods.uinvulnerable {
            self.blast_locks_on_to_you(mon, events);
        }
        self.blast_hits_monsters(mon, events);
    }

    /// The hero is hit when it senses her, through her latent telepathy
    /// (`rn2(2)`), or `rn2(10)` = 0.
    // C: monmove.c mind_blast
    fn blast_locks_on_to_you(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let m_sen = self.sensemon(&self.arena.actors[mon]);
        let latent = self.blind_telepat();
        if !(m_sen || (latent && self.rn2(2) != 0) || self.rn2(10) == 0) {
            return;
        }
        // hiding monsters are brought out of hiding when hit by a psychic
        // blast, so do the same for hiding poly'd hero
        if self.plight.uundetected {
            self.plight.uundetected = false;
        } else if self.u_ap_type() != MApType::Monster {
            self.hero_stops_posing();
        }
        let what = if m_sen {
            Locks::Telepathy
        } else if latent {
            Locks::LatentTelepathy
        } else {
            Locks::Mind // note: hero is never mindless
        };
        say(events, Messages::locks_on_to_you(what, self.locale));
        let mut dmg = self.rnd(15) as i32;
        if self.half_spell_damage() {
            dmg = (dmg + 1) / 2;
        }
        self.losehp(dmg, Killer::an("psychic blast"), events);
    }

    /// The monsters of the other side with a mind: a telepathic one
    /// (`rn2(2)`, or blinded) or one in ten wakes and loses `rnd(15)`.
    // C: monmove.c mind_blast
    fn blast_hits_monsters(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let peaceful = self.arena.actors[mon].is_peaceful;
        for m2 in self.fmon() {
            let Some(m) = self.arena.actors.get(m2) else {
                continue;
            };
            if m.hp == 0 || m.is_peaceful == peaceful || m2 == mon {
                continue;
            }
            let Some(ptr) = self.mdat(m2) else {
                continue;
            };
            if mindless(ptr) {
                continue;
            }
            let telepath = telepathic(ptr);
            let blinded = m.mon.mblinded != 0;
            if !((telepath && (self.rn2(2) != 0 || blinded)) || self.rn2(10) == 0) {
                continue;
            }
            // wake it up first, to bring hidden monster out of hiding
            self.wakeup(m2, false, events);
            if self.cansee(self.arena.actors[m2].coord) {
                say(
                    events,
                    &Messages::locks_on_to(&self.monster_view(m2), self.locale),
                );
            }
            let dmg = self.rnd(15);
            let m = &mut self.arena.actors[m2];
            m.hp = m.hp.saturating_sub(dmg);
            if m.hp == 0 {
                let how = KilledHow::Attack(DamageType::DrainInt);
                self.monkilled(m2, Some(""), how, events);
            }
        }
    }

    /// C `find_pmmonst(pm)`: a living monster of the species on the level,
    /// none when the species is genocided.
    // C: monmove.c find_pmmonst
    pub(crate) fn find_pmmonst(&self, pm: M) -> Option<ActorId> {
        let def = self.ruleset.monster_by_id(pm)?;
        if self.actor_is_genocided(&def.name) {
            return None;
        }
        self.fmon().into_iter().find(|id| {
            let m = &self.arena.actors[*id];
            m.hp > 0 && self.mdat(*id).and_then(|d| d.id) == Some(pm)
        })
    }

    /// C `bee_eat_jelly(mon, obj)`: with no queen bee on the level a killer
    /// bee eats the royal jelly and becomes one. 1 when it died, 0 when it
    /// ate and lived, -1 when it did not eat.
    // C: monmove.c bee_eat_jelly
    pub fn bee_eat_jelly(&mut self, mon: ActorId, obj: ItemId, events: &mut Vec<GameEvent>) -> i32 {
        if self.find_pmmonst(M::QUEEN_BEE).is_some() {
            return -1; // a queen is already present
        }
        let m_delay = match self.arena.items[obj].buc {
            Buc::Blessed => 3,
            Buc::Uncursed => 5,
            Buc::Cursed => 7,
        };
        let obj = if self.arena.items[obj].quantity > 1 {
            self.splitobj(obj, 1)
        } else {
            obj
        };
        if self.canseemon(&self.arena.actors[mon]) {
            let name = self.xname_observe(obj);
            let what = match self.locale {
                nethacked_types::Locale::En => nethacked_i18n::grammar::an(&name),
                nethacked_types::Locale::Uk => name,
            };
            say(
                events,
                &Messages::bee_eats(&self.monster_view(mon), &what, self.locale),
            );
        }
        self.delobj(obj, events);
        let queen = self
            .ruleset
            .monster_by_id(M::QUEEN_BEE)
            .map_or(0, |d| d.level);
        let m = &mut self.arena.actors[mon];
        m.level = m.level.max(queen.saturating_sub(1));
        // transform immediately, then have a short delay
        self.grow_up(mon, None, events);
        let Some(m) = self.arena.actors.get_mut(mon).filter(|m| m.hp > 0) else {
            return 1; // apparently queen bees have been genocided
        };
        (m.mon.mfrozen, m.mon.mcanmove) = (m_delay, false);
        0
    }

    /// C `gelcube_digests(mon)`: a gelatinous cube eats the first organic
    /// thing it carries. 0: that was its move; -1: nothing to eat.
    // C: monmove.c gelcube_digests
    pub(crate) fn gelcube_digests(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> i32 {
        if self.arena.actors[mon].mon.meating != 0 {
            return -1;
        }
        let organic = |w: &Self, o: ItemId| {
            let kind = w.otyp(o);
            kind.is_some_and(|k| w.oc_material(k) <= Material::Wood)
                && w.arena.items[o].artifact_id.is_none()
                && !w.is_achievement_prize(o)
        };
        let pack = self.minvent(mon);
        let Some(otmp) = pack.into_iter().find(|o| organic(self, *o)) else {
            return -1;
        };
        let meating = self.eaten_stat(0, otmp);
        self.arena.actors[mon].mon.meating = meating as i32;
        self.extract_from_minvent(mon, otmp, true, true, events);
        self.m_consume_obj(mon, otmp, true, events);
        0
    }

    /// C `findgold(chain)`: the first gold piece of a monster's pack (the
    /// hero's gold is the purse, `player_gold`).
    // C: steal.c findgold
    pub(crate) fn findgold(&self, owner: ActorId) -> Option<ItemId> {
        let pack = self.minvent(owner).into_iter();
        pack.into_iter()
            .find(|o| self.otyp(*o) == Some(K::GOLD_PIECE))
    }

    /// C `leppie_stash(mon)`: an unseen leprechaun with gold on a room's floor
    /// may bury it (`rn2(4)`).
    // C: monmove.c leppie_stash
    pub(crate) fn leppie_stash(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let Some(m) = self.arena.actors.get(mon) else {
            return;
        };
        let at = m.coord;
        let leppie = self.mdat(mon).and_then(|d| d.id) == Some(M::LEPRECHAUN);
        if !leppie || m.hp == 0 || self.m_canseeu(mon) || self.in_shop_square(at) {
            return;
        }
        if *self.level.get_tile(at) != nethacked_types::Tile::Room || self.trap_at(at).is_some() {
            return;
        }
        if self.rn2(4) == 0 {
            return;
        }
        if let Some(gold) = self.findgold(mon) {
            self.mdrop_obj(mon, gold, false, events);
            if let Some(gold) = self.sobj_here(K::GOLD_PIECE, at) {
                let _ = self.bury_an_obj(gold, events); // g_at
            }
        }
    }

    /// Whether `c` is in a shop.
    fn in_shop_square(&self, c: Coord) -> bool {
        !self
            .in_rooms(c, nethacked_dungeon::room::rtype::SHOPBASE)
            .is_empty()
    }

    /// C `mon_yells(mon, shout)`: a deaf hero sees an angry gesture, one who
    /// hears is told who yells, then the shout.
    // C: monmove.c mon_yells
    pub fn mon_yells(&mut self, mon: ActorId, shout: &str, events: &mut Vec<GameEvent>) {
        let m = &self.arena.actors[mon];
        let spotted = self.canspotmon(m);
        let view = spotted.then(|| self.monster_view(mon));
        if self.deaf() {
            if let Some(view) = view {
                let gesture = self.angry_gesture_of(mon);
                let line = Messages::mon_yells(Some(&view), Some(&gesture), self.locale);
                say(events, &line);
            }
            return;
        }
        say(
            events,
            &Messages::mon_yells(view.as_ref(), None, self.locale),
        );
        say(events, &format!("\"{shout}\""));
    }

    /// What `mon` does to a deaf hero: its own head or arms.
    // C: part of monmove.c mon_yells
    pub(crate) fn angry_gesture_of(&mut self, mon: ActorId) -> String {
        let nolimbs = self.mdat(mon).is_some_and(nethacked_data::mondata::nolimbs);
        let part = if nolimbs { Part::Head } else { Part::Arm };
        let his = crate::seduce::sex_of(self.mon_gender(mon));
        Messages::angry_gesture(nolimbs, his, self.body_part(mon, part), self.locale)
    }

    /// C `watch_on_duty(mon)`: a peaceful watchman in town who sees the hero
    /// (and `!rn2(3)`) catches her picking a lock or digging.
    // C: monmove.c watch_on_duty
    pub fn watch_on_duty(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let m = &self.arena.actors[mon];
        let (peaceful, sees) = (m.is_peaceful, m.mon.mcansee);
        let ahead = self.plight.ahead_of(self.hero_coord());
        let town = ahead.is_some_and(|at| self.in_town(at));
        if peaceful && town && sees && self.m_canseeu(mon) && self.rn2(3) == 0 {
            if let Some(at) = self.picking_lock().filter(|at| self.locked_door(*at)) {
                self.watch_catches_picker(mon, at, events);
            } else if let Some(at) = self.carry.digging.pos.filter(|_| self.is_digging()) {
                self.watch_dig(Some(mon), at, false, events);
            }
        }
    }

    /// `watch_on_duty` when she picks the lock at `at`: a warning, then the
    /// guards. C keeps `D_WARNED` in the bit of the door's trap (rm.h:270).
    // C: monmove.c watch_on_duty
    fn watch_catches_picker(&mut self, mon: ActorId, at: Coord, events: &mut Vec<GameEvent>) {
        if !self.couldsee(self.arena.actors[mon].coord) {
            return;
        }
        let Tile::Door { trapped, .. } = self.level.get_tile_mut(at) else {
            return;
        };
        let warned = std::mem::replace(trapped, true);
        let shout = Messages::watch_shouts_at_picker(warned, self.locale);
        self.mon_yells(mon, shout, events);
        if warned {
            self.angry_guards(self.deaf(), events);
        }
        self.stop_occupation(events);
    }

    /// Whether `at` is a door with `D_LOCKED`.
    fn locked_door(&self, at: Coord) -> bool {
        let state = DoorState::Locked;
        matches!(self.level.get_tile(at), Tile::Door { state: s, .. } if *s == state)
    }

    /// C `msg_mon_movement(mon, from)` (monmove.c): the line for a monster
    /// seen to move.
    // not modelled: the option mon_movement (a11y), off by default, which the
    // engine does not have, with its line's `Monnam` (M8)
    // C: monmove.c msg_mon_movement
    pub fn msg_mon_movement(&mut self, _mon: ActorId, _from: Coord, _events: &mut Vec<GameEvent>) {}
}
