//! The hero casts a grappling hook (C apply.c `use_grapple`).

use nethacked_arena::ItemId;
use nethacked_data::mondata::{bigmonst, strongmonst, verysmall};
use nethacked_i18n::{HookEnd, Messages, ReachLine};
use nethacked_types::{Coord, SkillLevel};

use crate::end::Killer;
use crate::events::GameEvent;
use crate::props::effects::dist2;
use crate::question::{ItemsAsk, PendingQuestion};
use crate::world::{maybe_half_phys, say, SimulationWorld};

/// What the hook finds (C's `tohit`); 0 and 4 with some skill are nothing.
mod aim {
    pub const OBJECT: u8 = 1;
    pub const MONSTER: u8 = 2;
    pub const SURFACE: u8 = 3;
    pub const YOURSELF: u8 = 4;
}

impl SimulationWorld {
    /// C `use_grapple(obj)`: she wields it first, then is asked where to hit.
    // not modelled: display_grapple_positions, the squares she may hit,
    // shown as she looks (M8)
    // C: apply.c use_grapple
    pub(crate) fn use_grapple(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) -> bool {
        if self.plight.uswallow {
            self.reach_says(ReachLine::NoRoom, events);
            return false;
        }
        if self.uwep() != Some(obj) {
            // "cast": grappling hook evolved from slash'em's fishing pole
            if !self.wield_tool(obj, Some("cast"), events) {
                return false;
            }
            self.moveloop.canned_rub = Some(obj); // C cmdq: apply it again
            return true;
        }
        let prompt = Messages::where_to_hit(self.locale);
        say(events, prompt);
        let from = self.hero_coord();
        self.ask_items(
            ItemsAsk::GrappleWhere { hook: obj, from },
            prompt.into(),
            Vec::new(),
        );
        false
    }

    /// C `use_grapple` once she has said where to hit; a skilled hand is
    /// asked what to aim at.
    // C: apply.c use_grapple
    pub(crate) fn grapple_aimed(
        &mut self,
        obj: ItemId,
        at: Option<Coord>,
        events: &mut Vec<GameEvent>,
    ) {
        let Some(at) = at else {
            return self.applied(obj, false, events);
        };
        // unlike use_pole(), there's no minimum for range
        let why = if dist2(self.hero_coord(), at) > self.reach_max() {
            Some(ReachLine::TooFar)
        } else if !self.cansee(at) {
            Some(ReachLine::CantSeeSpot)
        } else if !self.couldsee(at) {
            Some(ReachLine::CantReach) // Eyes of the Overworld
        } else {
            None
        };
        if let Some(why) = why {
            self.reach_says(why, events);
            return self.applied(obj, false, events);
        }
        let tohit = self.rn2(5) as u8;
        if self.wielded_skill() < SkillLevel::Skilled {
            return self.grapple_hits(obj, at, tohit, events);
        }
        let tohit = self.rn2(4) as u8;
        let (surface, locale) = (self.surface(at), self.locale);
        let rows = Self::text_rows([
            Messages::aim_row(true, surface, locale),
            Messages::reach_line(ReachLine::AimMonster, locale).into(),
            Messages::aim_row(false, surface, locale),
        ]);
        let title = Messages::reach_line(ReachLine::AimForWhat, locale);
        let hook = obj;
        self.ask_items(
            ItemsAsk::GrappleMenu { hook, at, tohit },
            title.into(),
            rows,
        );
    }

    /// C `use_grapple` once she has chosen what to aim at, which she does not
    /// always hit; `tohit` is what chance gave.
    // C: apply.c use_grapple
    pub(crate) fn grapple_chosen(
        &mut self,
        obj: ItemId,
        at: Coord,
        tohit: u8,
        choice: Option<usize>,
        events: &mut Vec<GameEvent>,
    ) {
        let sides = match self.wielded_skill() > SkillLevel::Skilled {
            true => 20,
            false => 2,
        };
        let tohit = match choice {
            Some(row) if self.rn2(sides) != 0 => row as u8 + 1,
            _ => tohit,
        };
        self.grapple_hits(obj, at, tohit, events);
    }

    /// What the hook hits at `at`. It takes the move, whatever it is.
    // C: part of apply.c use_grapple
    fn grapple_hits(&mut self, obj: ItemId, at: Coord, tohit: u8, events: &mut Vec<GameEvent>) {
        // possibly scuff engraving at your feet;
        // any engraving at the target location is unaffected
        if tohit == aim::MONSTER || self.rn2(2) == 0 {
            let cnt = self.rnd(2);
            events.extend(self.u_wipe_engr(cnt));
        }
        let done = match tohit {
            aim::OBJECT => self.grapple_snags(obj, at, events),
            aim::MONSTER if self.m_at(at).is_none() => false,
            aim::MONSTER => {
                if !self.grapple_monster(obj, at, events) {
                    self.grapple_surface(at, events);
                }
                true
            }
            aim::SURFACE => {
                self.grapple_surface(at, events);
                true
            }
            aim::YOURSELF if self.wielded_skill() <= SkillLevel::Basic => {
                self.reach_says(ReachLine::HookYourself, events);
                let dam = self.rn1(10, 10);
                let dam = maybe_half_phys(dam, self.half_physical_damage());
                self.losehp(dam, Killer::by("a grappling hook"), events);
                true
            }
            _ => false, // a trap: untrap needs to deal with non-adjacent traps
        };
        if !done {
            say(events, Messages::nothing_happens(self.locale));
        }
        self.applied(obj, true, events);
    }

    /// The hook and the topmost object at `at`; if pickup fails, it stays.
    // C: part of apply.c use_grapple
    fn grapple_snags(&mut self, hook: ItemId, at: Coord, events: &mut Vec<GameEvent>) -> bool {
        let Some(&otmp) = self.arena.items_at_floor(at).first() else {
            return false;
        };
        let line = Messages::hook_end(HookEnd::Snag, self.surface(at), self.locale);
        say(events, &line);
        self.pickup_object(otmp, 1, false, events);
        if let Some(PendingQuestion::Lift(q)) = &mut self.pending {
            q.grapple = Some(hook); // the answer ends the command
        }
        true
    }

    /// The hook and the monster at `at`: one very small may be pulled in, one
    /// that is neither big nor strong is hit; `false`: it holds, and she is
    /// the one who moves.
    // C: part of apply.c use_grapple
    fn grapple_monster(&mut self, hook: ItemId, at: Coord, events: &mut Vec<GameEvent>) -> bool {
        let Some(mtmp) = self.m_at(at) else {
            return false;
        };
        self.attack.bhitpos = Some(at);
        self.attack.notonhead = self.arena.actors[mtmp].coord != at;
        let small = self.mdat(mtmp).is_some_and(verysmall);
        if small && self.rn2(4) == 0 {
            if let Some(cc) = self.enexto_maybe(self.hero_coord(), None) {
                self.hook_finds(mtmp, hook, events);
                // despite fact there's no damage
                self.check_caitiff(mtmp, events);
                let line = Messages::you_pull_in(&self.monster_view(mtmp), self.locale);
                say(events, &line);
                self.arena.actors[mtmp].mon.mundetected = false;
                self.rloc_to(mtmp, cc, events);
                return true;
            }
        }
        let heavy = |d| bigmonst(d) || strongmonst(d);
        if self.mdat(mtmp).is_some_and(heavy) && self.rn2(4) == 0 {
            return false;
        }
        self.hook_finds(mtmp, hook, events);
        self.check_caitiff(mtmp, events);
        self.applied_hits(mtmp, hook, events);
        true
    }

    /// C `attack_checks` with `flags.confirm` off, its result unused: what
    /// she did not know was there is found, and nothing is asked.
    // C: part of apply.c use_grapple
    fn hook_finds(
        &mut self,
        mtmp: nethacked_arena::ActorId,
        hook: ItemId,
        events: &mut Vec<GameEvent>,
    ) {
        self.attack_checks(mtmp, Some(hook), false, events);
        if matches!(self.pending, Some(PendingQuestion::Attack(_))) {
            self.pending = None;
        }
    }

    /// The hook and the ground, which pulls her towards it.
    // C: part of apply.c use_grapple
    fn grapple_surface(&mut self, at: Coord, events: &mut Vec<GameEvent>) {
        let tile = self.level.get_tile(at);
        let slices = tile.is_air() || tile.is_pool();
        let end = match slices {
            true => HookEnd::Slices,
            false => HookEnd::Yanked,
        };
        say(
            events,
            &Messages::hook_end(end, self.surface(at), self.locale),
        );
        if !slices {
            let u = self.hero_coord();
            let dx = (at.x as i32 - u.x as i32).signum();
            let dy = (at.y as i32 - u.y as i32).signum();
            self.hurtle(dx, dy, 1, false, events);
            self.spoteffects_here(true, events);
        }
    }
}
