//! Statues that come to life, and the trap that is one (trap.c), card T3.

use std::sync::Arc;

use nethacked_arena::{ActorId, ItemId, ItemLocation, MApType};
use nethacked_data::monsters::MonsterSound;
use nethacked_data::{mondata, ItemKindId as K, MonsterSpeciesId as M, RoleId};
use nethacked_dungeon::room::rtype::SHOPBASE;
use nethacked_i18n::{Awakes, Messages, Sense};
use nethacked_types::{Coord, CORPSTAT_FEMALE, CORPSTAT_GENDER, CORPSTAT_HISTORIC, CORPSTAT_MALE};

use crate::events::GameEvent;
use crate::minion::sgn;
use crate::mkobj::species::Mndx;
use crate::mkobj::CorpstatFlags;
use crate::mon_types::MmFlags;
use crate::peace::alignment_type;
use crate::world::{say, SimulationWorld};

/// C `ANIMATE_NORMAL`, `ANIMATE_SHATTER`, `ANIMATE_SPELL` (hack.h).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Animate {
    /// The hero "finds" the monster.
    Normal,
    /// Somebody tries to destroy the statue.
    Shatter,
    /// The stone to flesh spell hits it.
    #[allow(dead_code)] // zap.c stone_to_flesh_obj's (M7)
    Spell,
}

/// C `fail_reason` of `animate_statue`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NotAnimated {
    /// `AS_NO_MON`.
    NoMon,
    /// `AS_MON_IS_UNIQUE`.
    MonIsUnique,
}

/// What `animate_statue` makes of a statue.
#[derive(Debug, Clone, Copy)]
struct Form {
    /// C `mnum`.
    mnum: Mndx,
    /// C `mptr`: a doppelganger's is the statue's own.
    mptr: Mndx,
    golem_xform: bool,
    use_saved_traits: bool,
}

/// A statue on its way to life.
#[derive(Debug, Clone, Copy)]
struct Stirring {
    statue: ItemId,
    mon: ActorId,
    at: Coord,
    cause: Animate,
    how: Awakes,
}

impl SimulationWorld {
    /// C `mk_trap_statue(x, y)`: a "living" statue at `at`.
    // C: trap.c mk_trap_statue
    pub(crate) fn mk_trap_statue(&mut self, at: Coord) {
        let rules = Arc::clone(&self.ruleset);
        let hers = alignment_type(self.hero_alignment()).signum();
        let mut ptr = self.rndmonnum_adj(self.birthplace(), 3, 6);
        // avoid ultimately hostile co-aligned unicorn
        let hostile = |m: Mndx| {
            let d = &rules.monsters[m];
            mondata::is_unicorn(d) && hers == i32::from(sgn(d.maligntyp))
        };
        for _ in 1..10 {
            if !hostile(ptr) {
                break;
            }
            ptr = self.rndmonnum_adj(self.birthplace(), 3, 6);
        }
        let none = CorpstatFlags::default();
        let statue = self.mkcorpstat(K::STATUE, None, Some(ptr), Some(at), none);
        let (species, flags) = (
            self.corpsenm(statue),
            MmFlags::NOCOUNTBIRTH | MmFlags::NOMSG,
        );
        let events = &mut Vec::new();
        let Some(mon) = self.makemon(species, None, flags, events) else {
            return; // should never happen
        };
        for otmp in self.minvent(mon) {
            self.arena.items[otmp].obj.owornmask = 0;
            self.arena.set_location(otmp, ItemLocation::Limbo); // obj_extract_self
            let _ = self.add_to_container(statue, otmp);
        }
        self.container_weight(statue);
        self.mongone(mon, events);
    }

    /// C `cant_revive(&mnum, TRUE, from_obj)` (read.c): the species that a
    /// statue or a corpse of `mnum` gives instead, `None` for its own.
    // C: read.c cant_revive
    fn cant_revive(&self, mnum: Mndx, from_obj: ItemId) -> Option<Mndx> {
        let def = &self.ruleset.monsters[mnum];
        let instead = match def.id? {
            M::GUARD | M::HIGH_CLERIC | M::ALIGNED_CLERIC | M::ANGEL => M::HUMAN_ZOMBIE,
            M::LONG_WORM_TAIL => M::LONG_WORM,
            _ if mondata::unique_corpstat(def)
                && self.arena.items[from_obj].saved_monster_traits.is_none() =>
            {
                M::DOPPELGANGER
            }
            _ => return None,
        };
        self.species_index(instead)
    }

    /// `animate_statue`: what the statue becomes.
    // C: trap.c animate_statue
    fn animated_form(&self, statue: ItemId, cause: Animate) -> Option<Form> {
        let own = self.corpsenm(statue)?;
        let has_omonst = self.arena.items[statue].saved_monster_traits.is_some();
        let form = Form {
            mnum: own,
            mptr: own,
            golem_xform: false,
            use_saved_traits: has_omonst,
        };
        if let Some(mnum) = self.cant_revive(own, statue) {
            let changer = Some(mnum) == self.species_index(M::DOPPELGANGER);
            return Some(Form {
                mnum,
                mptr: if changer { own } else { mnum },
                use_saved_traits: false,
                ..form
            });
        }
        let golem = mondata::is_golem(&self.ruleset.monsters[own]);
        if !golem || cause != Animate::Spell {
            return Some(form);
        }
        // statue of any golem hit by stone-to-flesh becomes flesh golem
        let flesh = self.species_index(M::FLESH_GOLEM)?;
        let golem_xform = own != flesh;
        Some(Form {
            mnum: flesh,
            mptr: flesh,
            golem_xform,
            use_saved_traits: has_omonst && !golem_xform,
        })
    }

    /// `animate_statue`: the monster, by its saved traits or a new one.
    // C: trap.c animate_statue
    fn statue_monster(
        &mut self,
        statue: ItemId,
        form: Form,
        (at, cause): (Coord, Animate),
        events: &mut Vec<GameEvent>,
    ) -> Option<ActorId> {
        let spell = cause == Animate::Spell;
        let item = self.arena.items[statue].clone();
        if form.use_saved_traits {
            // restore a petrified monster
            let mon = self.montraits(&item, form.mptr, (at, spell), events)?;
            let m = &self.arena.actors[mon];
            if m.tameness > 0 && !m.mon.isminion {
                self.wary_dog(mon, true, events);
            }
            return Some(mon);
        }
        let sex = match item.enchantment & CORPSTAT_GENDER {
            CORPSTAT_MALE => MmFlags::MALE,
            CORPSTAT_FEMALE => MmFlags::FEMALE,
            _ => MmFlags::NONE,
        };
        let mut mmflags = MmFlags::NO_MINVENT | MmFlags::NOMSG | sex;
        // statues of unique monsters from bones or wishing end up here, and
        // quest guards of other roles are blocked
        let changer = self.species_index(M::DOPPELGANGER);
        let unique = Some(form.mnum) == changer && Some(form.mptr) != changer;
        if unique || self.foreign_guardian(form) {
            mmflags = mmflags | MmFlags::NOCOUNTBIRTH | MmFlags::ADJACENTOK;
            let mon = self.makemon(changer, Some(at), mmflags, events)?;
            // if hero has protection from shape changers, cham field will be
            // NON_PM; otherwise, set form to match the statue
            if self.arena.actors[mon].mon.cham.is_some() {
                let moving = self.attack.mon_moving;
                let _ = self.newcham(mon, Some(form.mptr), 0, moving, events);
            }
            return Some(mon);
        }
        if spell {
            mmflags = mmflags | MmFlags::ADJACENTOK;
        }
        self.makemon(Some(form.mptr), Some(at), mmflags, events)
    }

    /// `mptr->msound == MS_GUARDIAN && quest_info(MS_GUARDIAN) != mnum`.
    // C: trap.c animate_statue
    fn foreign_guardian(&self, form: Form) -> bool {
        if self.ruleset.monsters[form.mptr].msound != MonsterSound::Guardian {
            return false;
        }
        let quest = nethacked_core::get_role_quest_config_or_default(&self.role_name);
        self.species_named(quest.guardian_name) != Some(form.mnum)
    }

    /// C `animate_statue(statue, x, y, cause, &fail_reason)`: the statue at
    /// `at` comes to life, and is no more.
    // C: trap.c animate_statue
    pub(crate) fn animate_statue(
        &mut self,
        statue: ItemId,
        at: Coord,
        cause: Animate,
        events: &mut Vec<GameEvent>,
    ) -> Result<ActorId, NotAnimated> {
        let Some(form) = self.animated_form(statue, cause) else {
            return Err(NotAnimated::NoMon);
        };
        let Some(mon) = self.statue_monster(statue, form, (at, cause), events) else {
            let own = self.corpsenm(statue).map(|m| &self.ruleset.monsters[m]);
            return Err(match own.is_some_and(mondata::unique_corpstat) {
                true => NotAnimated::MonIsUnique,
                false => NotAnimated::NoMon,
            });
        };
        self.statue_wakes(statue, mon, cause, events);
        let nonliving = self.mdat(mon).is_some_and(mondata::nonliving);
        let how = if !self.canspotmon(&self.arena.actors[mon]) {
            Awakes::Disappears
        } else if form.golem_xform {
            Awakes::TurnsIntoFlesh
        } else if nonliving || self.is_vampshifter(mon) {
            Awakes::Moves
        } else {
            Awakes::ComesToLife
        };
        let s = Stirring {
            statue,
            mon,
            at,
            cause,
            how,
        };
        self.tell_statue_wakes(s, events);
        self.statue_is_gone(s, events);
        for item in self.arena.items_in_container(statue) {
            self.arena.set_location(item, ItemLocation::Limbo); // obj_extract_self
            let _ = self.mpickobj(mon, item, events);
        }
        self.m_dowear(mon, true, events);
        // in case statue is wielded and hero zaps stone-to-flesh at self
        self.remove_worn_item(statue, events);
        self.delobj(statue, events); // statue no longer exists
                                     // avoid hiding under nothing
        if at == self.hero_coord()
            && self.hero.polymorph.is_some()
            && self.youmonst_data().is_some_and(mondata::hides_under)
            && self.arena.items_at_floor(at).is_empty()
        {
            self.plight.uundetected = false;
        }
        Ok(mon)
    }

    /// `animate_statue`: the monster's name, and it neither hides nor
    /// sleeps; a trap always releases a hostile monster.
    // C: trap.c animate_statue
    fn statue_wakes(
        &mut self,
        statue: ItemId,
        mon: ActorId,
        cause: Animate,
        events: &mut Vec<GameEvent>,
    ) {
        // if statue has been named, give same name to the monster
        let unique = self.mdat(mon).is_some_and(mondata::unique_corpstat);
        let name = self.arena.items[statue].obj.oname.clone();
        if let Some(name) = name.filter(|_| !unique) {
            self.christen_monst(mon, &name);
        }
        // mimic statue becomes seen mimic; other hiders won't be hidden
        if self.arena.actors[mon].mon.m_ap_type != MApType::Nothing {
            self.seemimic(mon, events);
        } else {
            self.arena.actors[mon].mon.mundetected = false;
        }
        self.arena.actors[mon].mon.msleeping = false;
        if cause != Animate::Spell {
            // might be petrified pet tossed onto trap
            self.set_mtame(mon, 0);
            self.arena.actors[mon].is_peaceful = false;
            self.set_malign(mon);
        }
    }

    /// `animate_statue`'s line.
    // C: trap.c animate_statue
    fn tell_statue_wakes(&mut self, s: Stirring, events: &mut Vec<GameEvent>) {
        let locale = self.locale;
        let spell = s.cause == Animate::Spell;
        if s.at == self.hero_coord() || spell {
            // "the|your|Manlobbi's statue [of a wombat]"
            let shkp = self.shop_keeper_at(self.arena.actors[s.mon].coord);
            let carried = self.is_carried(s.statue);
            let whose = self.shk_your(s.statue);
            // avoid "of a shopkeeper" if it's Manlobbi himself
            let full = spell && (Some(s.mon) != shkp || carried);
            let what = full.then(|| self.xname_observe(s.statue));
            let line = Messages::statue_awakes(&whose, what.as_deref(), s.how, locale);
            say(events, &line);
        } else if self.hallucination() {
            // they don't know it's a statue
            // not modelled: rndmonnam, what she takes it for (M8)
            say(
                events,
                &Messages::suddenly_seems_more_animated(None, locale),
            );
        } else if s.cause == Animate::Shatter {
            let seen = self
                .cansee(s.at)
                .then(|| (self.shk_your(s.statue), self.xname_observe(s.statue)));
            let seen = seen.as_ref().map(|(w, x)| (w.as_str(), x.as_str()));
            say(
                events,
                &Messages::instead_of_shattering(seen, s.how, locale),
            );
        } else {
            let spotted = self.canspotmon(&self.arena.actors[s.mon]);
            let view = spotted.then(|| self.monster_view(s.mon));
            say(events, &Messages::posing_as_a_statue(view.as_ref(), locale));
            if !spotted && self.blind() {
                self.map_invisible(s.at);
            }
            self.stop_occupation(events);
        }
    }

    /// `animate_statue`: what the hero pays and feels for the statue, if it
    /// is not a monster that struck it.
    // C: trap.c animate_statue
    fn statue_is_gone(&mut self, s: Stirring, events: &mut Vec<GameEvent>) {
        let spe = self.arena.items[s.statue].enchantment;
        let historic = self.role_is(RoleId::Archaeologist) && spe & CORPSTAT_HISTORIC != 0;
        let hers = !self.attack.mon_moving;
        if hers && s.cause != Animate::Normal && self.costly_spot(s.at) {
            let state = &self.arena.items[s.statue].obj;
            let charged = match self.is_carried(s.statue) {
                true => state.unpaid,
                false => !state.no_charge,
            };
            let shkp = match charged {
                true => self.shop_keeper_at(s.at),
                false => None,
            };
            // avoid charging for Manlobbi's statue of Manlobbi
            if let Some(shkp) = shkp.filter(|shkp| *shkp != s.mon) {
                let peaceful = self.arena.actors[shkp].is_peaceful;
                let _ = self.stolen_value(s.statue, s.at, peaceful, false, events);
            }
        }
        if historic && (hers || self.cansee(s.at)) {
            let feels = Messages::you_sense(Sense::Feel, self.unaware(), false, self.locale);
            say(
                events,
                &Messages::historic_statue_is_gone(feels, hers, self.locale),
            );
            if hers {
                self.adjalign_now(-1);
            }
        }
    }

    /// C `shop_keeper(*in_rooms(x, y, SHOPBASE))`.
    fn shop_keeper_at(&mut self, at: Coord) -> Option<ActorId> {
        let room = self.in_rooms(at, SHOPBASE).first().copied()?;
        self.shop_keeper(room)
    }

    /// C `carried(obj)`.
    fn is_carried(&self, obj: ItemId) -> bool {
        self.arena.items[obj].location == ItemLocation::CarriedBy(self.player_id)
    }

    /// C `activate_statue_trap(trap, x, y, shatter)`: the hero stepped onto a
    /// statue trap, found it or tried to break it. The monster it was.
    // C: trap.c activate_statue_trap
    pub(crate) fn activate_statue_trap(
        &mut self,
        trap: Option<Coord>,
        at: Coord,
        shatter: bool,
        events: &mut Vec<GameEvent>,
    ) -> Option<ActorId> {
        if let Some(trap) = trap {
            self.deltrap(trap, events);
        }
        let cause = match shatter {
            true => Animate::Shatter,
            false => Animate::Normal,
        };
        // try to animate the first valid statue: go on only past a unique one
        let mut mtmp = None;
        for otmp in self.arena.items_at_floor(at) {
            if self.otyp(otmp) != Some(K::STATUE) {
                continue;
            }
            match self.animate_statue(otmp, at, cause, events) {
                Ok(mon) => mtmp = Some(mon),
                Err(NotAnimated::MonIsUnique) => continue,
                Err(NotAnimated::NoMon) => {}
            }
            break;
        }
        if self.blind() {
            self.feel_location(at, events); // feel_newsym
        }
        mtmp
    }
}
