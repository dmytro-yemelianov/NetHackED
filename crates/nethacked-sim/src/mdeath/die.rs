//! Death (D1; C mon.c `mondead`, `mondied`, `mongone`, `monkilled`,
//! `corpse_chance`, `healmon`).

use nethacked_arena::ActorId;
use nethacked_data::mondata;
use nethacked_data::{MonsterDef, MonsterSpeciesId as Pm};
use nethacked_i18n::{GolemEnd, Inside, Messages};
use nethacked_types::{AttackType, DamageType};

use crate::end::Killer;
use crate::engulf::engulfer_stomach;
use crate::events::GameEvent;
use crate::mgear::species::attacktype;
use crate::mklev::coord_of;
use crate::mkobj::species::Mndx;
use crate::mon_types::MmFlags;
use crate::monnam::mon_pmname;
use crate::world::maybe_half_phys;
use crate::world::{say, SimulationWorld};
use nethacked_i18n::grammar::s_suffix;

/// C `monkilled`'s `how`: the `AD_*` of what killed the monster, or C's
/// `-AD_RBRE` of a disintegration breath.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KilledHow {
    /// An attack or a beam of this damage type.
    Attack(DamageType),
    /// `-AD_RBRE`: disintegrated by a breath.
    Disintegrated,
}

/// C's globals that a death reads: `iflags.sad_feeling` (a pet that died
/// out of the hero's sight), `gd.disintegested` (no corpse is left) and
/// `svc.context.mon_moving` (the monsters' turn, for a vampire that rises).
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Dying {
    pub be_sad: bool,
    pub disintegested: bool,
    pub mon_moving: bool,
}

impl Dying {
    /// A death in water or lava: the sad feeling for a pet that died unseen.
    pub(crate) fn in_liquid(be_sad: bool, mon_moving: bool) -> Self {
        let disintegested = false;
        Self {
            be_sad,
            disintegested,
            mon_moving,
        }
    }
}

impl SimulationWorld {
    /// C `monsndx(mon->data)`: the species of `mon`, an index into the
    /// ruleset's monsters.
    // C: mondata.h monsndx
    pub(crate) fn monsndx(&self, mon: ActorId) -> Option<Mndx> {
        let def = self
            .ruleset
            .monster_for_actor(self.arena.actors.get(mon)?)?;
        self.ruleset
            .monsters
            .iter()
            .position(|d| std::ptr::eq(d, def))
    }

    /// C `mon->data` of a monster that is in the arena.
    pub(crate) fn mon_data(&self, mon: ActorId) -> Option<&MonsterDef> {
        if mon == self.player_id {
            return self.youmonst_data();
        }
        self.ruleset.monster_for_actor(self.arena.actors.get(mon)?)
    }

    /// C's globals of a death that leaves no sad feeling: no corpse when
    /// `disintegested`, and `svc.context.mon_moving` as the world has it.
    pub(crate) fn dying(&self, disintegested: bool) -> Dying {
        let mon_moving = self.attack.mon_moving;
        Dying {
            be_sad: false,
            disintegested,
            mon_moving,
        }
    }

    /// C `mondead(mon)`: `mon` dies, unless an amulet saves it or a vampire
    /// rises; it stays in [`Self::fmon`] with no points until
    /// [`Self::dmonsfree`].
    // C: mon.c mondead
    pub fn mondead(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        self.mondead_as(mon, self.dying(false), events);
    }

    /// [`Self::mondead`] with C's globals of the death. True when a vampire
    /// rose and the hero was told (C `gv.vamp_rise_msg`).
    // C: mon.c mondead
    pub(crate) fn mondead_as(
        &mut self,
        mon: ActorId,
        how: Dying,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        // in case caller hasn't done this; it is on the map until m_detach
        (self.arena.actors[mon].hp, self.arena.actors[mon].is_dead) = (0, false);
        self.lifesaved_monster(mon, events);
        if self.arena.actors[mon].hp > 0 {
            return false;
        }
        // vampire in bat/fog/wolf form reverts to vampire instead of dying
        if self.is_vampshifter(mon) {
            let (rose, told) = self.vamp_rises(mon, how, events);
            if rose {
                return told;
            }
        }
        if how.be_sad {
            say(events, Messages::sad_feeling(self.locale));
        }
        if self.mon_data(mon).and_then(|d| d.id) == Some(Pm::STEAM_VORTEX) {
            let at = self.arena.actors[mon].coord;
            let size = self.rn2(10) as i32 + 5;
            self.create_gas_cloud(at, size, 0, events); // harmless
        }
        // dead vault guard is actually kept at coordinate <0,0> until his
        // temporary corridor to/from the vault has been removed; need to do
        // this after life-saving and before m_detach()
        if self.arena.actors[mon].mon.isgd && !self.grddead(mon, events) {
            return false;
        }
        let mptr = self.monsndx(mon); // save this for m_detach()
        self.true_form_at_death(mon);
        let mndx = self.monsndx(mon);
        self.count_the_dead(mndx);
        if self.is_quest_leader(self.arena.actors[mon].mon.m_id) {
            self.quest_state.leader_is_dead = true;
        }
        // not modelled: the mail daemon's genocide (MAIL_STRUCTURES) (M8)
        if self.mon_data(mon).is_some_and(|d| d.glyph == 'K') {
            self.kop_returns(mon, events);
        }
        // not modelled: logdeadmon, the achievements and the livelog
        let at = self.arena.actors[mon].coord;
        self.level.remembered_unseen.remove(&at); // C unmap_object
        self.m_detach(mon, mptr, true, events);
        false
    }

    /// C `mondead`'s true shape: a chameleon, and a were creature in its
    /// animal form, die as what they are.
    // C: part of mondead (mon.c)
    fn true_form_at_death(&mut self, mon: ActorId) {
        let cham = self.arena.actors[mon].mon.cham.take();
        let rules = std::sync::Arc::clone(&self.ruleset);
        let own = cham.as_ref().and_then(|c| rules.monster_for_species(c));
        if let Some(def) = own {
            let m = rules.monsters.iter().position(|d| std::ptr::eq(d, def));
            if let Some(m) = m {
                self.set_mon_data(mon, m);
            }
            return;
        }
        let human = match self.mon_data(mon).and_then(|d| d.id) {
            Some(Pm::WEREJACKAL) => Pm::HUMAN_WEREJACKAL,
            Some(Pm::WEREWOLF) => Pm::HUMAN_WEREWOLF,
            Some(Pm::WERERAT) => Pm::HUMAN_WERERAT,
            _ => return,
        };
        if let Some(m) = self.species_index(human) {
            self.set_mon_data(mon, m);
        }
    }

    /// C `svm.mvitals[mndx].died++`, which stops at 255.
    fn count_the_dead(&mut self, mndx: Option<Mndx>) {
        let Some(id) = mndx.and_then(|m| self.ruleset.monsters[m].id) else {
            return; // a pack's own species has no count
        };
        let died = self.ending.died.entry(id).or_insert(0);
        *died = died.saturating_add(1);
    }

    /// C `mondead`: a dead Kop may come back, near the stairs down or
    /// anywhere (`rnd(5)`, mon.c:3151).
    // C: part of mondead (mon.c)
    fn kop_returns(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let kind = self.monsndx(mon);
        let stway = self.stairway_find_type_dir(false, false);
        let stway = stway.map(|s| coord_of(&s));
        let at = match (self.rnd(5), stway) {
            (1, Some(at)) => Some(at), // returns near the stairs
            (1 | 2, _) => None,        // randomly
            _ => return,
        };
        self.makemon(kind, at, MmFlags::NONE, events);
    }

    /// C `corpse_chance(mon, magr, was_swallowed)`: whether `mon`, which just
    /// died, may leave a corpse. A lich and Vlad crumble, a gas spore
    /// explodes, a big monster, a golem and a Rider always leave one.
    // C: mon.c corpse_chance
    pub(crate) fn corpse_chance(
        &mut self,
        mon: ActorId,
        mut magr: Option<ActorId>,
        mut was_swallowed: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let rules = std::sync::Arc::clone(&self.ruleset);
        let Some(mdat) = rules.monster_for_actor(&self.arena.actors[mon]) else {
            return false;
        };
        let swallower = self.attack.mswallower;
        let engl = |m: ActorId| {
            self.mdat(m)
                .is_some_and(|d| attacktype(d, AttackType::Engulf))
        };
        if let Some(sw) = swallower.filter(|&m| magr.is_none() && engl(m)) {
            (magr, was_swallowed) = (Some(sw), true); // for gas spore boom
        }
        if mdat.id == Some(Pm::VLAD_THE_IMPALER) || mdat.glyph == 'L' {
            if self.cansee(self.arena.actors[mon].coord) && !was_swallowed {
                let view = self.monster_view(mon);
                say(events, &Messages::body_crumbles(&view, self.locale));
            }
            return false;
        }
        // Gas spores always explode upon death
        if let Some(boom) = mdat.attacks.iter().find(|a| a.at == AttackType::Boom) {
            let (n, d) = match (boom.n, boom.d) {
                (0, 0) => (0, 0),
                (0, d) => (mdat.level + 1, u32::from(d)),
                (n, d) => (u32::from(n), u32::from(d)),
            };
            let tmp = if d > 0 { self.d(n, d) as i32 } else { 0 };
            if let Some(magr) = magr.filter(|_| was_swallowed) {
                self.boom_inside(mon, magr, tmp, events);
                return false;
            }
            self.mon_explodes(mon, boom, events);
            return false;
        }
        if self.level_specific_nocorpse(mdat) {
            return false;
        }
        let mcloned = self.arena.actors[mon].mon.mcloned;
        let big = mondata::bigmonst(mdat) || mdat.id == Some(Pm::LIZARD);
        if (big && !mcloned)
            || mondata::is_golem(mdat)
            || mondata::is_mplayer(mdat)
            || mondata::is_rider(mdat)
            || self.arena.actors[mon].mon.isshk
        {
            return true;
        }
        let rare = u32::from(mdat.frequency < 2);
        let tmp = 2 + rare + u32::from(mondata::verysmall(mdat));
        self.rn2(tmp) == 0
    }

    /// C `LEVEL_SPECIFIC_NOCORPSE(mdat)`: the Rogue level and a level without death drops, and
    /// two of three undead in a graveyard, leave nothing.
    // C: mon.c LEVEL_SPECIFIC_NOCORPSE
    pub(super) fn level_specific_nocorpse(&mut self, mdat: &MonsterDef) -> bool {
        self.is_rogue_level()
            || !self.level.flags.deathdrops
            || (self.level.flags.graveyard && mondata::is_undead(mdat) && self.rn2(3) != 0)
    }

    /// A gas spore explodes inside the engulfer `magr`, which holds the
    /// blast: the hero's stomach, or one that hears it and may rip open.
    // C: mon.c corpse_chance
    fn boom_inside(&mut self, mon: ActorId, magr: ActorId, tmp: i32, events: &mut Vec<GameEvent>) {
        if magr == self.player_id {
            let part = self
                .youmonst_data()
                .map_or(Inside::Stomach, engulfer_stomach);
            say(events, Messages::explosion_in_your(part, self.locale));
            let pm = mon_pmname(self.mdat(mon), &self.arena.actors[mon]);
            let dmg = maybe_half_phys(tmp, self.half_physical_damage());
            self.losehp(
                dmg,
                Killer::an(format!("{} explosion", s_suffix(&pm))),
                events,
            );
            return;
        }
        if let Some(you) = self.you_hear() {
            say(events, &Messages::hear_an_explosion(you, self.locale));
        }
        let m = &mut self.arena.actors[magr];
        m.hp = m.hp.saturating_sub(tmp.max(0) as u32);
        if self.deadmonster(magr) {
            self.mondied(magr, events);
        }
        let rec = self.arena.actors[magr].clone();
        let view = self.monster_view(magr);
        if self.deadmonster(magr) {
            // maybe lifesaved
            if self.canspotmon(&rec) {
                say(events, &Messages::rips_open(&view, self.locale));
            }
        } else if self.canseemon(&rec) {
            say(
                events,
                &Messages::seems_to_have_indigestion(&view, self.locale),
            );
        }
    }

    /// C `mondied(mon)`: `mondead`, and the corpse where it died.
    // C: mon.c mondied
    pub fn mondied(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        self.mondied_as(mon, Dying::default(), events);
    }

    /// [`Self::mondied`] with C's globals of the death.
    // C: mon.c mondied
    pub(crate) fn mondied_as(&mut self, mon: ActorId, how: Dying, events: &mut Vec<GameEvent>) {
        self.mondead_as(mon, how, events);
        if self.arena.actors[mon].hp > 0 {
            return; // lifesaved
        }
        // this assumes that the dead monster's map coordinates remain accurate
        let at = self.arena.actors[mon].coord;
        if self.corpse_chance(mon, None, false, events) && (self.accessible(at) || self.is_pool(at))
        {
            self.make_corpse(mon, events);
        }
    }

    /// C `accessible(x, y)`.
    pub(super) fn accessible(&self, at: nethacked_types::Coord) -> bool {
        crate::props::accessible_at(self.level.get_tile(at))
    }

    /// C `mongone(mon)`: `mon` disappears, not dies: no corpse, and what it
    /// carries is gone but for the Amulet, the invocation items and the
    /// quest artifact.
    // C: mon.c mongone
    pub fn mongone(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        self.arena.actors[mon].hp = 0; // can skip some inventory bookkeeping
                                       // dead vault guard is actually kept at coordinate <0,0> until his
                                       // temporary corridor to/from the vault has been removed
        if self.arena.actors[mon].mon.isgd && !self.grddead(mon, events) {
            return;
        }
        self.unstuck(mon, events);
        self.mdrop_special_objs(mon, events);
        self.discard_minvent(mon, false);
        let mptr = self.monsndx(mon);
        self.m_detach(mon, mptr, false, events);
    }

    /// C `monkilled(mdef, fltxt, how)`: another monster, or a trap, killed
    /// `mdef`; `fltxt` names what did ("" for nothing, `None` for no line).
    // C: mon.c monkilled
    pub fn monkilled(
        &mut self,
        mdef: ActorId,
        fltxt: Option<&str>,
        how: KilledHow,
        events: &mut Vec<GameEvent>,
    ) {
        let rules = std::sync::Arc::clone(&self.ruleset);
        let mptr = rules.monster_for_actor(&self.arena.actors[mdef]);
        let burns = |m: &MonsterDef| mondata::completelyburns(m);
        // `wormno ? worm_known : cansee`: without a tail, its square alone
        let seen = self.worm_known(mdef);
        let mut be_sad = false;
        match fltxt.filter(|_| seen) {
            Some(fltxt) => {
                let destroy = mptr.is_some_and(mondata::nonliving);
                let view = self.monster_view(mdef);
                say(
                    events,
                    &Messages::is_killed_by(destroy, &view, fltxt, self.locale),
                );
            }
            // sad feeling is deferred until after potential life-saving
            None => be_sad = self.arena.actors[mdef].is_tame,
        }
        let ad = |t: DamageType| how == KilledHow::Attack(t);
        let fire_burnt = ad(DamageType::Fire) && mptr.is_some_and(burns);
        let disintegested = ad(DamageType::Digest) || how == KilledHow::Disintegrated || fire_burnt;
        let mon_moving = self.attack.mon_moving;
        let dying = Dying {
            be_sad,
            disintegested,
            mon_moving,
        };
        if disintegested {
            self.mondead_as(mdef, dying, events); // never leaves a corpse
        } else {
            self.mondied_as(mdef, dying, events);
        }
        if self.arena.actors[mdef].hp > 0 {
            return; // life-saved
        }
        let ends = [
            (
                DamageType::Fire,
                GolemEnd::Roast,
                mondata::completelyburns as fn(_) -> _,
            ),
            (DamageType::Rust, GolemEnd::Rust, mondata::completelyrusts),
            (DamageType::Decay, GolemEnd::Rot, mondata::completelyrots),
        ];
        let end = ends
            .iter()
            .find(|(t, _, all)| ad(*t) && mptr.is_some_and(*all));
        if let (true, Some((_, end, _))) = (self.arena.actors[mdef].is_tame, end) {
            let view = self.monster_view(mdef);
            say(events, &Messages::rest_in_peace(&view, *end, self.locale));
        }
    }

    /// C `healmon(mon, amt, overheal)`: `mon` heals `amt`; past its maximum,
    /// the maximum grows by up to `overheal`. Returns the points gained.
    // C: mon.c healmon
    pub fn healmon(&mut self, mon: ActorId, amt: i32, overheal: i32) -> i32 {
        if mon == self.player_id {
            let oldhp = self.arena.actors[mon].hp as i32;
            self.healup(amt, 0, false, false, &mut Vec::new());
            return self.arena.actors[mon].hp as i32 - oldhp;
        }
        let Some(m) = self.arena.actors.get_mut(mon) else {
            return 0;
        };
        let (amt, overheal) = (amt.max(0) as u32, overheal.max(0) as u32);
        let oldhp = m.hp;
        if m.hp + amt > m.max_hp + overheal {
            m.max_hp += overheal;
            m.hp = m.max_hp;
        } else {
            m.hp += amt;
            m.max_hp = m.max_hp.max(m.hp);
        }
        m.hp as i32 - oldhp as i32
    }
}
