//! The hero takes a monster's form (C polyself.c `polymon`).

use std::sync::Arc;

use nethacked_arena::MApType;
use nethacked_data::generation::is_home_elemental;
use nethacked_data::mondata::*;
use nethacked_data::monsters::{golem_hp, MonsterSize, MonsterSound};
use nethacked_data::roles::{race_stats, RaceId, RaceStats};
use nethacked_data::ruleset::MonsterDef;
use nethacked_data::{pmname, MonGender, MonsterSpeciesId as M, Prop};
use nethacked_i18n::monnam::{monnam_cap, some_monnam_cap};
use nethacked_i18n::{FormLine as Line, Messages, SelfTouch};
use nethacked_types::AttackType;

use super::armor::armor_to_dragon;
use crate::afflict::SICK_ALL;
use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::mdeath::sticks;
use crate::mgear::species::attacktype;
use crate::mkobj::species::Mndx;
use crate::sight::UTrapType;
use crate::world::{say, SimulationWorld};

/// What `polymon` remembers of the last form.
struct Before {
    sticking: bool,
    blind: bool,
    hiding_under: bool,
    /// C `ustuckNam`.
    holder: String,
}

/// C `character_race(pmindex)`: the player race that `id` is.
// C: role.c character_race
fn character_race(id: M) -> Option<&'static RaceStats> {
    let race = match id {
        M::HUMAN => RaceId::Human,
        M::ELF => RaceId::Elf,
        M::DWARF => RaceId::Dwarf,
        M::GNOME => RaceId::Gnome,
        M::ORC => RaceId::Orc,
        _ => return None,
    };
    Some(race_stats(race))
}

/// C `MZ_SMALL` and less, or a body that nothing holds.
fn shapeless(d: &MonsterDef) -> bool {
    amorphous(d) || is_whirly(d) || unsolid(d)
}

impl SimulationWorld {
    /// C `polymon(mntmp)`: the hero becomes the monster `mntmp`; 0 when the
    /// kind is genocided.
    // C: polyself.c polymon
    pub(crate) fn polymon(&mut self, mntmp: i32, events: &mut Vec<GameEvent>) -> i32 {
        self.polymon_sexed(mntmp, false, events)
    }

    /// `polymon` with C's `gs.sex_change_ok`, which only `polyself` sets.
    // not modelled: the livelog of the first form (M8)
    // not modelled: `instapetrify` by the touch of her steed (M7c)
    // C: polyself.c polymon
    pub(crate) fn polymon_sexed(
        &mut self,
        mntmp: i32,
        sex_change_ok: bool,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let rules = Arc::clone(&self.ruleset);
        let Some(mut mndx) = usize::try_from(mntmp)
            .ok()
            .filter(|&m| m < rules.monsters.len())
        else {
            return 0;
        };
        if self.is_genod(mndx) {
            // allow G_EXTINCT
            let kind = self.form_name(&rules.monsters[mndx]);
            self.form_line(Line::Ish(kind), events);
            self.exercise(Attr::Wis, true, events);
            return 0;
        }
        self.conducts.polyselfs += 1; // KMH, conduct
        self.exercise(Attr::Con, false, events);
        self.exercise(Attr::Wis, true, events);
        let before = self.leave_form(&rules.monsters[mndx], events);
        self.say_new_form(mndx, sex_change_ok, events);
        let turns_to_stone = self.poly_when_stoned_ptr(Some(&rules.monsters[mndx]));
        if self.stoned_left() != 0 && turns_to_stone {
            // poly_when_stoned already checked stone golem genocide
            mndx = usize::from(M::STONE_GOLEM.0);
            let line = Messages::form_line(Line::TurnToStone, self.locale);
            self.make_stoned(0, Some(&line), 0, None, events);
        }
        self.hero.mtimedone = self.rn1(500, 500);
        self.hero.umonnum = mndx;
        self.set_uasmon(events);
        let mdat = &rules.monsters[mndx];
        self.form_strength(mdat);
        self.form_cures(mdat, events);
        self.form_hit_points(mdat);
        if self.worn.uskin.is_some() && armor_to_dragon(self.otyp(self.worn.uskin)) != mdat.id {
            self.skinback(false, events);
        }
        self.break_armor(mdat, events);
        self.drop_weapon(true, events);
        self.find_ac(); // (repeated below)
        if self.ending.game.is_none() {
            self.settle_in_form(mdat, before, events);
        }
        1
    }

    /// C `pmname(ptr, flags.female ? FEMALE : MALE)`.
    pub(super) fn form_name(&self, ptr: &MonsterDef) -> &'static str {
        let sex = if self.flags_female() {
            MonGender::Female
        } else {
            MonGender::Male
        };
        ptr.id.map_or("", |id| pmname(id, sex))
    }

    /// `polymon`: keeps the hero's own attributes and hit points, or takes
    /// them back from under the last form, and stops her mimicking.
    // C: part of polyself.c polymon
    fn leave_form(&mut self, new: &MonsterDef, events: &mut Vec<GameEvent>) -> Before {
        let held = self.plight.ustuck.is_some() && !self.plight.uswallow;
        let old = self.youmonst_data();
        let old_mimic = old.is_some_and(|d| d.glyph == 'm'); // S_MIMIC
        let before = Before {
            sticking: held && old.is_some_and(sticks),
            blind: self.blind(),
            hiding_under: self.plight.uundetected && old.is_some_and(hides_under),
            holder: self.plight.ustuck.map_or_else(String::new, |m| {
                some_monnam_cap(&self.monster_view(m), self.locale)
            }),
        };
        if !self.hero.upolyd() {
            // Human to monster; save human stats
            (self.hero.base_hp, self.hero.base_max_hp) = self.uhp();
            self.hero.macurr = self.progress.attr_base;
            self.hero.mamax = self.progress.attr_max;
            self.hero.mfemale = self.flags_female();
        } else {
            // Monster to monster; restore human stats, to be immediately
            // changed to provide stats for the new monster
            self.progress.attr_base = self.hero.macurr;
            self.progress.attr_max = self.hero.mamax;
            self.set_flags_female(self.hero.mfemale);
        }
        // if stuck mimicking gold, stop immediately
        let mimicking = self.arena.actors[self.player_id].mon.m_ap_type;
        if self.hero_helpless() && mimicking == MApType::Object && !old_mimic {
            self.unmul("", events);
        }
        if new.glyph != 'm' {
            // as in polyman()
            let you = &mut self.arena.actors[self.player_id].mon;
            you.m_ap_type = MApType::Nothing;
            you.mappearance = 0;
        }
        before
    }

    /// `polymon`: the hero's sex in the new form, and the line that says what
    /// she is.
    // C: part of polyself.c polymon
    fn say_new_form(&mut self, mndx: Mndx, sex_change_ok: bool, events: &mut Vec<GameEvent>) {
        let rules = Arc::clone(&self.ruleset);
        let ptr = &rules.monsters[mndx];
        let female = self.flags_female();
        let one_sex = is_male(ptr) || is_female(ptr);
        let dochange = if is_male(ptr) {
            female
        } else if is_female(ptr) {
            !female
        } else {
            !is_neuter(ptr) && self.plight.ulycn != Some(mndx) && sex_change_ok && self.rn2(10) == 0
        };
        if dochange {
            self.set_flags_female(!female);
        }
        let sex = (dochange && !one_sex).then_some(!female);
        let new = self.hero.umonnum == mndx;
        let line = Messages::turn_into(self.form_name(ptr), sex, new, self.locale);
        say(events, &line);
    }

    /// `polymon`: new stats, to last only as long as polymorphed. Only
    /// strength gets changed.
    // C: part of polyself.c polymon
    fn form_strength(&mut self, mdat: &MonsterDef) {
        let new_max = self.uasmon_maxStr();
        let str_ = Attr::Str as usize;
        let p = &mut self.progress;
        p.attr_max[str_] = new_max;
        // current strength of a form that is not strong does not get set to
        // max, but exceptional strength is stripped
        if strongmonst(mdat) || p.attr_base[str_] > new_max {
            p.attr_base[str_] = new_max;
        }
    }

    /// `polymon`: what the new form's body shakes off.
    // C: part of polyself.c polymon
    fn form_cures(&mut self, mdat: &MonsterDef, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        if self.h_or_e(Prop::StoneRes) && self.stoned_left() != 0 {
            let line = Messages::form_line(Line::NoLongerPetrifying, loc);
            self.make_stoned(0, Some(&line), 0, None, events);
        }
        if self.sick_resistance() && self.sick_left() != 0 {
            self.make_sick(0, None, false, SICK_ALL, events);
            self.form_line(Line::NoLongerSick, events);
        }
        if self.slimed_left() != 0 {
            if flaming(mdat) {
                let line = Messages::form_line(Line::SlimeBurnsAway, loc);
                self.make_slimed(0, Some(&line), events);
            } else if mdat.id == Some(M::GREEN_SLIME) {
                self.make_slimed(0, None, events); // do it silently
            }
        }
        self.check_strangling(false, events); // maybe stop strangling
        if nohands(mdat) {
            self.make_glib(0, events);
        }
    }

    /// `polymon`: `u.mh` and `u.mhmax`, and the time the form lasts, which is
    /// short for a hero of a lower level than the monster.
    // C: part of polyself.c polymon
    fn form_hit_points(&mut self, mdat: &MonsterDef) {
        let mlvl = mdat.level;
        let dragon = mdat.glyph == 'D' && mdat.id >= Some(M::GRAY_DRAGON);
        let mut mhmax = if dragon {
            if self.in_endgame() {
                8 * mlvl
            } else {
                4 * mlvl + self.d(mlvl, 4)
            }
        } else if is_golem(mdat) {
            golem_hp(mdat.id).unwrap_or(0)
        } else if mlvl == 0 {
            self.rnd(4)
        } else {
            self.d(mlvl, 8)
        };
        let plane = self.monster_spawn_context().endgame_plane;
        if !dragon && !is_golem(mdat) && is_home_elemental(mdat, plane) {
            mhmax *= 3;
        }
        (self.hero.mh, self.hero.mhmax) = (mhmax as i32, mhmax as i32);
        let you = &mut self.arena.actors[self.player_id];
        (you.hp, you.max_hp) = (mhmax, mhmax);
        let ulevel = self.hero_level();
        if ulevel < mlvl {
            self.hero.mtimedone = self.hero.mtimedone * ulevel as i32 / mlvl as i32;
        }
    }

    /// The rest of `polymon`: the place, the holds and the traps of the hero
    /// in her new form.
    // C: part of polyself.c polymon
    fn settle_in_form(&mut self, mdat: &MonsterDef, was: Before, events: &mut Vec<GameEvent>) {
        // don't auto-hide when not already hiding-under
        if was.hiding_under {
            self.hideunder(self.player_id, events);
        }
        if self.plight.utrap > 0 && self.plight.utraptype == UTrapType::Pit {
            let tim = self.rn1(6, 2) as u32; // time to escape resets
            self.set_utrap(tim, UTrapType::Pit);
        }
        if was.blind && !self.blind() {
            // previous form was eyeless
            self.hero.afflictions.transient.blinded = 1;
            self.make_blinded(0, true, events); // remove blindness
        }
        if lays_eggs(mdat) {
            // you now know what an egg of your type looks like
            let mnum = self.hero.umonnum;
            self.learn_egg_type(mnum);
            // make queen bees recognize killer bee eggs
            let laid = self.egg_type_from_parent(mnum as i32, true);
            self.learn_egg_type(laid as usize);
        }
        let expelled = self.form_changes_hold(mdat, was, events);
        // not modelled: u.usteed, a steed whose touch petrifies and
        // `dismount_steed` (M7c)
        self.find_ac();
        let sinks = !self.levitation()
            && self.plight.ustuck.is_none()
            && !self.flying()
            && self.is_pool_or_lava(self.hero_coord());
        // if expelled, expels() already called spoteffects()
        if (sinks || (self.plight.uinwater && !self.swimming())) && !expelled {
            self.spoteffects_here(true, events);
        }
        if self.ending.game.is_some() {
            return;
        }
        self.form_leaves_trap(mdat, events);
        self.check_strangling(true, events); // maybe start strangling
        self.vision.full_recalc = true;
        self.see_monsters(events);
        self.encumber_msg(events);
        self.retouch_equipment(2, events);
        if self.worn.uarmg.is_none() {
            self.selftouch(SelfTouch::NoLongerResistant, events);
        }
        if self.ending.game.is_none() {
            self.say_form_commands(events);
        }
    }

    /// `polymon`: who holds the hero, or is held by her, may have to let go.
    /// Whether an engulfer expelled her.
    // C: part of polyself.c polymon
    fn form_changes_hold(
        &mut self,
        mdat: &MonsterDef,
        was: Before,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let Some(ustuck) = self.plight.ustuck else {
            return false;
        };
        // who holds her may be seen only now
        let holder = if self.canspotmon(&self.arena.actors[ustuck]) {
            monnam_cap(&self.monster_view(ustuck), self.locale)
        } else {
            was.holder
        };
        if self.plight.uswallow {
            let too_big = self.mdat(ustuck).is_some_and(|d| {
                // subset of engulf_target()
                mdat.size >= MonsterSize::Huge || (d.size < mdat.size && !is_whirly(d))
            });
            if !unsolid(mdat) && !too_big {
                return false;
            }
            if unsolid(mdat) {
                self.form_line(Line::CannotContain(&holder), events);
            }
            self.expels(ustuck, None, !unsolid(mdat), events);
            return true;
        }
        if !was.sticking && (sticks(mdat) || unsolid(mdat)) {
            self.set_ustuck(None);
            self.form_line(Line::LosesGrip(&holder), events);
        } else if was.sticking && !sticks(mdat) {
            self.uunstick(events);
        }
        false
    }

    /// `polymon`: the traps that cannot hold the new form.
    // C: part of polyself.c polymon
    fn form_leaves_trap(&mut self, mdat: &MonsterDef, events: &mut Vec<GameEvent>) {
        let trapped = |w: &Self, typ| w.plight.utrap > 0 && w.plight.utraptype == typ;
        let ball = trapped(self, UTrapType::BuriedBall);
        if self.h_or_e(Prop::PassesWalls) && (ball || trapped(self, UTrapType::InFloor)) {
            if ball {
                self.form_line(Line::BallNoLongerBound, events);
                self.buried_ball_to_freedom(events);
            } else {
                self.form_line(Line::RockNoLongerTraps, events);
            }
            self.reset_utrap(true, events);
        } else if likes_lava(mdat) && trapped(self, UTrapType::Lava) {
            // not modelled: hliquid("lava") of a hallucinating hero (M8)
            self.form_line(Line::LavaSoothes("lava"), events);
            self.reset_utrap(true, events);
        }
        if shapeless(mdat) {
            if self.punished() {
                self.form_line(Line::SlipOutOfChain, events);
                self.unpunish(events);
            } else if trapped(self, UTrapType::BuriedBall) {
                self.form_line(Line::SlipFreeOfBall, events);
                self.buried_ball_to_freedom(events);
            }
        }
        let web = trapped(self, UTrapType::Web);
        let bear = trapped(self, UTrapType::BearTrap);
        let small = mdat.size <= MonsterSize::Small;
        if (web && shapeless(mdat)) || (bear && (shapeless(mdat) || small)) {
            self.form_line(Line::NoLongerStuck { web }, events);
            self.reset_utrap(true, events);
        }
        if webmaker(mdat) && trapped(self, UTrapType::Web) {
            self.form_line(Line::OrientOnWeb, events);
            self.reset_utrap(true, events);
        }
    }

    /// The end of `polymon`: what the form can do with `#monster` and `#sit`.
    // C: part of polyself.c polymon
    fn say_form_commands(&mut self, events: &mut Vec<GameEvent>) {
        // selftouch may have made her another monster
        let Some(uptr) = self.youmonst_data() else {
            return;
        };
        let might_hide = is_hider(uptr) || hides_under(uptr);
        let is = |id| uptr.id == Some(id);
        let vampire = is_vampire(uptr) || self.is_vampshifter(self.player_id);
        let uses = [
            (can_breathe(uptr), "use your breath weapon"),
            (attacktype(uptr, AttackType::Spit), "spit venom"),
            (uptr.glyph == 'n', "remove an iron ball"), // S_NYMPH
            (attacktype(uptr, AttackType::Gaze), "gaze at monsters"),
            (might_hide && webmaker(uptr), "hide or to spin a web"),
            (might_hide && !webmaker(uptr), "hide"),
            (!might_hide && webmaker(uptr), "spin a web"),
            (is_were(uptr), "summon help"),
            (is(M::GREMLIN), "multiply in a fountain"),
            (is_unicorn(uptr), "use your horn"),
            (is_mind_flayer(uptr), "emit a mental blast"),
            (uptr.msound == MonsterSound::Shriek, "shriek"),
            (vampire, "change shape"),
        ];
        let eel = is(M::GIANT_EEL) || is(M::ELECTRIC_EEL);
        let lays = lays_eggs(uptr) && self.flags_female() && !eel;
        let egg = if eggs_in_water(uptr) {
            "spawn in the water"
        } else {
            "lay an egg"
        };
        for (_, what) in uses.into_iter().filter(|(can, _)| *can) {
            say(
                events,
                &Messages::use_the_command("monster", what, self.locale),
            );
        }
        if lays {
            say(events, &Messages::use_the_command("sit", egg, self.locale));
        }
    }

    /// C `uasmon_maxStr()`: the most strength the hero's form has. A form of
    /// a player race is held to that race's.
    // C: polyself.c uasmon_maxStr
    #[allow(non_snake_case)]
    pub(crate) fn uasmon_maxStr(&self) -> i32 {
        let Some((ptr, id)) = self.youmonst_data().and_then(|d| Some((d, d.id?))) else {
            return 18; // a test's hero of no role has no species
        };
        let mndx = if is_orc(ptr) {
            if [M::URUK_HAI, M::ORC_CAPTAIN].contains(&id) {
                id
            } else {
                M::ORC
            }
        } else if is_elf(ptr) {
            M::ELF
        } else if is_dwarf(ptr) {
            M::DWARF
        } else if is_gnome(ptr) {
            M::GNOME
        } else {
            id
        };
        // ettins, titans and minotaurs don't pass the is_giant() test; giant
        // mummies and giant zombies do but we throttle those
        let live_giant = is_giant(ptr) && !is_undead(ptr);
        match character_race(mndx) {
            Some(race) => race.attr_max[Attr::Str as usize],
            None if !strongmonst(ptr) => 18,
            None if live_giant => 119, // STR19(19)
            None => 118,               // STR18(100)
        }
    }
}
