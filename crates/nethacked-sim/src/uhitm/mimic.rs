//! A mimic the hero finds (C `uhitm.c` `that_is_a_mimic`,
//! `stumble_onto_mimic`): "That boulder is a sleeping small mimic!"

use nethacked_arena::{ActorId, MApType};
use nethacked_data::symbols::cmap::S_trapped_chest;
use nethacked_data::symbols::MAP_SYMS;
use nethacked_data::{pmname, MonsterSpeciesId};
use nethacked_dungeon::Posed;
use nethacked_i18n::monnam::{self, Article, EXACT_NAME};
use nethacked_i18n::objnam;
use nethacked_i18n::{Messages, MimicLook};

use super::checks::Shown;
use crate::events::GameEvent;
use crate::monnam::mgender;
use crate::world::{say, SimulationWorld};

/// What the map showed where the mimic is (C's `fmtbuf`).
enum Look {
    Plain,
    Furniture(&'static str),
    Object(String, bool),
    Monster(&'static str),
}

impl SimulationWorld {
    /// C `stumble_onto_mimic(mtmp)`: the hero finds the mimic she ran into,
    /// which may hold her, and it wakes, its disguise gone.
    // C: uhitm.c stumble_onto_mimic
    pub(crate) fn stumble_onto_mimic(&mut self, mtmp: ActorId, events: &mut Vec<GameEvent>) {
        self.that_is_a_mimic(mtmp, true, false, events);
        self.mimic_holds_hero(mtmp);
        self.wakeup(mtmp, false, events);
        // wakeup does not show it to a blind hero though it hides no more
        let m = &self.arena.actors[mtmp];
        let at = m.coord;
        if !self.canspotmon(m) && !self.level.remembered_unseen.contains(&at) {
            self.map_invisible(at);
        }
    }

    /// C `that_is_a_mimic(mtmp, mimic_flags)`: the line of what the mimic
    /// looked like and what it is; `reveal` (C `MIM_REVEAL`) shows it,
    /// `omit_wait` (C `MIM_OMIT_WAIT`) drops "Wait!  ".
    // C: uhitm.c that_is_a_mimic
    pub(crate) fn that_is_a_mimic(
        &mut self,
        mtmp: ActorId,
        reveal: bool,
        omit_wait: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let (look, what) = match self.blind() {
            true => (Look::Plain, self.mimic_felt(mtmp)),
            false => (self.mimic_look(mtmp), Some(self.mimic_what(mtmp))),
        };
        if let Some(what) = what {
            let look = match &look {
                Look::Plain => MimicLook::Plain,
                Look::Furniture(expl) => MimicLook::Furniture(expl),
                Look::Object(name, plural) => MimicLook::Object {
                    name,
                    plural: *plural,
                },
                Look::Monster(pm) => MimicLook::Monster(pm),
            };
            let line = Messages::that_is_a_mimic(look, &what, omit_wait, self.locale);
            say(events, &line);
        }
        if reveal {
            self.seemimic(mtmp, events);
        }
    }

    /// What a blind hero calls the mimic: "a monster", or with telepathy the
    /// monster it played; nothing for another shape.
    // C: uhitm.c that_is_a_mimic
    fn mimic_felt(&self, mtmp: ActorId) -> Option<String> {
        if !self.blind_telepat() {
            Some(Messages::a_monster(self.locale).into())
        } else if self.arena.actors[mtmp].mon.m_ap_type == MApType::Monster {
            Some(monnam::a_monnam(&self.monster_view(mtmp), self.locale)) // differs from what was sensed
        } else {
            None
        }
    }

    /// What the map shows where the mimic is, for the line's start.
    // C: uhitm.c that_is_a_mimic
    fn mimic_look(&mut self, mtmp: ActorId) -> Look {
        let m = &self.arena.actors[mtmp];
        let (at, shape) = (m.coord, m.mon.m_ap_type);
        match self.glyph_at(at) {
            Shown::Posed(Posed::Furniture(sym)) if shape == MApType::Furniture => {
                Look::Furniture(MAP_SYMS[sym as usize].explain)
            }
            Shown::Cmap(sym)
                if shape == MApType::Furniture
                    || (shape == MApType::Object && sym == S_trapped_chest) =>
            {
                Look::Furniture(MAP_SYMS[sym].explain)
            }
            Shown::Posed(Posed::Object { otyp, .. })
                if shape == MApType::Object && otyp == m.mon.mappearance =>
            {
                let (name, _, plural) = self.mimic_object(mtmp);
                Look::Object(name, plural)
            }
            Shown::Posed(Posed::Object { .. }) => match self.remembered_object(at) {
                // what another mimic left on the map
                Some(glyph) => {
                    let view = self.object_from_map(glyph, at).view;
                    Look::Object(objnam::simpleonames(&view, self.locale), view.quan > 1)
                }
                None => Look::Object(self.strange_object(), false),
            },
            Shown::Object(id) => {
                if at.is_adjacent(self.hero_coord()) && self.observes() {
                    self.observe_object(id);
                }
                Look::Object(self.simpleonames(id), self.is_plural(id))
            }
            Shown::Monster(pm) => {
                let own = self.mdat(mtmp).and_then(|d| d.id);
                let id = pm.map(|pm| MonsterSpeciesId(pm as u16)).or(own);
                id.map_or(Look::Plain, |id| Look::Monster(pmname(id, mgender(m))))
            }
            _ => Look::Plain,
        }
    }

    /// What the line calls the mimic (C's `what`).
    // C: uhitm.c that_is_a_mimic
    fn mimic_what(&self, mtmp: ActorId) -> String {
        let m = &self.arena.actors[mtmp];
        let (view, locale, shape) = (self.monster_view(mtmp), self.locale, m.mon.m_ap_type);
        let mimic = self.mdat(mtmp).is_some_and(|d| d.glyph == 'm'); // S_MIMIC
        let still = m.mon.msleeping || m.mon.mfrozen != 0;
        if m.mon.minvis && !self.see_invisible() {
            // a cloned Wizard who played another monster and went invisible
            Messages::a_monster(locale).into()
        } else if shape == MApType::Monster {
            monnam::x_monnam(&view, Article::A, None, EXACT_NAME, true, locale)
        } else if mimic && matches!(shape, MApType::Object | MApType::Furniture) && still {
            // BUG: this will misclassify a paralyzed mimic as sleeping
            monnam::x_monnam(&view, Article::A, Some("sleeping"), 0, false, locale)
        } else {
            monnam::a_monnam(&view, locale)
        }
    }
}
