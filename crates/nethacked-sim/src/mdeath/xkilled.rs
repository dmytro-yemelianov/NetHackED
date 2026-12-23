//! The hero kills a monster (D1; C mon.c `killed`, `xkilled`).

use nethacked_arena::{ActorId, ActorRecord, ItemId, ItemLocation};
use nethacked_core::mines::clamp_luck;
use nethacked_core::peace::{adjalign, alignlim, A_NONE};
use nethacked_core::religion::clamp_favor;
use nethacked_core::QuestProgress;
use nethacked_data::items::ITEM_BIG;
use nethacked_data::monsters::MonsterSound;
use nethacked_data::props::intrinsic::INTRINSIC;
use nethacked_data::Prop;
use nethacked_data::{
    mflags, mondata, ItemKindId as K, MonsterDef, MonsterSize, MonsterSpeciesId as Pm,
};
use nethacked_i18n::Messages;
use nethacked_types::{Alignment, Coord, ItemClass};

use crate::events::GameEvent;
use crate::mkobj::species::Mndx;
use crate::monmove::aggress::zombie_form;
use crate::mtravel::is_pit;
use crate::world::{say, SimulationWorld};

/// C `XKILL_GIVEMSG` (hack.h:1368): `xkilled` says "You kill it!".
pub const XKILL_GIVEMSG: u32 = 0;
/// C `XKILL_NOMSG`: no line.
pub const XKILL_NOMSG: u32 = 1;
/// C `XKILL_NOCORPSE`: no corpse and no gift.
pub const XKILL_NOCORPSE: u32 = 2;
/// C `XKILL_NOCONDUCT`: the kill breaks no conduct.
pub const XKILL_NOCONDUCT: u32 = 4;

impl SimulationWorld {
    /// C `killed(mon)`: the hero kills `mon`, with the line.
    // C: mon.c killed
    pub fn killed(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        self.xkilled(mon, XKILL_GIVEMSG, events);
    }

    /// C `xkilled(mon, xkill_flags)`: the hero killed `mon`. In C's order:
    /// the line, the pet's memory of its killer, the death, the gift
    /// (`rn2(6)`), the corpse, then murder, luck, a unicorn, experience and
    /// alignment.
    // C: mon.c xkilled
    pub fn xkilled(&mut self, mon: ActorId, flags: u32, events: &mut Vec<GameEvent>) {
        self.xkilled_as(mon, flags, false, events);
    }

    /// [`Self::xkilled`] with C's `iflags.sad_feeling` (`minliquid` sets it
    /// for a pet the hero does not see), said after the death.
    // not modelled: the mail daemon's scroll of mail, its `mksobj_at`
    // (mon.c:3579), as the engine has no mail (M8)
    // C: mon.c xkilled
    pub(crate) fn xkilled_as(
        &mut self,
        mon: ActorId,
        flags: u32,
        be_sad: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let at = self.arena.actors[mon].coord;
        let wasinside = self.plight.uswallow && self.is_stuck_to(&self.arena.actors[mon]);
        self.arena.actors[mon].hp = 0; // caller will usually have already done this
        if flags & XKILL_NOCONDUCT == 0 {
            nethacked_core::conducts::record_kill(&mut self.conducts);
        }
        if flags & XKILL_NOMSG == 0 {
            let rec = self.arena.actors[mon].clone();
            let view = self.view_of_record(&rec);
            let line = crate::combat::you_kill(&view, self.mon_data(mon), self.locale);
            say(events, &line);
        }
        let (fills, buried) = self.boulder_in_the_pit(mon, at);
        let nocorpse = fills || flags & XKILL_NOCORPSE != 0;
        // your pet knows who just killed it...watch out
        let m = &mut self.arena.actors[mon];
        if let (true, false, Some(edog)) = (m.is_tame, m.mon.isminion, m.mon.edog.as_mut()) {
            edog.killed_by_u = true;
        }
        self.engulfer_keeps_missile(mon, wasinside, events);
        // gd.disintegested: alternate vamp_rise mesg needed if true
        // dispose of monster and make cadaver
        let vamp_rise_msg = if self.attack.stoned {
            self.monstone(mon, events);
            false // monstone's vamp_stone: only vamprises sets it (mon.c:2945)
        } else {
            self.mondead_as(mon, self.dying(nocorpse), events)
        };
        if self.arena.actors[mon].hp > 0 {
            // monster lifesaved; the visible lifesaving's lines are its own
            self.attack.stoned = false;
            if !self.cansee(at) && !vamp_rise_msg {
                say(events, Messages::maybe_not(self.locale));
            }
            return;
        }
        if be_sad {
            say(events, Messages::sad_feeling(self.locale));
        }
        let mndx = self.monsndx(mon); // note: mondead can change mtmp->data
        if std::mem::take(&mut self.attack.stoned) {
            // goto cleanup
        } else if !nocorpse && !self.leaves_nothing_here(mndx) {
            let how = (flags & XKILL_NOMSG != 0, buried);
            self.xkilled_leaves(mon, (mndx, at), how, wasinside, events);
        }
        let rec = self.arena.actors[mon].clone();
        self.punish_the_kill(&rec, mndx, events);
        let nk = mndx.and_then(|m| self.ruleset.monsters[m].id);
        let nk = nk.map_or(0, |id| self.ending.died.get(&id).copied().unwrap_or(0));
        self.award_kill_experience(&rec, u32::from(nk), events);
        self.kill_alignment(&rec, events);
    }

    /// The missile that killed the engulfer the hero is inside goes with its
    /// belongings, unless a potion breaks or it returns to her (C
    /// `gt.thrownobj`; the throw sets it only when it does not return).
    // C: mon.c xkilled
    fn engulfer_keeps_missile(
        &mut self,
        mon: ActorId,
        wasinside: bool,
        events: &mut Vec<GameEvent>,
    ) {
        // not modelled: the heavy iron ball (M7)
        let Some(obj) = self.attack.thrownobj.filter(|_| wasinside) else {
            return;
        };
        if self.arena.items[obj].class != ItemClass::Potion {
            self.mpickobj(mon, obj, events);
            self.attack.thrownobj = None; // let throwing code know
        }
    }

    /// `xkilled`'s `LEVEL_SPECIFIC_NOCORPSE` of the species it died as.
    // C: mon.c xkilled
    fn leaves_nothing_here(&mut self, mndx: Option<Mndx>) -> bool {
        let rules = std::sync::Arc::clone(&self.ruleset);
        mndx.is_some_and(|m| self.level_specific_nocorpse(&rules.monsters[m]))
    }

    /// C `xkilled`'s drops where `mon` died: the treasure, and its corpse
    /// unless the hero was inside it, who is then put back on her square.
    // C: part of mon.c xkilled
    fn xkilled_leaves(
        &mut self,
        mon: ActorId,
        (mndx, at): (Option<Mndx>, Coord),
        (nomsg, burycorpse): (bool, bool),
        wasinside: bool,
        events: &mut Vec<GameEvent>,
    ) {
        if self.accessible(at) || self.is_pool(at) {
            self.death_gift(mon, mndx, (at, nomsg), events);
            // corpse--none if hero was inside the monster
            if !wasinside && self.corpse_chance(mon, None, false, events) {
                let zombie = mndx.and_then(|m| zombie_form(&self.ruleset.monsters[m]));
                self.attack.zombify = self.attack.thrownobj.is_none()
                    && !self.attack.stoned
                    && self.uwep().is_none()
                    && self.zombie_maker(self.player_id)
                    && zombie.is_some();
                let cadaver = self.make_corpse_as(mon, burycorpse, events);
                self.attack.zombify = false;
                if let Some(cadaver) = cadaver.filter(|_| burycorpse && !nomsg) {
                    self.corpse_ends_up_buried(mon, cadaver, at, events);
                }
            }
        }
        if wasinside {
            // poor man's expels(); C's `goto cleanup` skips it (mon.c:3638)
            let here = self.hero_coord();
            self.plight.set_u0(here);
            self.spoteffects_here(true, events);
        }
    }

    /// `xkilled` of a monster trapped in a pit: whether a boulder at the pit
    /// is about to fill it, so that no corpse lies "on top", and whether the
    /// monster's own boulder will bury the corpse.
    // C: mon.c xkilled
    fn boulder_in_the_pit(&self, mon: ActorId, at: Coord) -> (bool, bool) {
        let trapped = self.arena.actors[mon].mon.mtrapped;
        if !trapped || !self.trap_at(at).is_some_and(is_pit) {
            return (false, false);
        }
        let carried = self.m_carrying(mon, K::BOULDER).is_some();
        (self.sobj_here(K::BOULDER, at).is_some(), carried)
    }

    /// `xkilled`: the corpse went into the pit with the monster's boulder.
    // C: mon.c xkilled
    fn corpse_ends_up_buried(
        &mut self,
        mon: ActorId,
        cadaver: ItemId,
        at: Coord,
        events: &mut Vec<GameEvent>,
    ) {
        let buried = matches!(self.arena.items[cadaver].location, ItemLocation::Buried(_));
        let mtmp = self.arena.actors[mon].clone();
        if buried && self.cansee(at) && !mtmp.mon.minvis {
            let whose = self.view_of_record(&mtmp);
            say(
                events,
                &Messages::corpse_ends_up_buried(&whose, self.locale),
            );
        }
    }

    /// C `xkilled`'s "illogical but traditional treasure drop": one kill in
    /// six leaves a random object, but no food and nothing big from a small
    /// monster.
    // C: part of xkilled (mon.c)
    fn death_gift(
        &mut self,
        mon: ActorId,
        mndx: Option<Mndx>,
        (at, nomsg): (Coord, bool),
        events: &mut Vec<GameEvent>,
    ) {
        let rules = std::sync::Arc::clone(&self.ruleset);
        let Some(mdat) = mndx.map(|m| &rules.monsters[m]) else {
            return;
        };
        if self.rn2(6) != 0
            || self.mv_no_corpse(mndx.unwrap_or_default())
            || at == self.hero_coord() // no extra item from swallower or steed
            || mdat.glyph == 'K' // no extra item from kops--too easy to abuse
            || self.arena.actors[mon].mon.mcloned
        {
            return;
        }
        let otmp = self.mkobj(None, true);
        let item = &self.arena.items[otmp];
        let artifact = item.artifact_id.clone();
        let collects = mdat.flags2 & mflags::M2_COLLECT != 0;
        let big = |otyp: Option<K>| otyp.is_some_and(|k| ITEM_BIG[k.index()]);
        let otyp = self.otyp(otmp);
        if item.class == ItemClass::Food && !collects && artifact.is_none() {
            self.delobj(otmp, events);
        } else if mdat.size < MonsterSize::Medium
            && otyp != Some(K::FIGURINE)
            && (item.weight > 30 || big(otyp))
        {
            // the arena records an artifact it frees as made: un-create it after
            self.delobj(otmp, events);
            if let Some(art) = artifact {
                self.arena.artifact_history.remove(&art);
            }
        } else if !self.flooreffects(otmp, at, if nomsg { "" } else { "fall" }, events) {
            self.place_object_with(otmp, at, events);
            self.stackobj(otmp, events);
        }
    }

    /// C `xkilled`'s punishment of bad behavior: a murder, a peaceful one
    /// (`rn2(2)`) or a pet, a unicorn of her own alignment.
    // C: part of xkilled (mon.c)
    fn punish_the_kill(
        &mut self,
        mon: &ActorRecord,
        mndx: Option<Mndx>,
        events: &mut Vec<GameEvent>,
    ) {
        let rules = std::sync::Arc::clone(&self.ruleset);
        let mdat = mndx.map(|m| &rules.monsters[m]);
        let align = self.hero_alignment();
        if mdat.is_some_and(|d| murder(d, mon)) && align != Alignment::Chaotic {
            self.clear_intrinsic(Prop::Telepat, INTRINSIC);
            self.change_luck(-2);
            say(events, Messages::you_murderer(self.locale));
            // not modelled: see_monsters, the map is drawn from the world
        }
        if (mon.is_peaceful && self.rn2(2) == 0) || mon.is_tame {
            self.change_luck(-1);
        }
        let sign = |a: Alignment| match a {
            Alignment::Lawful => 1,
            Alignment::Neutral => 0,
            Alignment::Chaotic | Alignment::Unaligned => -1, // sgn(A_NONE)
        };
        let unicorn = mdat.filter(|d| mondata::is_unicorn(d));
        if unicorn.is_some_and(|d| i32::from(d.maligntyp.signum()) == sign(align)) {
            self.change_luck(-5);
            say(events, Messages::you_feel_guilty(self.locale));
        }
    }

    /// C `xkilled`'s alignment: the quest leader, the nemesis, a guardian, a
    /// priest, a pet or a peaceful one, then the monster's own `malign`. The
    /// engine knows the leader by name (C by `m_id`).
    // C: part of xkilled (mon.c)
    fn kill_alignment(&mut self, mon: &ActorRecord, events: &mut Vec<GameEvent>) {
        let quest = nethacked_core::get_role_quest_config_or_default(&self.role_name);
        let rules = std::sync::Arc::clone(&self.ruleset);
        let mdat = rules.monster_for_actor(mon);
        let sound = |s| mdat.is_some_and(|m| m.msound == s);
        let lim = alignlim(self.scheduler.turn);
        if mon.name.eq_ignore_ascii_case(quest.leader_name) {
            self.killed_the_leader(lim, events); // REAL BAD!
        } else if sound(MonsterSound::Nemesis) {
            // Real good!
            if !self.quest_state.killed_leader {
                self.adjalign_by(lim / 4, lim);
            }
        } else if mon.name.eq_ignore_ascii_case(quest.guardian_name)
            || sound(MonsterSound::Guardian)
        {
            self.adjalign_by(-(lim / 8), lim);
            self.divine_state.favor = clamp_favor(self.divine_state.favor - 1); // u.ugangr++
            self.change_luck(-4);
            let line = match self.hallucination() {
                false => Messages::bad_idea(true, self.locale),
                true => Messages::whoopsie_daisy(self.locale),
            };
            say(events, line);
        } else if is_priest(mdat, mon) {
            let coaligned = mon.alignment == self.hero_alignment();
            self.adjalign_by(if coaligned { -2 } else { 2 }, lim);
            if coaligned {
                self.divine_protection = 0; // cancel divine protection
            }
            let moloch = mon.name.to_ascii_lowercase().contains("moloch");
            if mdat.is_some_and(|m| m.maligntyp == A_NONE) || moloch {
                self.adjalign_by(lim / 4, lim); // BIG bonus
            }
        } else if mon.is_tame {
            self.adjalign_by(-15, lim); // bad!!
            let how = self.hearing();
            let line = match self.hallucination() {
                false => Messages::distant_thunder(how, self.locale),
                true => Messages::studio_audience(how, self.locale),
            };
            if self.you_hear().is_some() {
                say(events, &line);
            }
            // not modelled: the livelog of a murdered pet
        } else if mon.is_peaceful {
            self.adjalign_by(-5, lim);
        }
        // malign was already adjusted for u.ualign.type and randomization
        self.adjalign_by(mon.malign, lim);
    }

    /// C `xkilled` for the hero's own quest leader.
    // C: part of xkilled (mon.c)
    fn killed_the_leader(&mut self, lim: i32, events: &mut Vec<GameEvent>) {
        self.adjalign_by(-(self.alignment_record + lim / 2), lim);
        self.divine_state.favor = clamp_favor(self.divine_state.favor - 7); // u.ugangr += 7
        self.player_luck = clamp_luck(self.player_luck - 20);
        self.quest_state.killed_leader = true; // C leaddead, in m_detach
        let probably = self.quest_state.progress == QuestProgress::Completed;
        say(events, Messages::bad_idea(probably, self.locale));
        // not modelled: context.mon_moving, the hero kills in her own move
        self.anger_quest_guardians(events);
    }

    /// C `adjalign(n)` with the turn's limit.
    fn adjalign_by(&mut self, n: i32, lim: i32) {
        self.alignment_record = adjalign(self.alignment_record, n, lim);
    }
}

/// C `xkilled`'s test of a murder: a peaceful human who is not a role's
/// monster nor a plain human.
// C: part of xkilled (mon.c)
fn murder(mdat: &MonsterDef, mon: &ActorRecord) -> bool {
    let role = mdat
        .id
        .is_some_and(|id| (Pm::ARCHEOLOGIST..=Pm::WIZARD).contains(&id));
    mondata::is_human(mdat)
        && !mondata::always_hostile(mdat)
        && mon.malign <= 0
        && !role
        && mdat.id != Some(Pm::HUMAN)
}

/// C `mtmp->ispriest`, as the engine knows a priest: by species or name.
fn is_priest(mdat: Option<&MonsterDef>, mon: &ActorRecord) -> bool {
    mdat.is_some_and(MonsterDef::is_priest) || mon.name.to_ascii_lowercase().contains("priest")
}
