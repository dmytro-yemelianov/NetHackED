//! What happens as a monster takes up an item, and what the hero sees or
//! hears of it (C muse.c `precheck`, `mzapwand`, `mplayhorn`, `mreadmsg`,
//! `mquaffmsg`).

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::{ItemClass, MonsterSpeciesId as Pm};
use nethacked_i18n::monnam::{
    mon_nam, x_monnam, Article, AUGMENT_IT, SUPPRESS_INVISIBLE, SUPPRESS_IT, SUPPRESS_SADDLE,
};
use nethacked_i18n::objnam;
use nethacked_i18n::{Messages, MuseSound};
use nethacked_types::{Buc, DamageType, BOLT_LIM};

use crate::events::GameEvent;
use crate::mdeath::KilledHow;
use crate::mon_types::MmFlags;
use crate::pets::same_race;
use crate::props::effects::dist2;
use crate::seduce::sex_of;
use crate::world::{say, SimulationWorld};

/// C `WAND_BACKFIRE_CHANCE` (hack.h:1410).
const WAND_BACKFIRE_CHANCE: u32 = 100;

impl SimulationWorld {
    /// C `precheck(mon, obj)`: what may happen as `mon` takes up `obj`: a
    /// ghost or a djinni in a potion, a cursed wand that explodes. 0: nothing
    /// happened, 1: it died, 2: it can do nothing more.
    // C: muse.c precheck
    pub fn precheck(&mut self, mon: ActorId, obj: ItemId, events: &mut Vec<GameEvent>) -> i32 {
        let vis = self.cansee(self.arena.actors[mon].coord);
        let item = &self.arena.items[obj];
        let (class, cursed) = (item.class, item.buc == Buc::Cursed);
        if class == ItemClass::Potion {
            // typed: muse.c:72 objdescr_is(obj, "milky")
            if self.objdescr_is(obj, "milky") {
                if let Some(r) = self.potion_occupant(mon, obj, Pm::GHOST, vis, events) {
                    return r;
                }
            }
            // typed: muse.c:99 objdescr_is(obj, "smoky")
            if self.objdescr_is(obj, "smoky") {
                if let Some(r) = self.potion_occupant(mon, obj, Pm::DJINNI, vis, events) {
                    return r;
                }
            }
        }
        if class == ItemClass::Wand && cursed && self.rn2(WAND_BACKFIRE_CHANCE) == 0 {
            return self.wand_backfires(mon, obj, vis, events);
        }
        0
    }

    /// C `precheck`'s ghost of a milky potion or djinni of a smoky one
    /// (muse.c:72-130): `Some` of what `precheck` returns when it comes out.
    // C: muse.c precheck
    fn potion_occupant(
        &mut self,
        mon: ActorId,
        obj: ItemId,
        who: Pm,
        vis: bool,
        events: &mut Vec<GameEvent>,
    ) -> Option<i32> {
        let mndx = self.species_index(who)?;
        // C POTION_OCCUPANT_CHANCE (hack.h:1409)
        let born = u32::from(self.births.get(&who).copied().unwrap_or(0));
        if self.is_gone(mndx) || self.rn2(13 + 2 * born) != 0 {
            return None;
        }
        let rules = std::sync::Arc::clone(&self.ruleset);
        let at = self.arena.actors[mon].coord;
        let Some(cc) = self.enexto(at, &rules.monsters[mndx]) else {
            return Some(0);
        };
        self.mquaffmsg(mon, obj, events);
        self.m_useup(mon, obj, events);
        let Some(made) = self.makemon(Some(mndx), Some(cc), MmFlags::NOMSG, events) else {
            if vis {
                say(events, Messages::potion_turns_out_empty(self.locale));
            }
            return Some(2);
        };
        if who == Pm::GHOST {
            if vis {
                let view = self.monster_view(mon);
                // not modelled: rndmonnam for a hallucinating hero (M8)
                say(
                    events,
                    &Messages::bottle_ghost_emerges(&view, None, self.locale),
                );
                say(events, &Messages::frightened_to_death(&view, self.locale));
            }
            self.paralyze_monst(mon, 3);
        } else {
            self.djinni_freed(made, vis, events);
        }
        Some(2)
    }

    /// The djinni of a smoky potion a monster drinks (muse.c:111-128).
    // C: muse.c precheck
    fn djinni_freed(&mut self, djinni: ActorId, vis: bool, events: &mut Vec<GameEvent>) {
        let view = self.monster_view(djinni);
        if vis {
            say(
                events,
                &Messages::djinni_emerges_in_smoke(&view, self.locale),
            );
        }
        say(
            events,
            &Messages::mon_speaks(vis.then_some(&view), self.locale),
        );
        // not modelled: SetVoice (M8)
        if self.rn2(2) != 0 {
            say(events, Messages::djinni_freed_line(true, self.locale));
            self.arena.actors[djinni].is_peaceful = true;
            self.set_malign(djinni);
        } else {
            say(events, Messages::djinni_freed_line(false, self.locale));
            if vis {
                say(events, &Messages::muse_mon_vanishes(&view, self.locale));
            }
            self.mongone(djinni, events);
        }
    }

    /// C `precheck`'s cursed wand that explodes (muse.c:131-158).
    // C: muse.c precheck
    fn wand_backfires(
        &mut self,
        mon: ActorId,
        obj: ItemId,
        vis: bool,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let spe = i32::from(self.arena.items[obj].enchantment);
        let dam = self.d((spe + 2).max(0) as u32, 6) as i32;
        if vis {
            let view = self.monster_view(mon);
            let wand = self.xname_observe(obj);
            say(
                events,
                &Messages::zaps_and_explodes(&view, &wand, self.locale),
            );
        } else if self.you_hear().is_some() {
            // not modelled: Soundeffect (M8)
            let near = self.heard_nearby(mon);
            let line =
                Messages::you_hear_muse(MuseSound::ZapExplosion, near, self.unaware(), self.locale);
            say(events, &line);
        }
        self.m_useup(mon, obj, events);
        let m = &mut self.arena.actors[mon];
        let left = i64::from(m.hp) - i64::from(dam);
        m.hp = left.max(0) as u32;
        if left < 1 {
            let how = KilledHow::Attack(DamageType::RandomBreath);
            self.monkilled(mon, Some(""), how, events);
            return 1;
        }
        let muse = &mut self.attack.muse;
        (muse.has_defense, muse.has_offense, muse.has_misc) = (0, 0, 0);
        0
    }

    /// The near or far of C's `You_hear` of a monster's wand or horn
    /// (muse.c:142, 176, 204): within 9 squares, or 5 out of the hero's
    /// line of sight.
    fn heard_nearby(&self, mon: ActorId) -> bool {
        let at = self.arena.actors[mon].coord;
        let range = if self.couldsee(at) {
            BOLT_LIM + 1
        } else {
            BOLT_LIM - 3
        };
        dist2(at, self.hero_coord()) <= i64::from(range * range)
    }

    /// C `mzapwand(mon, obj, self)`: the line of a monster that zaps a wand,
    /// and the charge it takes; the hero forgets the charges of a wand she
    /// does not see.
    // C: muse.c mzapwand
    pub fn mzapwand(
        &mut self,
        mon: ActorId,
        obj: ItemId,
        self_zap: bool,
        events: &mut Vec<GameEvent>,
    ) {
        if self.arena.items[obj].enchantment < 1 {
            return; // C's impossible()
        }
        if !self.canseemon(&self.arena.actors[mon]) {
            // not modelled: Soundeffect (M8)
            if self.you_hear().is_some() {
                let near = self.heard_nearby(mon);
                let line =
                    Messages::you_hear_muse(MuseSound::Zap, near, self.unaware(), self.locale);
                say(events, &line);
            }
            self.unknow_object(obj); // hero loses info when unseen obj is used
        } else if self_zap {
            let view = self.monster_view(mon);
            let wand = self.doname_observe(obj);
            say(
                events,
                &Messages::zaps_himself_with(&view, &wand, self.locale),
            );
        } else {
            let view = self.monster_view(mon);
            let wand = self.xname_observe(obj);
            say(events, &Messages::mon_zaps(&view, &wand, self.locale));
            self.stop_occupation(events);
        }
        self.arena.items[obj].enchantment -= 1;
    }

    /// C `mplayhorn(mon, obj, self)`: the line of a monster that plays a
    /// horn, and the charge it takes.
    // C: muse.c mplayhorn
    pub fn mplayhorn(
        &mut self,
        mon: ActorId,
        obj: ItemId,
        self_play: bool,
        events: &mut Vec<GameEvent>,
    ) {
        if !self.canseemon(&self.arena.actors[mon]) {
            // not modelled: Soundeffect (M8)
            if self.you_hear().is_some() {
                let near = self.heard_nearby(mon);
                let line =
                    Messages::you_hear_muse(MuseSound::Horn, near, self.unaware(), self.locale);
                say(events, &line);
            }
            self.unknow_object(obj); // hero loses info when unseen obj is used
        } else {
            self.observe_object(obj);
            let mut horn = self.xname_observe(obj);
            // C QBUFSZ (global.h)
            if horn.len() >= 128 {
                horn = self.simpleonames(obj);
            }
            let view = self.monster_view(mon);
            say(
                events,
                &Messages::plays_horn_at(&view, &horn, self_play, self.locale),
            );
            if let Some(kind) = self.otyp(obj) {
                self.makeknown(kind);
            }
            if !self_play {
                self.stop_occupation(events);
            }
        }
        self.arena.items[obj].enchantment -= 1; // use a charge
    }

    /// C `mreadmsg(mon, obj)`: the hero sees or hears a monster read a
    /// scroll; an unseen scroll's label is told unless she is deaf.
    // not modelled: flash_mon of a sensed monster (M8)
    // C: muse.c mreadmsg
    pub fn mreadmsg(&mut self, mon: ActorId, obj: ItemId, events: &mut Vec<GameEvent>) {
        let m = &self.arena.actors[mon];
        let vismon = self.canseemon(m);
        if !vismon && self.deaf() {
            return; // no feedback
        }
        self.observe_object(obj); // seeing/hearing scroll read reveals its label
        let onambuf = match vismon {
            true => self.singular_observe(obj, &objnam::doname),
            false => self.singular_observe(obj, &objnam::ansimpleoname),
        };
        let view = self.monster_view(mon);
        if vismon {
            say(events, &Messages::mon_reads(&view, &onambuf, self.locale));
        } else {
            let who = self.reader_heard(mon);
            let confused = self.arena.actors[mon].mon.mconf;
            let dreams = self.unaware(); // You_hear's dream form
            let line = Messages::you_hear_reading(&who, &onambuf, confused, dreams, self.locale);
            say(events, &line);
        }
        if self.arena.actors[mon].mon.mconf {
            let who = match vismon {
                true => mon_nam(&view, self.locale),
                false => sex_of(self.mon_gender(mon)).he(self.locale).to_string(), // mhe
            };
            say(events, &Messages::mispronounces(&who, self.locale));
        }
    }

    /// The `x_monnam` of an unseen monster that reads (muse.c:262-277): what
    /// it is when the hero has seen it or it is of her race; an unseen spot
    /// near her is remembered.
    // C: muse.c mreadmsg
    fn reader_heard(&mut self, mon: ActorId) -> String {
        let m = &self.arena.actors[mon];
        let mdat = self.ruleset.monster_for_actor(m);
        let similar = match (self.youmonst_data(), mdat) {
            (Some(you), Some(it)) => same_race(you, it),
            _ => false,
        };
        // shopkeepers aren't unique monsters but since they have distinct
        // names, treat them as such
        let uniqmon = mdat.is_some_and(|d| d.is_unique) || m.mon.isshk;
        let recognize = !self.hallucination() && (m.mon.meverseen || (similar && !uniqmon));
        let it = if recognize { SUPPRESS_IT } else { AUGMENT_IT };
        let mflags = SUPPRESS_INVISIBLE | SUPPRESS_SADDLE | it;
        let at = m.coord;
        if !self.sensemon(m) && self.couldsee(at) && dist2(at, self.hero_coord()) <= 100 {
            // remember it if the spot is within line of sight and relatively
            // close
            self.map_invisible(at);
        }
        let view = if recognize {
            self.monster_view(mon)
        } else {
            self.augmented_view(mon)
        };
        x_monnam(&view, Article::A, None, mflags, false, self.locale)
    }

    /// C `mquaffmsg(mon, obj)`: the hero sees or hears a monster drink.
    // not modelled: Soundeffect (M8)
    // C: muse.c mquaffmsg
    pub fn mquaffmsg(&mut self, mon: ActorId, obj: ItemId, events: &mut Vec<GameEvent>) {
        if self.canseemon(&self.arena.actors[mon]) {
            self.observe_object(obj);
            let view = self.monster_view(mon);
            let potion = self.singular_observe(obj, &objnam::doname);
            say(events, &Messages::mon_drinks(&view, &potion, self.locale));
        } else if !self.deaf() {
            let line = Messages::you_hear_chugging(self.unaware(), self.locale);
            say(events, &line);
        }
    }
}
