//! Levitation, and the potions whose effect the engine lacks (C `potion.c`
//! `peffects`): the hero is told what C tells one on whom the effect does not
//! show, and learns what that line teaches.

use nethacked_arena::ItemRecord;
use nethacked_core::ac::ArmorSlot;
use nethacked_core::Reply;
use nethacked_data::{props::intrinsic::I_SPECIAL, ItemKindId as K, Prop};
use nethacked_i18n::Messages;
use nethacked_types::{BranchId, Buc, Tile};

use crate::attributes::Attr;
use crate::end::Killer;
use crate::events::GameEvent;
use crate::question::PendingQuestion;
use crate::world::{maybe_half_phys, say, SimulationWorld};

/// What an effect that does not show left C's `dopotion` with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Quaffed {
    /// `gp.potion_nothing`: "You have a peculiar feeling for a moment".
    Nothing,
    /// `gp.potion_unkn`, or `strange_feeling`: the type stays unknown.
    Unknown,
    /// The line gives the type away.
    Shown,
    /// C is still inside the effect's question: the answer does the rest.
    Asked,
}

impl SimulationWorld {
    /// `peffects` of a potion without an effect in the engine.
    // C: potion.c peffects
    pub(super) fn peffects_unseen(
        &mut self,
        otyp: K,
        otmp: &ItemRecord,
        events: &mut Vec<GameEvent>,
    ) -> Quaffed {
        let (cursed, diluted) = (otmp.buc == Buc::Cursed, otmp.obj.odiluted);
        let (halluc, loc) = (self.hallucination(), self.locale);
        let (line, quaffed) = match otyp {
            // not modelled: peffect_hallucination, peffect_confusion,
            // peffect_blindness (M7)
            K::POT_HALLUCINATION | K::POT_CONFUSION | K::POT_BLINDNESS => return Quaffed::Nothing,
            K::POT_INVISIBILITY => return self.peffect_invisibility(cursed, events),
            K::POT_LEVITATION => return self.peffect_levitation(otmp, events),
            K::POT_MONSTER_DETECTION => return self.peffect_monster_detection(otmp, events),
            K::POT_OBJECT_DETECTION => return self.peffect_object_detection(otmp, events),
            K::POT_WATER if otmp.buc == Buc::Uncursed => {
                // not modelled: its nutrition (M7)
                (Messages::tastes_like_water(loc).into(), Quaffed::Shown)
            }
            K::POT_BOOZE => {
                // not modelled: the confusion and the rest of peffect_booze (M7)
                let line = Messages::tastes_like_booze(diluted, halluc, loc);
                (line, Quaffed::Unknown)
            }
            K::POT_ENLIGHTENMENT if cursed => {
                let line = Messages::enlightenment_uneasy(loc);
                (line.into(), Quaffed::Unknown)
            }
            K::POT_SEE_INVISIBLE | K::POT_FRUIT_JUICE => {
                // not modelled: the sight and the nutrition (M7)
                let line = Messages::tastes_like_juice(cursed, diluted, halluc, loc);
                (line, Quaffed::Unknown)
            }
            // not modelled: the paralysis and the sleep (M7)
            K::POT_PARALYSIS => (Messages::you_stiffen(loc).into(), Quaffed::Shown),
            K::POT_SLEEPING => (Messages::you_yawn(loc).into(), Quaffed::Shown),
            // not modelled: what the poison does, and the rest of the lines (M7)
            K::POT_SICKNESS => (Messages::tastes_like_poison(loc).into(), Quaffed::Shown),
            // not modelled: burning oil (M7)
            K::POT_OIL => (Messages::oil_goes_down(cursed, loc).into(), Quaffed::Shown),
            // not modelled: peffect_enlightenment, peffect_gain_energy, and
            // peffect_water of holy and unholy water (M7): all C's lines for
            // them tell the effect
            _ => return Quaffed::Unknown,
        };
        say(events, &line);
        quaffed
    }

    /// Invisibility: a cursed potion makes the hero's presence known, before
    /// C says what did not show.
    // C: part of `peffect_invisibility` (potion.c)
    fn peffect_invisibility(&mut self, cursed: bool, events: &mut Vec<GameEvent>) -> Quaffed {
        // not modelled: the invisibility, for a time or for good, and its
        // draws (M7)
        if cursed {
            say(events, Messages::your_presence_is_known(self.locale));
            // not modelled: aggravate(), which wakes the monsters (M5)
        }
        Quaffed::Nothing
    }

    /// Levitation: the hero floats for a while, the longer the better the
    /// potion; a cursed one lifts her to the ceiling and lets her down.
    // C: potion.c peffect_levitation
    fn peffect_levitation(&mut self, otmp: &ItemRecord, events: &mut Vec<GameEvent>) -> Quaffed {
        let blocked = self.uprop(Prop::Levitation).blocked != 0;
        // already levitating, or can't levitate
        let mut quaffed = Quaffed::Nothing;
        if !self.levitation() && !blocked {
            // to ensure proper operation of float_up(); left so that the
            // cursed effect yields "you float down" on the next turn
            self.set_itimeout(Prop::Levitation, 1);
            self.float_up(events);
            quaffed = Quaffed::Shown;
        }
        match otmp.buc {
            Buc::Cursed => {
                self.clear_intrinsic(Prop::Levitation, I_SPECIAL); // can't descend upon demand
                if !blocked {
                    let rose = self.rise_to_the_ceiling(otmp.obj.dknown, events);
                    quaffed = rose.unwrap_or(quaffed); // not nothing after all
                }
                if quaffed == Quaffed::Asked {
                    return quaffed;
                }
            }
            Buc::Blessed => {
                let n = self.rn1(50, 250);
                self.incr_itimeout(Prop::Levitation, n);
                // can descend at will (stop levitating via '>')
                self.set_intrinsic(Prop::Levitation, I_SPECIAL);
            }
            Buc::Uncursed => {
                let n = self.rn1(140, 10);
                self.incr_itimeout(Prop::Levitation, n);
            }
        }
        // not modelled: spoteffects(FALSE) over a sink (M6)
        self.float_vs_flight(); // levitating blocks flying
        quaffed
    }

    /// The cursed potion takes the hero up the stairs she is on, or bumps her
    /// head. `None` where the level has no ceiling. `seen` is the potion's
    /// `dknown`.
    // C: potion.c peffect_levitation
    fn rise_to_the_ceiling(&mut self, seen: bool, events: &mut Vec<GameEvent>) -> Option<Quaffed> {
        let here = self.hero_coord();
        let tile = self.level.get_tile(here);
        if let Tile::Stairs { up: true } | Tile::BranchStairs { up: true, .. } = tile {
            return Some(self.doup_by_potion(&tile.clone(), seen, events));
        }
        // C has_ceiling; not modelled: the Plane of Earth, which has one (M6)
        if self.current_branch == BranchId::AstralPlane {
            return None;
        }
        let sides = match self.worn_in(ArmorSlot::Helmet) {
            None => 10,
            Some(uarmh) if !self.hard_helmet(uarmh) => 6,
            Some(_) => 3,
        };
        let dmg = self.rnd(sides) as i32;
        let line = Messages::hit_head_on_ceiling(self.ceiling(here), self.locale);
        say(events, &line);
        let dmg = maybe_half_phys(dmg, self.half_physical_damage());
        self.losehp(dmg, Killer::by("colliding with the ceiling"), events);
        Some(Quaffed::Shown)
    }

    /// The stairs under a cursed potion. On the first level they lead out of
    /// the dungeon for good, and C asks, once the load lets her climb.
    /// [`Self::answer_climb`] goes on from there. The potion takes the time,
    /// not the stairs.
    // C: do.c doup
    fn doup_by_potion(&mut self, tile: &Tile, seen: bool, events: &mut Vec<GameEvent>) -> Quaffed {
        let energy = self.scheduler.hero_energy;
        // C ledger_no(&u.uz) == 1
        let first = self.depth == 1 && self.current_branch == BranchId::DungeonsOfDoom;
        let mut quaffed = Quaffed::Shown;
        if !first {
            events.extend(self.handle_ascend());
        } else if !self.doup_too_heavy(tile, events) {
            self.pending = Some(PendingQuestion::Climb {
                prompt: Messages::no_return(self.locale).into(),
                seen,
                spent: 0,
            });
            quaffed = Quaffed::Asked;
        }
        self.scheduler.hero_energy = energy;
        quaffed
    }

    /// The answer to the question on the first level's stairs: `y` takes her
    /// out of the dungeon, any other leaves her on the level. Then the rest of
    /// the potion, which has shown itself either way.
    // C: do.c doup; potion.c peffect_levitation, dopotion
    pub(crate) fn answer_climb(&mut self, reply: Reply) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let Some(PendingQuestion::Climb {
            prompt,
            seen,
            spent,
        }) = self.pending.take()
        else {
            return events;
        };
        if matches!(reply, Reply::Text(_) | Reply::Picks(_)) {
            // C yn_function waits for one of its answers
            say(&mut events, &prompt);
            self.pending = Some(PendingQuestion::Climb {
                prompt,
                seen,
                spent,
            });
            return events;
        }
        if reply == Reply::Yes {
            // not modelled: next_to_u, a pet on a leash (M5)
            events.extend(self.handle_ascend());
        }
        if self.ending.game.is_none() {
            self.float_vs_flight(); // levitating blocks flying
            self.potion_shown(Some(K::POT_LEVITATION).filter(|_| seen));
            self.scheduler.hero_act(spent);
        }
        events
    }

    /// `peffect_acid`: it burns, and cures stoning. The type stays unknown:
    /// holy and unholy water can burn like acid too.
    // C: potion.c peffect_acid
    pub(crate) fn peffect_acid(&mut self, buc: Buc, events: &mut Vec<GameEvent>) {
        // not modelled: the damage and the exercise of the burn (M7)
        let (halluc, loc) = (self.hallucination(), self.locale);
        if self.acid_resistance() {
            say(events, Messages::acid_tastes(halluc, loc));
        } else {
            say(events, Messages::acid_burns(buc, loc));
        }
        if self.hero.afflictions.petrification.is_some() {
            // C: eat.c fix_petrification
            let fine = self.acurr(Attr::Cha) > 15;
            nethacked_core::afflictions::cure_petrification(&mut self.hero);
            say(events, Messages::no_longer_stoned(halluc, fine, loc));
        }
    }
}
