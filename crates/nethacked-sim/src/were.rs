//! Lycanthropes (C were.c, card W1): a werecreature changes form by day and
//! night, summons its kin, and its bite gives the hero lycanthropy. What the
//! hero smells of a new form out of sight is in `were/smell.rs`.

mod smell;
pub(crate) use smell::olfaction;

pub(crate) use smell::class_is;

use nethacked_arena::ActorId;
use nethacked_data::mondata::{is_human, is_were};
use nethacked_data::props::intrinsic::FROMFORM;
use nethacked_data::{MonsterSpeciesId as M, Prop};
use nethacked_i18n::Messages;

use crate::events::GameEvent;
use crate::mkobj::species::Mndx;
use crate::mon_types::MmFlags;
use crate::world::{say, SimulationWorld};

/// C `counter_were(pm)`: the other form of a lycanthrope, `None` (C
/// `NON_PM`) for any other species.
// C: were.c counter_were
pub(crate) fn counter_were(pm: M) -> Option<M> {
    Some(match pm {
        M::WEREWOLF => M::HUMAN_WEREWOLF,
        M::HUMAN_WEREWOLF => M::WEREWOLF,
        M::WEREJACKAL => M::HUMAN_WEREJACKAL,
        M::HUMAN_WEREJACKAL => M::WEREJACKAL,
        M::WERERAT => M::HUMAN_WERERAT,
        M::HUMAN_WERERAT => M::WERERAT,
        _ => return None,
    })
}

/// C `were_beastie(pm)`: the werebeast a rat, a jackal or a wolf (or its
/// kin) is like, `None` (C `NON_PM`) for any other species.
// C: were.c were_beastie
pub(crate) fn were_beastie(pm: M) -> Option<M> {
    Some(match pm {
        M::WERERAT | M::SEWER_RAT | M::GIANT_RAT | M::RABID_RAT => M::WERERAT,
        M::WEREJACKAL | M::JACKAL | M::FOX | M::COYOTE => M::WEREJACKAL,
        M::WEREWOLF | M::WOLF | M::WARG | M::WINTER_WOLF | M::WINTER_WOLF_CUB => M::WEREWOLF,
        _ => return None,
    })
}

impl SimulationWorld {
    /// C `counter_were(pm)` for the tests and the other lanes.
    pub fn counter_were(&self, pm: M) -> Option<M> {
        counter_were(pm)
    }

    /// C `were_beastie(pm)` for the tests and the hero's lane (M7).
    pub fn were_beastie(&self, pm: M) -> Option<M> {
        were_beastie(pm)
    }

    /// C `set_ulycn(which)`: the hero catches lycanthropy of `which`, or is
    /// cured of it (`None`).
    // C: were.c set_ulycn
    pub fn set_ulycn(&mut self, which: Option<Mndx>) {
        self.plight.ulycn = which;
        // add or remove lycanthrope's innate intrinsics (Drain_resistance):
        // C set_uasmon's PROPSET(DRAIN_RES, resists_drli(&youmonst)), whose
        // `u.ulycn >= LOW_PM` is the one part an unpolymorphed hero meets
        // not modelled: the rest of set_uasmon, a polymorphed form (M7)
        match which {
            Some(_) => self.set_intrinsic(Prop::DrainRes, FROMFORM),
            None => self.clear_intrinsic(Prop::DrainRes, FROMFORM),
        }
    }

    /// C `were_change(mon)`: a lycanthrope in human form turns beast with
    /// one chance in 50 by day (`rn2(50)`), a beast turns human with one in
    /// 30, or always under the hero's protection from shape changers.
    // C: were.c were_change
    pub fn were_change(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let Some(mdat) = self.mdat(mon) else {
            return;
        };
        if !is_were(mdat) {
            return;
        }
        if is_human(mdat) {
            // not modelled: flags.moonphase == FULL_MOON (M7); n is 3 or 10
            // at full moon
            let n = if self.night() { 30 } else { 50 };
            if !self.protection_from_shape_changers() && self.rn2(n) == 0 {
                self.new_were(mon, events); // into its beast form
                self.attack.were_changes += 1;
                self.howl_unseen(mon, events);
            }
        } else if self.rn2(30) == 0 || self.protection_from_shape_changers() {
            self.new_were(mon, events); // back into its human form
            self.attack.were_changes += 1;
        }
    }

    /// `were_change`'s howl of a new beast the hero does not see: a wolf's
    /// or a jackal's (a rat is silent), and it wakes those within 4 squares.
    // C: were.c were_change
    fn howl_unseen(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        if self.deaf() || self.canseemon(&self.arena.actors[mon]) {
            return;
        }
        let wolf = match self.mdat(mon).and_then(|d| d.id) {
            Some(M::WEREWOLF) => true,
            Some(M::WEREJACKAL) => false,
            _ => return,
        };
        // not modelled: Soundeffect(se_canine_howl) (sound, no milestone)
        if let Some(opening) = self.you_hear() {
            say(
                events,
                &Messages::howling_at_the_moon(opening, wolf, self.locale),
            );
        }
        let at = self.arena.actors[mon].coord;
        self.wake_nearto(at, 4 * 4, events);
    }

    /// C `new_were(mon)`: `mon` takes its other form, wakes, heals a quarter
    /// of its lost hit points, breaks out of its armor and may drop its
    /// weapon; on its own move it flees a scary square next to the hero.
    // C: were.c new_were
    pub fn new_were(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let Some(mdat) = self.mdat(mon) else {
            return;
        };
        if self.protection_from_shape_changers() && is_human(mdat) {
            return;
        }
        let to = mdat
            .id
            .and_then(counter_were)
            .and_then(|pm| self.species_index(pm));
        let Some(pm) = to else {
            // C impossible("unknown lycanthrope %s.")
            return;
        };
        if self.canseemon(&self.arena.actors[mon]) && !self.hallucination() {
            let def = &self.ruleset.monsters[pm];
            // pmname()+4: the beast's name past its "were"
            let form = match is_human(def) {
                true => "human",
                false => def.name.get(4..).unwrap_or_default(),
            };
            let line = Messages::changes_into(&self.monster_view(mon), form, self.locale);
            say(events, &line);
        }
        self.set_mon_data(mon, pm);
        let m = &mut self.arena.actors[mon];
        if m.mon.msleeping || !m.mon.mcanmove {
            // the change wakes and revitalizes it
            m.mon.msleeping = false;
            m.mon.mfrozen = 0;
            m.mon.mcanmove = true;
        }
        let lost = (m.max_hp as i32 - m.hp as i32) / 4;
        self.healmon(mon, lost, 0);
        // not modelled: newsym (display)
        self.mon_break_armor(mon, false, events);
        self.possibly_unwield(mon, false, events);
        self.flee_on_new_form(mon, events);
    }

    /// `new_were`'s last test: on its own move, a hostile new form next to
    /// the square it takes for the hero's, when that square scares it, flees
    /// for 2 to 10 turns.
    // C: were.c new_were
    fn flee_on_new_form(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let m = &self.arena.actors[mon];
        if !self.attack.mon_moving || m.is_peaceful {
            return;
        }
        let mu = self.mux(mon);
        if self.onscary(mu, mon) && self.monnear(mon, mu) {
            let fleetime = self.rn1(9, 2);
            self.monflee(mon, fleetime, true, true, events);
        }
    }

    /// C `were_summon(ptr, yours, visible, genbuf)` (were.c): the helpers
    /// made, with C's two outputs, `*visible` (how many of them the hero
    /// sees) and `genbuf` (their kind, "rat", "jackal" or "wolf"), as
    /// `(total, visible, genbuf)`. A hero's summons are tame.
    // C: were.c were_summon
    pub fn were_summon(
        &mut self,
        ptr: Mndx,
        yours: bool,
        events: &mut Vec<GameEvent>,
    ) -> (i32, i32, String) {
        let (mut total, mut visible, mut genbuf) = (0, 0, String::new());
        if self.protection_from_shape_changers() && !yours {
            return (0, 0, genbuf);
        }
        let pm = self.ruleset.monsters[ptr].id;
        for _ in 0..self.rnd(5) {
            let Some((typ, kind)) = self.were_helper(pm) else {
                continue;
            };
            genbuf = kind.into();
            let species = self.species_index(typ);
            let at = self.hero_coord();
            let made = self.makemon(species, Some(at), MmFlags::NONE, events);
            if let Some(helper) = made {
                total += 1;
                if self.canseemon(&self.arena.actors[helper]) {
                    visible += 1;
                }
                if yours {
                    self.tamedog(helper, None, false, events);
                }
            }
        }
        (total, visible, genbuf)
    }

    /// `were_summon`'s helper of the kin of `pm` and its kind, by C's draws;
    /// `None` for a species that is no lycanthrope (C's `continue`).
    // C: were.c were_summon
    fn were_helper(&mut self, pm: Option<M>) -> Option<(M, &'static str)> {
        Some(match pm? {
            M::WERERAT | M::HUMAN_WERERAT => {
                let typ = if self.rn2(3) != 0 {
                    M::SEWER_RAT
                } else if self.rn2(3) != 0 {
                    M::GIANT_RAT
                } else {
                    M::RABID_RAT
                };
                (typ, "rat")
            }
            M::WEREJACKAL | M::HUMAN_WEREJACKAL => {
                let typ = if self.rn2(7) != 0 {
                    M::JACKAL
                } else if self.rn2(3) != 0 {
                    M::COYOTE
                } else {
                    M::FOX
                };
                (typ, "jackal")
            }
            M::WEREWOLF | M::HUMAN_WEREWOLF => {
                let typ = if self.rn2(5) != 0 {
                    M::WOLF
                } else if self.rn2(2) != 0 {
                    M::WARG
                } else {
                    M::WINTER_WOLF
                };
                (typ, "wolf")
            }
            _ => return None,
        })
    }
}
