//! The class that a blessed scroll of genocide ends (C read.c
//! `do_class_genocide`).

use nethacked_arena::ItemId;
use nethacked_core::get_role_quest_config_or_default;
use nethacked_data::mondata::type_is_pname;
use nethacked_data::{MonsterDef, MonsterSound, MonsterSpeciesId as M, RoleId};
use nethacked_i18n::{Messages, NoSuchClass};

use super::{flagged, Typed, TRIES};
use crate::end::{EndHow, Killer};
use crate::events::GameEvent;
use crate::mkobj::species::Mndx;
use crate::polyself::class::name_to_monclass;
use crate::question::ItemsAsk;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// The next turn of `do_class_genocide`'s loop, up to `getlin`.
    // C: part of read.c do_class_genocide
    pub(in crate::scroll) fn ask_genocide_class(
        &mut self,
        tries: u8,
        scroll: Option<ItemId>,
        events: &mut Vec<GameEvent>,
    ) {
        if tries >= TRIES {
            say(events, Messages::enough_tries(self.locale));
            return;
        }
        let prompt = Messages::genocide_which_class(tries > 0, self.locale);
        let rows = scroll.map(|id| self.scroll_row(id));
        let ask = ItemsAsk::GenocideClass { tries };
        self.ask_items(ask, prompt, rows.into_iter().collect());
    }

    /// What she typed after `tries` tries; `None`: Escape.
    // C: read.c do_class_genocide
    pub(crate) fn do_class_genocide(
        &mut self,
        tries: u8,
        typed: Option<&str>,
        scroll: Option<ItemId>,
        events: &mut Vec<GameEvent>,
    ) {
        let loc = self.locale;
        let buf = match Typed::from(typed) {
            Typed::Empty => {
                let last = tries + 1 >= TRIES;
                say(events, Messages::genocide_nothing_typed(true, last, loc));
                return self.ask_genocide_class(tries + 1, scroll, events);
            }
            // not modelled: livelog of the class genocide declined (M8)
            Typed::None => return,
            Typed::List => {
                self.list_genocided('g', events);
                return self.ask_genocide_class(tries, scroll, events);
            }
            Typed::Name(buf) => buf,
        };
        let class = name_to_monclass(&buf).0.or_else(|| {
            let m = self.typed_species(&buf)?;
            Some(self.ruleset.monsters[m].glyph)
        });
        if let Some(why) = self.no_such_class(class, buf.chars().count() == 1) {
            // not modelled: "*" of debug mode, which removes every monster (M8)
            say(events, Messages::no_such_class(why, loc));
            return self.ask_genocide_class(tries + 1, scroll, events);
        }
        self.genocide_whole_class(class, events);
    }

    /// Why no species of `class` can be genocided, `None` if one can or the
    /// class is the hero's own.
    // C: part of read.c do_class_genocide
    fn no_such_class(&self, class: Option<char>, symbol: bool) -> Option<NoSuchClass> {
        let (mut immunecnt, mut gonecnt) = (0, 0);
        for (i, d) in self.ruleset.monsters.iter().enumerate() {
            if Some(d.glyph) != class {
                continue;
            }
            if !flagged(d, "geno") {
                immunecnt += 1;
            } else if self.is_genod(i) {
                gonecnt += 1;
            } else {
                return None;
            }
        }
        let mlet = |m: Option<Mndx>| m.map(|m| self.ruleset.monsters[m].glyph);
        if class.is_some() && self.own_kinds().into_iter().any(|m| mlet(m) == class) {
            return None;
        }
        Some(if gonecnt > 0 {
            NoSuchClass::AllGone
        } else if immunecnt > 0 || class == Some('I') {
            NoSuchClass::NotPermitted // 'I': S_invisible
        } else {
            NoSuchClass::Unknown { symbol }
        })
    }

    // C: part of read.c do_class_genocide
    fn genocide_whole_class(&mut self, class: Option<char>, events: &mut Vec<GameEvent>) {
        let of_class = |d: &MonsterDef| Some(d.glyph) == class;
        let kinds = self.ruleset.monsters.iter().enumerate();
        let kinds: Vec<Mndx> = kinds.filter(|(_, d)| of_class(d)).map(|(i, _)| i).collect();
        let (mut feel_dead, mut gameover) = (false, false);
        for i in kinds {
            let d = &self.ruleset.monsters[i];
            let name = self.neutral_name(i).to_string();
            // This check must be first since player monsters might have
            // G_GENOD or !G_GENO.
            if self.own_role_or_race(i) || (flagged(d, "geno") && !self.is_genod(i)) {
                // not modelled: livelog of the class genocided (M8)
                self.genocide_slot(i);
                self.kill_genocided_monsters(events);
                say(events, &Messages::wiped_out("all ", &name, self.locale));
                self.class_reaches_her(i, &mut feel_dead, &mut gameover, events);
                if self.ending.game.is_some() {
                    return;
                }
            } else if self.is_genod(i) {
                if !gameover {
                    say(events, &Messages::already_nonexistent(&name, self.locale));
                }
            } else if !gameover {
                self.not_permitted_kind(i, events);
            }
        }
        if gameover {
            let killer = Killer::an("scroll of genocide");
            events.extend(self.end_game(EndHow::Genocided, killer));
        }
    }

    /// The species `i` of the class was the hero's form, or her own kind.
    // C: part of read.c do_class_genocide
    fn class_reaches_her(
        &mut self,
        i: Mndx,
        feel_dead: &mut bool,
        gameover: &mut bool,
        events: &mut Vec<GameEvent>,
    ) {
        self.vampire_reverts(i, events);
        if self.hero.upolyd() && i == self.hero.umonnum {
            let max = self.form_hp().1;
            self.set_form_hp(-1, max);
            if self.unchanging() {
                if !std::mem::replace(feel_dead, true) {
                    say(events, Messages::genocided_you_die(self.locale));
                }
                // finish genociding this class of monsters before ultimately
                // dying
                *gameover = true;
            } else {
                self.rehumanize(events);
                if self.ending.game.is_some() {
                    return;
                }
            }
        }
        // Self-genocide if it matches either your race or role.
        if self.own_role_or_race(i) {
            let max = self.uhp().1;
            self.set_uhp(-1, max);
            let first = !std::mem::replace(feel_dead, true);
            if self.hero.upolyd() {
                if first {
                    self.feel_dead_inside(events);
                }
            } else {
                if first {
                    say(events, Messages::genocided_you_die(self.locale));
                }
                *gameover = true;
            }
        }
    }

    /// "You aren't permitted to genocide" those of the class that cannot go;
    /// nothing of another role's quest.
    // C: part of read.c do_class_genocide
    fn not_permitted_kind(&self, i: Mndx, events: &mut Vec<GameEvent>) {
        let d = &self.ruleset.monsters[i];
        let quest = get_role_quest_config_or_default(&self.role_name);
        let is = |name: &str| self.ruleset.monster(name).is_some_and(|q| q.id == d.id);
        // suppress feedback about quest beings except for those applicable to
        // our own role
        let told = match d.msound {
            MonsterSound::Leader => is(quest.leader_name),
            MonsterSound::Nemesis => is(quest.nemesis_name),
            MonsterSound::Guardian => is(quest.guardian_name),
            _ => d.id != Some(M::NINJA) || self.role_is(RoleId::Samurai), // nuisance
        };
        if !told {
            return;
        }
        let named = type_is_pname(d);
        let uniq = flagged(d, "uniq") && d.id != Some(M::HIGH_CLERIC);
        let line = Messages::not_permitted(
            self.neutral_name(i),
            uniq && !named,
            uniq || named,
            self.locale,
        );
        say(events, &line);
    }
}
