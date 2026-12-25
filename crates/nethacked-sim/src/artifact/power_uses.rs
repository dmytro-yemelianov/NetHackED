//! The powers that `#invoke` lets out (C artifact.c).

use nethacked_arena::{ActorId, DLevel, ItemId};
use nethacked_data::artifacts::artifact_role_matches;
use nethacked_data::mondata::{is_demon, is_dlord, is_dprince};
use nethacked_data::props::intrinsic::TIMEOUT;
use nethacked_data::{ItemKindId as K, MonsterSound, MonsterSpeciesId as M, Prop};
use nethacked_i18n::{t_branch, InvokeLine, Messages, UntrapLine};
use nethacked_types::{Buc, Direction, Locale, SkillLevel};

use crate::afflict::SICK_ALL;
use crate::dungeon::{branch_level, DungeonDef};
use crate::events::GameEvent;
use crate::monmove::isok;
use crate::muse::MIGR_RANDOM;
use crate::question::ItemsAsk;
use crate::throw::Shot;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    // C: artifact.c invoke_taming
    pub(super) fn invoke_taming(&mut self, events: &mut Vec<GameEvent>) {
        let pseudo = self.mksobj(K::SCR_TAMING, false, false);
        self.arena.items[pseudo].buc = Buc::Uncursed;
        self.seffect_taming(pseudo, events);
        self.obfree(pseudo);
    }

    // C: artifact.c invoke_healing
    pub(super) fn invoke_healing(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let upolyd = self.hero.upolyd();
        let (hp, max) = if upolyd { self.form_hp() } else { self.uhp() };
        let healamt = (max + 1 - hp) / 2;
        let creamed = self.plight.ucreamed;
        let ill = self.uprop(Prop::Sick).intrinsic != 0 || self.slimed_left() != 0;
        let blinded = self.uprop(Prop::Blinded);
        let timed = self.hero.afflictions.transient.blinded;
        // C: youprop.h Blinded is a truth value
        if healamt != 0 || ill || u32::from(self.blinded()) > creamed {
            self.invoke_line(InvokeLine::Better { slightly: false }, events);
        }
        if healamt == 0 && !ill && timed <= creamed {
            self.nothing_special(obj, events);
            return;
        }
        // when healing temporary blindness, might still be blind
        let slightly = healamt == 0 && !ill && blinded.intrinsic & !TIMEOUT != 0;
        self.invoke_line(InvokeLine::Better { slightly }, events);
        if healamt > 0 {
            match upolyd {
                true => self.set_form_hp(hp + healamt, max),
                false => self.set_uhp(hp + healamt, max),
            }
        }
        self.make_sick(0, None, false, SICK_ALL, events);
        if self.slimed_left() != 0 {
            self.make_slimed(0, None, events);
        }
        if timed > creamed {
            self.make_blinded(creamed, false, events);
        }
    }

    // C: artifact.c invoke_energy_boost
    pub(super) fn invoke_energy_boost(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let lacks = self.player_max_pw.saturating_sub(self.player_pw);
        let epboost = match (self.player_max_pw + 1).saturating_sub(self.player_pw) / 2 {
            121.. => 120, // arbitrary
            0..12 => lacks,
            boost => boost,
        };
        if epboost == 0 {
            self.nothing_special(obj, events);
            return;
        }
        self.player_pw += epboost;
        self.invoke_line(InvokeLine::ReEnergized, events);
    }

    /// `invoke_untrap` with the direction given. What it asks then takes its
    /// time when it is answered.
    // C: artifact.c invoke_untrap
    pub(crate) fn invoke_untrap(
        &mut self,
        obj: ItemId,
        (dx, dy, _): (i32, i32, i32),
        events: &mut Vec<GameEvent>,
    ) {
        let here = self.hero_coord();
        let took = match isok(here.x as i32 + dx, here.y as i32 + dy) {
            Some(at) => self.untrap(true, at, None, events) != 0,
            None => {
                let line = Messages::untrap_line(UntrapLine::PerilsBeyondGrasp, self.locale);
                say(events, line);
                false
            }
        };
        if !took {
            self.set_invoke_age(obj, 0); // don't charge for changing their mind
        }
        self.untrap_is_invoked(obj);
        self.command_time(took && !self.asks_to_untrap());
    }

    /// `invoke_charge_obj` of `otmp`; `None`: gold.
    // C: artifact.c invoke_charge_obj
    pub(crate) fn invoke_charge_obj(
        &mut self,
        obj: ItemId,
        otmp: Option<ItemId>,
        events: &mut Vec<GameEvent>,
    ) {
        let role = (self.arti(obj)).and_then(|a| self.ruleset.artifacts[a.m].role.clone());
        let hers = role.is_none_or(|role| artifact_role_matches(&role, self.role_name()));
        let how = match self.arena.items[obj].buc {
            Buc::Blessed if !hers => Buc::Uncursed,
            buc => buc,
        };
        match otmp {
            Some(otmp) => self.recharge(otmp, how, events),
            None => say(events, Messages::feeling_of_loss(self.locale)),
        }
        self.command_time(true);
    }

    /// Whether a portal can lead to the dungeon `dnum`.
    // C: part of artifact.c invoke_create_portal
    fn portal_dungeons(&self) -> Vec<usize> {
        let tutorial = self.dungeon.topology.tutorial_dnum;
        let reached = |&(i, _): &(usize, &DungeonDef)| i as i16 != tutorial;
        let all = self.dungeon.dungeons.iter().enumerate();
        let known = all.filter(reached).filter(|(_, d)| d.dunlev_ureached != 0);
        known.map(|(i, _)| i).collect()
    }

    /// Asks where the portal leads, if she knows more than one dungeon.
    // C: part of artifact.c invoke_create_portal
    pub(super) fn ask_for_portal(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let dungeons = self.portal_dungeons();
        if dungeons.len() <= 1 {
            let only = dungeons.first().copied().unwrap_or(0);
            self.invoke_create_portal(obj, Some(only), events);
            return;
        }
        let name = |&i: &usize| match self.locale {
            Locale::En => self.dungeon.dungeons[i].dname.clone(),
            uk => t_branch(
                branch_level(DLevel {
                    dnum: i as i16,
                    dlevel: 1,
                })
                .0,
                uk,
            )
            .into(),
        };
        let rows = Self::text_rows(dungeons.iter().map(name));
        let title = Messages::portal_to_which(self.locale);
        self.ask_items(ItemsAsk::InvokePortal { obj, dungeons }, title.into(), rows);
    }

    /// `invoke_create_portal` with the dungeon chosen; `None`: none is. She
    /// goes to the closest level of it that she knows.
    // not modelled: next_to_u, a pet on a leash (M8)
    // C: artifact.c invoke_create_portal
    pub(crate) fn invoke_create_portal(
        &mut self,
        obj: ItemId,
        dnum: Option<usize>,
        events: &mut Vec<GameEvent>,
    ) {
        let Some(dnum) = dnum else {
            self.nothing_special(obj, events);
            return;
        };
        let dungeon = &self.dungeon.dungeons[dnum];
        let deeper = dungeon.depth_start >= self.cur_depth();
        let newlev = DLevel {
            dnum: dnum as i16,
            dlevel: if deeper {
                dungeon.entry_lev
            } else {
                dungeon.dunlev_ureached
            },
        };
        if self.hero_has_amulet()
            || self.in_endgame()
            || self.lev_in_endgame(newlev)
            || newlev.dnum == self.u_uz().dnum
        {
            self.invoke_line(InvokeLine::Disoriented, events);
            return;
        }
        let blind = self.blind();
        self.invoke_line(InvokeLine::Portal { blind }, events);
        self.goto_newlevel(newlev, false, false, events);
    }

    // C: artifact.c invoke_create_ammo
    pub(super) fn invoke_create_ammo(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let otmp = self.mksobj(K::ARROW, true, false);
        let (buc, bknown) = (self.arena.items[obj].buc, self.arena.items[obj].obj.bknown);
        let more = match buc {
            Buc::Blessed => self.rnd(10),
            Buc::Cursed => 0,
            Buc::Uncursed => self.rnd(5),
        };
        let arrows = &mut self.arena.items[otmp];
        (arrows.buc, arrows.obj.bknown) = (buc, bknown);
        (arrows.erosion, arrows.obj.oeroded2) = (0, 0);
        match buc {
            Buc::Blessed => arrows.enchantment = arrows.enchantment.max(0),
            Buc::Cursed => arrows.enchantment = arrows.enchantment.min(0),
            Buc::Uncursed => {}
        }
        arrows.quantity += more;
        self.set_own_weight(otmp);
        let fall = self.aobjnam_observe(otmp, Some(Messages::fall_verb(self.locale)));
        let line = Messages::suddenly_fall_out(&fall, self.locale);
        self.hold_another_object(otmp, Some(line), None, events);
    }

    /// Whether `invoke_banish` works on the monster.
    // C: part of artifact.c invoke_banish
    fn may_be_banished(&self, mtmp: ActorId) -> bool {
        let at = self.arena.actors[mtmp].coord;
        !self.deadmonster(mtmp)
            && self.couldsee(at)
            && self.mdat(mtmp).is_some_and(|d| {
                (is_demon(d) || d.glyph == 'i') && d.msound != MonsterSound::Nemesis
            })
    }

    // C: artifact.c invoke_banish
    pub(super) fn invoke_banish(&mut self, events: &mut Vec<GameEvent>) {
        let (mut nvanished, mut nstayed) = (0, 0);
        let mut dest = DLevel::default();
        self.find_hell(&mut dest);
        for mtmp in self.fmon() {
            if !self.arena.actors.contains_key(mtmp) || !self.may_be_banished(mtmp) {
                continue;
            }
            let mut chance = 1;
            if self.In_quest(self.u_uz()) && !self.killed_nemesis() {
                chance += 10;
            }
            let ptr = self.mdat(mtmp);
            if ptr.is_some_and(is_dprince) {
                chance += 2;
            }
            if ptr.is_some_and(is_dlord) {
                chance += 1;
            }
            self.set_mtame(mtmp, 0);
            let m = &mut self.arena.actors[mtmp];
            (m.mon.msleeping, m.is_peaceful) = (false, false);
            if chance > 1 && self.rn2(chance) != 0 {
                nstayed += 1;
            } else if self.inhell() {
                self.u_teleport_mon(mtmp, false, events);
            } else {
                nvanished += 1;
                // banish to a random level in Gehennom
                let levels = self.dungeon.dunlevs_in_dungeon(dest);
                dest.dlevel = self.rn2(levels as u32) as i16;
                // level 0 has the number of the last level of the dungeon before
                let ledger = self.dungeon.ledger_no(dest) as i16;
                let to = DLevel {
                    dnum: self.ledger_to_dnum(ledger),
                    dlevel: self.ledger_to_dlev(ledger),
                };
                self.migrate_mon(mtmp, branch_level(to), MIGR_RANDOM, events);
            }
        }
        if nvanished > 0 {
            let line = Messages::demons_disappear(nvanished, nstayed, self.locale);
            say(events, &line);
        }
    }

    /// The storm of a master of the spell `storm`.
    // C: artifact.c invoke_storm_spell
    pub(super) fn invoke_storm_spell(&mut self, storm: K, events: &mut Vec<GameEvent>) {
        let Some(skill) = self.spell_skilltype(storm) else {
            return;
        };
        let expertise = self.hero.skills.skills.insert(skill, SkillLevel::Expert);
        self.spelleffects(storm, false, true, events);
        match expertise {
            Some(level) => self.hero.skills.skills.insert(skill, level),
            None => self.hero.skills.skills.remove(&skill),
        };
    }

    /// `invoke_fling_poison` and `invoke_blinding_ray` with the direction
    /// given.
    // C: part of artifact.c arti_invoke
    pub(crate) fn invoke_toward(
        &mut self,
        obj: ItemId,
        dir: (i32, i32, i32),
        events: &mut Vec<GameEvent>,
    ) {
        let m = self.arti(obj).map(|a| a.m);
        let power = m.and_then(|m| self.ruleset.artifacts[m].powers.invoke.as_deref());
        match power {
            Some("fling_poison") => self.fling_poison(dir, events),
            _ => self.blinding_ray(obj, dir, events),
        }
        self.command_time(true);
    }

    // C: artifact.c invoke_fling_poison
    fn fling_poison(&mut self, (dx, dy, dz): (i32, i32, i32), events: &mut Vec<GameEvent>) {
        let venom = match self.rn2(2) {
            0 => K::ACID_VENOM,
            _ => K::BLINDING_VENOM,
        };
        let otmp = self.mksobj(venom, true, false);
        self.arena.items[otmp].enchantment = 1; // the poison is yours
        let mut shot = Shot::new(Direction::None, self.hero_coord());
        (shot.dx, shot.dy, shot.dz) = (dx as isize, dy as isize, dz);
        let worn = self.owornmask(otmp);
        self.throwit(otmp, worn, false, &mut shot, events);
    }

    // C: artifact.c invoke_blinding_ray
    fn blinding_ray(
        &mut self,
        obj: ItemId,
        (dx, dy, dz): (i32, i32, i32),
        events: &mut Vec<GameEvent>,
    ) {
        if dx != 0 || dy != 0 {
            self.do_blinding_ray(obj, events);
        } else if dz != 0 {
            // up or down => light this map spot
            let here = self.hero_coord();
            let was_lit = self.level.lit_at(here);
            self.litroom(true, Some(obj), events);
            let now = !self.blind() && self.level.lit_at(here) && !was_lit;
            let line = match now {
                true => Messages::it_is_lit_here_now(self.locale),
                false => Messages::nothing_seems_to_happen(self.locale),
            };
            say(events, line);
        } else {
            self.blinding_ray_at_herself(obj, events);
        }
    }

    // C: part of artifact.c invoke_blinding_ray
    fn blinding_ray_at_herself(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let vulnerable = (self.youmonst_data()).is_some_and(|d| d.id == Some(M::GREMLIN));
        let damg = match self.arena.items[obj].buc {
            Buc::Blessed => 15,
            Buc::Uncursed => 10,
            Buc::Cursed => 5,
        };
        if vulnerable {
            // could be fatal if Unchanging
            self.lightdamage(obj, true, 2 * damg, events);
        }
        let turns = damg + self.rnd(damg as u32) as i32;
        if !self.flashburn(i64::from(turns), false, events) && !vulnerable {
            say(events, Messages::nothing_seems_to_happen(self.locale));
        }
    }
}
