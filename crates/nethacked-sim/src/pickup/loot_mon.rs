//! `#loot` of what stands beside the hero (C pickup.c `doloot_core` from its
//! `lootmon`, `loot_mon`): the saddle of an animal.

use nethacked_arena::{ActorId, ItemId};
use nethacked_core::Reply;
use nethacked_data::mondata::nolimbs;
use nethacked_data::WornMask;
use nethacked_i18n::monnam::{x_monnam, Article, SUPPRESS_SADDLE};
use nethacked_i18n::{CannotLoot, Messages};

use crate::events::GameEvent;
use crate::monmove::isok;
use crate::question::{Aim, LootQuestion, LootStage, PendingQuestion};
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// `doloot_core` with no container looted: which way, if a monster is
    /// near.
    // not modelled: the direction out of an engulfer, whose things `,` takes
    // (M7); iflags.menu_requested, the `m` before the command (M8)
    // C: pickup.c doloot_core, mon_beside
    pub(super) fn loot_beside(&mut self, events: &mut Vec<GameEvent>) {
        let u = self.hero_coord();
        let near = (-1..=1).any(|i| {
            (-1..=1).any(|j| {
                isok(u.x as i32 + i, u.y as i32 + j).is_some_and(|c| self.m_at(c).is_some())
            })
        });
        if !near || self.plight.uswallow {
            return self.cannot_loot(CannotLoot::NothingHere, events);
        }
        let (prompt, _) = Messages::loot_direction(self.locale);
        self.ask_direction(prompt.into(), ItemId::default(), Aim::Loot);
    }

    /// `doloot_core` once `getdir` has `dir`.
    // C: pickup.c doloot_core
    pub(crate) fn loot_toward(
        &mut self,
        dir: Option<(i32, i32, i32)>,
        events: &mut Vec<GameEvent>,
    ) {
        let (_, emsg) = Messages::loot_direction(self.locale);
        let (u, to) = (self.hero_coord(), dir.map(|d| (d.0, d.1)));
        let Some(at) = self.get_adjacent_loc(to, Some(emsg), u, events) else {
            return;
        };
        if at == u {
            let conts = self.containers_at(at);
            if !conts.is_empty() {
                return self.loot_containers(at, conts, events);
            }
        }
        if dir.is_some_and(|d| d.2 < 0) {
            let line = Messages::no_loot_above(self.ceiling(at), self.locale);
            say(events, &line);
            return self.loot_done(true, events);
        }
        let mon = self.m_at(at);
        let steed = self.hero.mount.as_ref().map(|m| m.steed_id);
        let saddled = mon.filter(|&m| steed != Some(m) && self.saddle_of(m).is_some());
        let Some(mon) = saddled else {
            return self.loot_nothing(mon, at, false, events);
        };
        self.pending = Some(PendingQuestion::Loot(LootQuestion {
            prompt: Messages::remove_saddle(&self.unsaddled_name(mon), self.locale),
            stage: LootStage::Saddle(mon),
            rows: Vec::new(),
        }));
    }

    fn saddle_of(&self, mon: ActorId) -> Option<ItemId> {
        self.which_armor(mon, WornMask::W_SADDLE)
    }

    /// `x_monnam(mtmp, ARTICLE_THE, 0, SUPPRESS_SADDLE, FALSE)`.
    fn unsaddled_name(&self, mon: ActorId) -> String {
        let view = self.monster_view(mon);
        x_monnam(
            &view,
            Article::The,
            None,
            SUPPRESS_SADDLE,
            false,
            self.locale,
        )
    }

    /// `doloot_core` when nothing came off the monster `mon` at `at`, or
    /// nobody is there; `asked`: she was asked about a saddle.
    // C: pickup.c doloot_core
    fn loot_nothing(
        &mut self,
        mon: Option<ActorId>,
        at: nethacked_types::Coord,
        asked: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let here = at == self.hero_coord();
        if here || self.containers_at(at).is_empty() {
            say(events, Messages::no_loot_there(asked, here, self.locale));
        } else {
            let name = mon.map(|m| self.mon_nam(&self.arena.actors[m]));
            let line = Messages::loot_out_of_reach(name.as_deref(), asked, self.locale);
            say(events, &line);
        }
        // always use a turn when choosing a direction is impaired
        let dizzy = self.confusion() || self.stunned();
        self.loot_done(dizzy, events);
    }

    /// C `loot_mon(mtmp, passed_info, prev_loot)` with her answer about the
    /// saddle, and what `doloot_core` says after it.
    // C: pickup.c loot_mon
    pub(super) fn loot_mon(&mut self, mon: ActorId, reply: Reply, events: &mut Vec<GameEvent>) {
        let Some(at) = self.arena.actors.get(mon).map(|m| m.coord) else {
            return;
        };
        let Some(otmp) = self.saddle_of(mon).filter(|_| reply == Reply::Yes) else {
            return self.loot_nothing(Some(mon), at, true, events);
        };
        if self.youmonst_data().is_some_and(nolimbs) {
            say(events, Messages::no_limbs_for_saddle(self.locale));
            return self.loot_nothing(Some(mon), at, true, events);
        }
        if self.arena.items[otmp].buc.is_cursed() {
            let name = self.unsaddled_name(mon);
            say(events, &Messages::saddle_is_stuck(&name, self.locale));
            return self.loot_done(true, events); // the attempt costs time
        }
        self.extract_from_minvent(mon, otmp, true, false, events);
        let who = self.mon_nam(&self.arena.actors[mon]);
        let line = Messages::takes_saddle(&self.thesimpleoname(otmp), &who, self.locale);
        say(events, &line);
        let drop = Messages::you_drop_potion(&self.doname_observe(otmp), false, self.locale);
        self.hold_another_object(otmp, Some(drop), None, events);
        let _ = self.rnd(3); // it takes a turn, however many C counts
        self.loot_done(true, events);
    }
}
