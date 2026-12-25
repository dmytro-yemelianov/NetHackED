//! Experience levels, ported from C `exper.c` (`newpw`, `newexplevel`,
//! `pluslvl`, `losexp`, `rndexp`), `attrib.c` (`newhp`, `adjabil`), the HP
//! and Pw part of `u_init.c`, `wizcmds.c wiz_level_change`, and the gain-level
//! effects of a potion (`potion.c`); the wraith corpse's is in `eat.rs`.

use nethacked_data::props::intrinsic::{FROMEXPER, FROMOUTSIDE, FROMRACE, INTRINSIC};
use nethacked_data::roles::{rank_of, role_stats, Advance, LevelAbility};
use nethacked_data::Prop;
use nethacked_data::{RaceId, RoleId};
use nethacked_i18n::Messages;
use nethacked_types::{Buc, Handedness, LARGEST_INT, MAXULEV};

use crate::actions::stairs::goto::Arrival;
use crate::attributes::Attr;
use crate::dungeon::branch_level;
use crate::events::GameEvent;
use crate::progress::newuexp;
use crate::props::prop_named;
use crate::world::{say, SimulationWorld};

/// C `SPELL_LEV_PW(1)` (spell.h).
const SPELL_LEV_PW_1: u32 = 5;

impl SimulationWorld {
    /// The hero's title at her experience level (C `rank_of(u.ulevel,
    /// Role_switch, flags.female)`).
    pub fn rank(&self) -> &'static str {
        let female = self.hero_female();
        role_stats(&self.role_name).map_or("Player", |r| rank_of(r, self.hero_level(), female))
    }

    /// C `flags.female`: a Valkyrie always, otherwise the hero's recorded sex.
    pub fn hero_female(&self) -> bool {
        let female = self.arena.actors.get(self.player_id).and_then(|p| p.sex)
            == Some(nethacked_arena::ActorSex::Female);
        female || self.role_is(RoleId::Valkyrie)
    }

    /// C `u_init_misc`, before the first level is made: `newhp()` and
    /// `newpw()` at level 0, the level-1 abilities (`adjabil(0, 1)`) and the hand she uses.
    // C: u_init.c u_init_misc
    pub fn u_init_misc(&mut self) {
        self.set_uasmon(&mut Vec::new());
        let hp = self.newhp_at(0);
        let pw = self.newpw_at(0) as u32;
        self.set_uhp(hp, hp);
        (self.player_pw, self.player_max_pw) = (pw, pw);
        self.plight.uenpeak = pw as i32;
        // C u_init.c:999; at level 1 it says nothing (FROMOUTSIDE is set).
        self.adjabil_into(0, 1, &mut Vec::new());
        // roughly based on distribution in human population
        self.hero.uhandedness = match self.rn2(10) {
            0 => Handedness::Left,
            _ => Handedness::Right,
        };
    }

    /// The spell floor of `u_init_skills_discoveries`, then `init_attr`; then
    /// C's `moveloop_preamble` for a new game.
    // C: u_init.c u_init_skills_discoveries
    pub(crate) fn u_init(&mut self) {
        if self.num_spells() != 0 {
            let pw = self.player_max_pw.max(SPELL_LEV_PW_1);
            (self.player_pw, self.player_max_pw) = (pw, pw);
            self.plight.uenpeak = pw as i32;
        }
        self.init_hero_attributes();
        self.moveloop_preamble();
    }

    fn roll_advance(&mut self, role: &Advance, race: &Advance, level: u32, xlev: u32) -> i32 {
        let (fix, rnd) = if level == 0 {
            (role.infix + race.infix, [role.inrnd, race.inrnd])
        } else if level < xlev {
            (role.lofix + race.lofix, [role.lornd, race.lornd])
        } else {
            (role.hifix + race.hifix, [role.hirnd, race.hirnd])
        };
        let mut v = fix;
        for r in rnd.into_iter().filter(|&r| r > 0) {
            v += self.rnd(r as u32) as i32;
        }
        v
    }

    /// C `newhp()` for a hero at experience level `level` (0: creation, no
    /// Con bonus); records `u.uhpinc[level]`.
    // C: attrib.c newhp
    pub(crate) fn newhp_at(&mut self, level: u32) -> i32 {
        let (role, race) = self.stats();
        let mut hp = self.roll_advance(&role.hp, &race.hp, level, role.xlev);
        if level > 0 {
            hp += match self.acurr(Attr::Con) {
                ..=3 => -2,
                4..=6 => -1,
                7..=14 => 0,
                15..=16 => 1,
                17 => 2,
                18 => 3,
                _ => 4,
            };
        }
        let hp = hp.max(1);
        if level >= MAXULEV {
            return hp.min((5 - self.uhp().1 / 300).max(1));
        }
        record(&mut self.progress.hp_increments, level, hp);
        hp
    }

    /// C `newpw()` for a hero at experience level `level`: at creation the
    /// role and race `in*` terms, later `enermod(rn1(Wis / 2 + rnd, fix))`;
    /// records `u.ueninc[level]`.
    // C: exper.c newpw, enermod
    pub(crate) fn newpw_at(&mut self, level: u32) -> i32 {
        let (role, race) = self.stats();
        let (r, c) = (&role.energy, &race.energy);
        let en = if level == 0 {
            self.roll_advance(r, c, 0, role.xlev)
        } else {
            let (rnd, fix) = if level < role.xlev {
                (r.lornd + c.lornd, r.lofix + c.lofix)
            } else {
                (r.hirnd + c.hirnd, r.hifix + c.hifix)
            };
            let en = self.rn1((self.acurr(Attr::Wis) / 2 + rnd) as u32, fix);
            // C exper.c enermod; Priest is not an engine role (`RoleId`) yet
            match self.role_id {
                _ if self.role_is(nethacked_data::RoleId::Priest) => 2 * en,
                Some(RoleId::Wizard) => 2 * en,
                Some(RoleId::Healer | RoleId::Knight) => (3 * en) / 2,
                Some(RoleId::Barbarian | RoleId::Valkyrie) => (3 * en) / 4,
                _ => en,
            }
        };
        let en = en.max(1);
        if level >= MAXULEV {
            return en.min((4 - self.player_max_pw as i32 / 200).max(1));
        }
        record(&mut self.progress.en_increments, level, en);
        en
    }

    /// C `u.uhp`, `u.uhpmax`: the hero's own form (the player actor's HP
    /// unless polymorphed).
    pub(crate) fn uhp(&self) -> (i32, i32) {
        if self.hero.upolyd() {
            return (self.hero.base_hp, self.hero.base_max_hp);
        }
        let p = self.arena.actors.get(self.player_id);
        p.map_or((0, 0), |p| (p.hp as i32, p.max_hp as i32))
    }

    /// Sets `u.uhp` and `u.uhpmax` (C `setuhpmax` keeps HP within the maximum).
    pub(crate) fn set_uhp(&mut self, hp: i32, max: i32) {
        let hp = hp.min(max);
        (self.hero.base_hp, self.hero.base_max_hp) = (hp, max);
        if !self.hero.upolyd() {
            if let Some(p) = self.arena.actors.get_mut(self.player_id) {
                (p.hp, p.max_hp) = (hp.max(0) as u32, max.max(0) as u32);
            }
        }
    }

    /// C `u.mh`, `u.mhmax` of a polymorphed hero: the player actor's hit
    /// points, which `hero.mh` and `hero.mhmax` only copy.
    pub(crate) fn form_hp(&self) -> (i32, i32) {
        let p = self.arena.actors.get(self.player_id);
        p.map_or((0, 0), |p| (p.hp as i32, p.max_hp as i32))
    }

    /// Sets `u.mh` and `u.mhmax` of a polymorphed hero.
    pub(crate) fn set_form_hp(&mut self, mh: i32, mhmax: i32) {
        (self.hero.mh, self.hero.mhmax) = (mh, mhmax);
        if let Some(p) = self.arena.actors.get_mut(self.player_id) {
            (p.hp, p.max_hp) = (mh.max(0) as u32, mhmax.max(0) as u32);
        }
    }

    pub(crate) fn set_hero_level(&mut self, level: u32) {
        if let Some(p) = self.arena.actors.get_mut(self.player_id) {
            p.level = level;
        }
    }

    /// C `u.uenpeak`: the highest `u.uenmax` so far.
    // C: part of exper.c pluslvl
    pub(crate) fn raise_uenpeak(&mut self) {
        let max = self.player_max_pw as i32;
        self.plight.uenpeak = self.plight.uenpeak.max(max);
    }

    /// C `newexplevel()`: one level once the points reach the next one.
    // C: exper.c newexplevel
    pub(crate) fn newexplevel(&mut self, events: &mut Vec<GameEvent>) {
        let level = self.hero_level();
        if level < MAXULEV && self.progress.exp >= newuexp(level) {
            self.pluslvl(true, events);
        }
    }

    /// C `pluslvl(incr)`: `incr` for experience points; `false` for a potion
    /// of gain level, a wraith corpse or `#levelchange`.
    // C: exper.c pluslvl
    pub(crate) fn pluslvl(&mut self, incr: bool, events: &mut Vec<GameEvent>) {
        if !incr {
            say(events, Messages::more_experienced(self.locale));
        }
        // when polymorphed, do monster form first in order to retain normal
        // human/whatever increase for later
        if self.hero.upolyd() {
            let gain = self.monhp_per_lvl(self.player_id) as i32;
            let (mh, mhmax) = self.form_hp();
            self.set_form_hp((mh + gain).min(mhmax), mhmax);
        }
        let level = self.hero_level();
        let hpinc = self.newhp_at(level);
        let (hp, max) = self.uhp();
        self.set_uhp(hp + hpinc, max + hpinc);
        self.plight.uhppeak = self.plight.uhppeak.max(max + hpinc); // setuhpmax
        let eninc = self.newpw_at(level) as u32;
        self.player_max_pw += eninc;
        self.raise_uenpeak();
        self.player_pw += eninc;
        if level >= MAXULEV {
            return;
        }
        let p = &mut self.progress;
        p.exp = if incr {
            p.exp.min(newuexp(level + 1) - 1)
        } else {
            newuexp(level)
        };
        let back = p.level_max > level;
        p.level_max = p.level_max.max(level + 1);
        self.set_hero_level(level + 1);
        say(
            events,
            &Messages::welcome_level(back, level + 1, self.locale),
        );
        self.adjabil_into(level, level + 1, events);
    }

    /// C `losexp(drainer)`; `None` is C's null drainer (divine anger),
    /// never fatal. Nothing drains a hero who resists it. Returns `true`
    /// when the drain killed a level-1 hero.
    // C: exper.c losexp
    pub(crate) fn losexp(&mut self, drainer: Option<&str>, events: &mut Vec<GameEvent>) -> bool {
        !self.resists_drli(self.player_id) && self.lose_level(drainer, events)
    }

    /// The rest of `losexp`, which `#levelchange` reaches whatever she
    /// resists.
    // C: exper.c losexp
    fn lose_level(&mut self, drainer: Option<&str>, events: &mut Vec<GameEvent>) -> bool {
        let level = self.hero_level();
        if level > 1 || drainer.is_some() {
            let text = Messages::goodbye_level(&self.role_name, level, self.locale);
            say(events, &text);
        }
        if level > 1 {
            self.set_hero_level(level - 1);
            self.adjabil_into(level, level - 1, events);
        } else {
            if drainer.is_some_and(|d| self.drained_to_death(d, events)) {
                return true;
            }
            self.progress.exp = 0;
        }
        let level = self.hero_level();
        let num = increment(&self.progress.hp_increments, level);
        let (mut hp, old_max) = self.uhp();
        let mut max = old_max - num;
        let uhpmin = (level as i32).max(10); // C minuhpmax(10)
        if max < uhpmin {
            (max, hp) = (uhpmin, hp.min(uhpmin)); // C setuhpmax(uhpmin, TRUE)
        }
        if max > old_max {
            (max, hp) = (old_max, hp.min(old_max)); // C setuhpmax(olduhpmax, TRUE)
        }
        hp = (hp - num).max(1);
        self.set_uhp(hp, max);
        let en = increment(&self.progress.en_increments, level);
        self.player_max_pw = (self.player_max_pw as i32 - en).max(0) as u32;
        self.player_pw = ((self.player_pw as i32 - en).max(0) as u32).min(self.player_max_pw);
        if self.progress.exp > 0 {
            self.progress.exp = newuexp(level) - 1;
        }
        if self.hero.upolyd() {
            self.form_loses_a_level(events);
        }
        self.ending.game.is_some()
    }

    /// `losexp` of a polymorphed hero: the form loses a level's hit points.
    // C: part of exper.c losexp
    fn form_loses_a_level(&mut self, events: &mut Vec<GameEvent>) {
        let num = self.monhp_per_lvl(self.player_id);
        let p = &mut self.arena.actors[self.player_id];
        p.max_hp = p.max_hp.saturating_sub(num);
        p.hp = p.hp.saturating_sub(num);
        Self::sync_hero_form_from_actor(&mut self.hero, p);
        if self.hero.mh <= 0 {
            self.rehumanize(events);
        }
    }

    /// C `adjabil(oldlevel, newlevel)`: the role's (and an elf's or orc's)
    /// level intrinsics gained or lost between the two levels, with C's
    /// messages, and the weapon skill slots.
    pub fn adjabil(&mut self, oldlevel: u32, newlevel: u32) -> Vec<GameEvent> {
        let mut events = Vec::new();
        self.adjabil_into(oldlevel, newlevel, &mut events);
        events
    }

    // C: attrib.c adjabil
    pub(crate) fn adjabil_into(&mut self, old: u32, new: u32, events: &mut Vec<GameEvent>) {
        let (role, race) = self.stats();
        let race = match self.hero_race {
            RaceId::Elf | RaceId::Orc => race.abilities,
            _ => &[],
        };
        let role_abil = role.abilities.iter().map(|a| (a, FROMEXPER));
        for (a, mask) in role_abil.chain(race.iter().map(|a| (a, FROMRACE))) {
            let Some(prop) = prop_named(a.property) else {
                continue;
            };
            if old < a.level && new >= a.level {
                self.gain_level_ability(a, prop, mask, events);
            } else if old >= a.level && new < a.level {
                self.lose_level_ability(a, prop, mask, events);
            }
            // not modelled: postadjabil's see_monsters for HWarning and
            // HSee_invisible (the frontends draw from the predicates).
        }
        events.extend(self.adjust_weapon_slots(old, new));
    }

    /// C `adjabil` gain: the `mask` bit (with `FROMOUTSIDE` at level 1, so
    /// it is never lost to level loss), and the line unless another
    /// intrinsic source already gave it.
    fn gain_level_ability(
        &mut self,
        a: &LevelAbility,
        prop: Prop,
        mask: u32,
        events: &mut Vec<GameEvent>,
    ) {
        let bits = if a.level == 1 {
            mask | FROMOUTSIDE
        } else {
            mask
        };
        self.set_intrinsic(prop, bits);
        let others = self.uprop(prop).intrinsic & INTRINSIC & !mask;
        if others == 0 && !a.gain.is_empty() {
            say(events, &Messages::ability_feel(a.gain, false, self.locale));
        }
    }

    /// C `adjabil` loss: the `mask` bit goes; with no intrinsic source left,
    /// the loss line (or "less <gain>").
    fn lose_level_ability(
        &mut self,
        a: &LevelAbility,
        prop: Prop,
        mask: u32,
        events: &mut Vec<GameEvent>,
    ) {
        self.clear_intrinsic(prop, mask);
        if self.uprop(prop).intrinsic & INTRINSIC != 0 {
            return;
        }
        let text = match (a.lose.is_empty(), a.gain.is_empty()) {
            (false, _) => Messages::ability_feel(a.lose, false, self.locale),
            (true, false) => Messages::ability_feel(a.gain, true, self.locale),
            (true, true) => return,
        };
        say(events, &text);
    }

    /// The level loop of C `wiz_level_change` (`#levelchange`): `losexp` down
    /// to `newlevel` (at least 1) or `pluslvl(FALSE)` up to it (at most 30);
    /// the lost levels cannot be restored afterwards.
    // C: wizcmds.c wiz_level_change
    pub fn wiz_level_change(&mut self, newlevel: u32) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let target = newlevel.clamp(1, MAXULEV);
        while self.hero_level() > target {
            self.lose_level(None, &mut events); // C "#levelchange"
        }
        while self.hero_level() < target {
            self.pluslvl(false, &mut events);
        }
        self.progress.level_max = self.hero_level();
        events
    }

    /// C `rndexp(gaining)`: points at a random place within the current level.
    // C: exper.c rndexp
    pub(crate) fn rndexp(&mut self, gaining: bool) -> u64 {
        let level = self.hero_level();
        let minexp = if level == 1 { 0 } else { newuexp(level - 1) };
        let (mut diff, mut factor) = (newuexp(level) - minexp, 1);
        while diff >= u64::from(LARGEST_INT) {
            (diff, factor) = (diff / 2, factor * 2);
        }
        let result = minexp + factor * u64::from(self.rn2(diff as u32));
        let exp = self.progress.exp;
        if level == MAXULEV && gaining {
            (result + exp.saturating_sub(minexp)).max(exp)
        } else {
            result
        }
    }

    /// C `peffect_gain_level`: a level (blessed: at a random point of it);
    /// cursed, up through the ceiling to the level above.
    // C: potion.c peffect_gain_level
    pub(crate) fn peffect_gain_level(&mut self, buc: Buc, events: &mut Vec<GameEvent>) {
        if buc == Buc::Cursed {
            return self.rise_through_ceiling(events);
        }
        self.pluslvl(false, events);
        if buc == Buc::Blessed {
            self.progress.exp = self.rndexp(true);
        }
    }

    /// The cursed potion of gain level: through C's `ceiling()` to the level above, where one can
    /// rise; from the first level, with the Amulet alone, to the Plane of Earth.
    // C: potion.c peffect_gain_level
    fn rise_through_ceiling(&mut self, events: &mut Vec<GameEvent>) {
        let on_lvl_1 = self.on_first_level();
        let here = self.hero_coord();
        let rises = match on_lvl_1 {
            true => self.hero_has_amulet(),
            false => self.can_rise_up(here),
        };
        if !rises {
            return say(events, Messages::uneasy_feeling(self.locale));
        }
        let uz = self.u_uz();
        let newlevel = match on_lvl_1 {
            true => self.dungeon.topology.earth_level,
            false => self.dungeon.get_level(uz, self.cur_depth() - 1),
        };
        if !on_lvl_1 && newlevel == uz {
            return say(events, Messages::it_tasted_bad(self.locale));
        }
        let what = self.ceiling(here);
        say(events, &Messages::rise_through_ceiling(what, self.locale));
        let (branch, depth) = branch_level(newlevel);
        self.goto_level_by(branch, depth, Arrival::default(), events);
    }
}

/// `u.uhpinc[level] = v` (or `u.ueninc`).
fn record(increments: &mut Vec<i32>, level: u32, v: i32) {
    let i = level as usize;
    if increments.len() <= i {
        increments.resize(i + 1, 0);
    }
    increments[i] = v;
}

/// `u.uhpinc[level]` (or `u.ueninc`), 0 when never recorded.
fn increment(increments: &[i32], level: u32) -> i32 {
    increments.get(level as usize).copied().unwrap_or(0)
}
