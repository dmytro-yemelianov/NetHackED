//! Genocide: the scroll, its questions, and those it ends (C read.c
//! `do_genocide`).

mod class;

use nethacked_arena::ItemId;
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_data::mondata::{
    is_demon, is_human, is_vampire, nonliving, type_is_pname, weirdnonliving,
};
use nethacked_data::monsters::{pmname, MonGender};
use nethacked_data::role_tables::role_stats;
use nethacked_data::{ItemKindId as K, MonsterDef, MonsterSpeciesId as M, Prop};
use nethacked_i18n::{DeadInside, Messages};
use nethacked_types::Buc;

use super::Reading;
use crate::end::{EndHow, Killer};
use crate::events::GameEvent;
use crate::mkobj::species::Mndx;
use crate::mon_types::MmFlags;
use crate::mvitals::{G_EXTINCT, G_GENOD, G_NOCORPSE};
use crate::naming::mungspaces;
use crate::peace::alignment_type;
use crate::polyself::POLY_REVERT;
use crate::question::ItemsAsk;
use crate::wish::names::name_to_mon;
use crate::world::{say, SimulationWorld};

/// C `do_genocide`'s `how`: a real one (0: a cursed scroll brings them).
pub(crate) const REALLY: i32 = 1;
/// The hero's own kind, unasked.
const PLAYER: i32 = 2;
/// From a throne.
pub(crate) const ONTHRONE: i32 = 4;

/// C's `i >= 5`: so often it asks.
const TRIES: u8 = 5;

/// What she typed at a question of genocide.
enum Typed {
    Empty,
    /// Escape or "none".
    None,
    /// "?": the list of what is gone.
    List,
    Name(String),
}

impl From<Option<&str>> for Typed {
    // C: part of read.c do_genocide, do_class_genocide
    fn from(typed: Option<&str>) -> Self {
        let Some(buf) = typed.map(mungspaces) else {
            return Typed::None;
        };
        // typed: read.c do_genocide compares what the player wrote
        let none = ["none", "'none'", "nothing"];
        match buf.as_str() {
            "" => Typed::Empty,
            "?" | "'?'" => Typed::List,
            b if none.iter().any(|n| b.eq_ignore_ascii_case(n)) => Typed::None,
            _ => Typed::Name(buf),
        }
    }
}

fn flagged(d: &MonsterDef, flag: &str) -> bool {
    d.gen_flags.iter().any(|f| f == flag)
}

impl SimulationWorld {
    // C: read.c seffect_genocide
    pub(super) fn seffect_genocide(
        &mut self,
        sobj: ItemId,
        events: &mut Vec<GameEvent>,
    ) -> Reading {
        if !self.oc_name_known(K::SCR_GENOCIDE) {
            say(events, Messages::found_a_scroll_of_genocide(self.locale));
        }
        let buc = self.arena.items[sobj].buc;
        if buc == Buc::Blessed {
            self.ask_genocide_class(0, Some(sobj), events);
        } else {
            let how = i32::from(buc != Buc::Cursed) * REALLY;
            let how = how | if self.confusion() { PLAYER } else { 0 };
            self.begin_genocide(how, Some(sobj), events);
        }
        match self.pending.is_some() {
            true => Reading::Asked,
            false => true.into(),
        }
    }

    /// The answer of a genocide's question led to no further one: the scroll
    /// that asked is used up, or the throne may vanish.
    pub(crate) fn genocide_ends(
        &mut self,
        how: i32,
        scroll: Option<ItemId>,
        events: &mut Vec<GameEvent>,
    ) {
        if self.pending.is_some() || self.ending.game.is_some() {
            return;
        }
        match scroll {
            Some(scroll) => self.reading_ends(scroll, true),
            None if how & ONTHRONE != 0 => {
                self.throne_may_vanish(self.hero_coord(), events);
                self.scheduler.hero_act(NORMAL_SPEED); // `dosit` takes the move
            }
            None => {}
        }
    }

    /// C `do_genocide(how)`; `scroll` is what the question's answer uses up.
    // C: read.c do_genocide
    pub(crate) fn begin_genocide(
        &mut self,
        how: i32,
        scroll: Option<ItemId>,
        events: &mut Vec<GameEvent>,
    ) {
        if how & PLAYER != 0 {
            let own = self.hero.umonster; // non-polymorphed mon num
            self.genocide_kind(how, own, true, events);
        } else {
            self.ask_genocide(how, 0, scroll, events);
        }
    }

    /// The next turn of `do_genocide`'s loop, up to `getlin`.
    // C: part of read.c do_genocide
    fn ask_genocide(
        &mut self,
        how: i32,
        tries: u8,
        scroll: Option<ItemId>,
        events: &mut Vec<GameEvent>,
    ) {
        if tries >= TRIES {
            // cursed effect => no free pass (unless rndmonst() fails)
            match self.no_free_pass(how) {
                Some(m) => self.genocide_kind(how, m, false, events),
                None => say(events, Messages::enough_tries(self.locale)),
            }
            return;
        }
        let prompt = Messages::genocide_which_type(tries > 0, self.locale);
        let rows = scroll.map(|id| self.scroll_row(id));
        let ask = ItemsAsk::GenocideSpecies { how, tries };
        self.ask_items(ask, prompt, rows.into_iter().collect());
    }

    /// `!(how & REALLY) && (ptr = rndmonst()) != 0`.
    fn no_free_pass(&mut self, how: i32) -> Option<Mndx> {
        if how & REALLY != 0 {
            return None;
        }
        self.rndmonst()
    }

    /// What she typed after `tries` tries; `None`: Escape.
    // C: read.c do_genocide
    pub(crate) fn do_genocide(
        &mut self,
        (how, tries): (i32, u8),
        typed: Option<&str>,
        scroll: Option<ItemId>,
        events: &mut Vec<GameEvent>,
    ) {
        let loc = self.locale;
        let buf = match Typed::from(typed) {
            Typed::Empty => {
                let last = tries + 1 >= TRIES;
                say(events, Messages::genocide_nothing_typed(false, last, loc));
                return self.ask_genocide(how, tries + 1, scroll, events);
            }
            Typed::None => {
                // choosing "none" preserves genocideless conduct
                // not modelled: livelog of the genocide declined (M8)
                if let Some(m) = self.no_free_pass(how) {
                    self.genocide_kind(how, m, false, events);
                }
                return;
            }
            Typed::List => {
                self.list_genocided('g', events);
                return self.ask_genocide(how, tries, scroll, events);
            }
            Typed::Name(buf) => buf,
        };
        let mndx = self.typed_species(&buf);
        let Some(m) = mndx.filter(|m| !self.is_genod(*m)) else {
            say(events, Messages::such_creatures(mndx.is_some(), loc));
            return self.ask_genocide(how, tries + 1, scroll, events);
        };
        match self.may_genocide(m, events) {
            Some(killplayer) => self.genocide_kind(how, m, killplayer, events),
            None => self.ask_genocide(how, tries + 1, scroll, events),
        }
    }

    /// `name_to_mon` of what she typed, or a pack's own species.
    pub(super) fn typed_species(&self, buf: &str) -> Option<Mndx> {
        let of_c = name_to_mon(buf.as_bytes(), &mut None);
        of_c.and_then(|id| self.species_index(id)).or_else(|| {
            let mut defs = self.ruleset.monsters.iter();
            // typed: read.c do_genocide takes the name the player wrote
            defs.position(|d| d.id.is_none() && d.name.eq_ignore_ascii_case(buf))
        })
    }

    /// C `Your_Own_Role(m) || Your_Own_Race(m)`.
    // C: you.h Your_Own_Role, Your_Own_Race
    pub(super) fn own_role_or_race(&self, m: Mndx) -> bool {
        self.own_kinds().contains(&Some(m))
    }

    /// Whether the species can go, and then whether the hero goes with it.
    // C: part of read.c do_genocide
    fn may_genocide(&mut self, m: Mndx, events: &mut Vec<GameEvent>) -> Option<bool> {
        self.vampire_reverts(m, events);
        // Although "genus" is Latin for race, the hero benefits from both
        // race and role; thus genocide affects either.
        if self.own_role_or_race(m) {
            return Some(true);
        }
        let rules = std::sync::Arc::clone(&self.ruleset);
        let ptr = &rules.monsters[m];
        let sgn = alignment_type(self.hero_alignment()).signum();
        if is_human(ptr) {
            self.adjalign_now(-sgn);
        }
        if is_demon(ptr) {
            self.adjalign_now(sgn);
        }
        if !flagged(ptr, "geno") {
            if !self.deaf() {
                // flags.verbose is on
                for line in Messages::genocide_refused(self.locale) {
                    say(events, line);
                }
            }
            return None;
        }
        // Unchanging prevents rehumanization
        Some(self.unchanging() && m == self.hero.umonnum)
    }

    /// A shifted vampire is first her own form again when that or its bat goes.
    // C: part of read.c do_genocide, do_class_genocide
    pub(super) fn vampire_reverts(&mut self, m: Mndx, events: &mut Vec<GameEvent>) {
        let vampshifted =
            self.is_vampshifter(self.player_id) && !self.youmonst_data().is_some_and(is_vampire);
        let hers = m == self.hero.umonnum || self.hero.mcham == Some(m);
        if self.hero.upolyd() && vampshifted && hers {
            self.polyself(POLY_REVERT, events);
        }
    }

    /// C `mons[m].pmnames[NEUTRAL]`: the name of the species, whatever its sex.
    pub(crate) fn neutral_name(&self, m: Mndx) -> &str {
        let d = &self.ruleset.monsters[m];
        d.id.map_or(&d.name, |id| pmname(id, MonGender::Neutral))
    }

    /// The name of the species, or what a hallucinating hero reads for it:
    /// her own kind.
    // C: part of read.c do_genocide
    fn genocided_name(&self, m: Mndx) -> String {
        let female = self.hero_female();
        if !self.hallucination() {
            return self.neutral_name(m).to_string();
        }
        if self.hero.upolyd() {
            let gender = match female {
                true => MonGender::Female,
                false => MonGender::Male,
            };
            let id = self.youmonst_data().and_then(|d| d.id);
            return id.map_or(String::new(), |id| pmname(id, gender).into());
        }
        let role = role_stats(self.role_name());
        let name = role.map(|r| r.name_female.filter(|_| female).unwrap_or(r.name));
        name.unwrap_or_default().to_lowercase()
    }

    /// The end of `do_genocide`: the species goes, and the hero if
    /// `killplayer`; or they come.
    // C: part of read.c do_genocide
    fn genocide_kind(&mut self, how: i32, m: Mndx, killplayer: bool, events: &mut Vec<GameEvent>) {
        let buf = self.genocided_name(m);
        if how & REALLY == 0 {
            return self.reverse_genocide(m, &buf, events);
        }
        let d = &self.ruleset.monsters[m];
        let one = flagged(d, "uniq") && d.id != Some(M::HIGH_CLERIC) && !self.hallucination();
        let which = match one {
            true if type_is_pname(d) => "",
            true => "the ",
            false => "all ",
        };
        // not modelled: livelog of the genocide (M8)
        self.genocide_slot(m);
        say(events, &Messages::wiped_out(which, &buf, self.locale));
        if killplayer {
            self.genocided_herself(how, m, events);
            if self.ending.game.is_some() {
                return;
            }
        } else if m == self.hero.umonnum {
            self.rehumanize(events);
            if self.ending.game.is_some() {
                return;
            }
        }
        self.kill_genocided_monsters(events);
    }

    /// She named her own kind.
    // C: part of read.c do_genocide
    fn genocided_herself(&mut self, how: i32, m: Mndx, events: &mut Vec<GameEvent>) {
        let max = self.uhp().1;
        self.set_uhp(-1, max);
        let killer = if how & PLAYER != 0 {
            Killer::by("genocidal confusion")
        } else if how & ONTHRONE != 0 {
            Killer::an("imperious order")
        } else {
            Killer::an("scroll of genocide")
        };
        // Polymorphed characters will die as soon as they're rehumanized;
        // Unchanging prevents rehumanization.
        if self.hero.upolyd() && m != self.hero.umonnum {
            let format = killer.format.to_c();
            self.delayed_killer(Prop::Polymorph, format, Some(&killer.name));
            self.feel_dead_inside(events);
        } else {
            events.extend(self.end_game(EndHow::Genocided, killer));
        }
    }

    /// `You_feel("%s inside.", udeadinside())`.
    // C: polyself.c udeadinside
    pub(super) fn feel_dead_inside(&self, events: &mut Vec<GameEvent>) {
        let how = match self.youmonst_data() {
            Some(d) if weirdnonliving(d) => DeadInside::Empty,
            Some(d) if nonliving(d) => DeadInside::Condemned,
            _ => DeadInside::Dead,
        };
        let feel = self.you_feel();
        say(events, &Messages::dead_inside(feel, how, self.locale));
    }

    /// The end of `do_genocide(0)`: four to six of `species`, each with its
    /// company, called `name`.
    // C: part of read.c do_genocide
    pub(crate) fn reverse_genocide(
        &mut self,
        species: Mndx,
        name: &str,
        events: &mut Vec<GameEvent>,
    ) {
        let census = self.monster_census(false);
        let unique = flagged(&self.ruleset.monsters[species], "uniq");
        let mut came = false;
        if !unique && !self.is_gone(species) {
            for _ in 0..self.rn1(3, 4) {
                let here = Some(self.hero_coord());
                let flags = MmFlags::NO_MINVENT | MmFlags::NOMSG;
                if self.makemon(Some(species), here, flags, events).is_none() {
                    break; // couldn't make one
                }
                came = true;
                if self.mv_has(species, G_EXTINCT) {
                    break; // just made last one
                }
            }
        }
        if came {
            // the count of those made doesn't take groups into account
            let several = self.monster_census(false) - census > 1;
            say(events, &Messages::sent_in(name, several, self.locale));
        } else {
            say(events, Messages::nothing_happens(self.locale));
        }
    }

    /// `mvitals[m].mvflags |= (G_GENOD | G_NOCORPSE)`.
    pub(super) fn genocide_slot(&mut self, m: Mndx) {
        let d = &self.ruleset.monsters[m];
        match d.id {
            Some(id) => self.add_mvflags(id, G_GENOD | G_NOCORPSE),
            None => self.genocide_by_name(&d.name.clone()),
        }
    }
}
