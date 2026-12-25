//! What follows the answers about a new form, and a lycanthrope's changes to
//! and from the beast (C were.c `you_were`, `you_unwere`).

use nethacked_arena::ItemRecord;
use nethacked_core::Reply;
use nethacked_data::mondata::is_were;
use nethacked_data::{pmname, MonGender};
use nethacked_i18n::grammar::an;
use nethacked_i18n::Messages;

use crate::events::GameEvent;
use crate::question::MagicAsk;
use crate::world::{say, SimulationWorld};

use super::{POLY_CONTROLLED, POLY_LOW_CTRL, POLY_MONSTER, POLY_NOFLAGS};

impl SimulationWorld {
    /// The rest of `polyself`, `you_were` or `you_unwere` from an answer.
    pub(crate) fn answer_form(
        &mut self,
        ask: &MagicAsk,
        reply: &Reply,
        events: &mut Vec<GameEvent>,
    ) {
        let yes = *reply == Reply::Yes;
        match *ask {
            MagicAsk::BecomeKind { psflags, tryct } => {
                self.become_answer(reply, (psflags, tryct), events);
                self.short_controlled_form(psflags);
            }
            MagicAsk::Become { mnum, psflags } => {
                if yes {
                    let savedat = self.hero.umonnum;
                    self.become_special(mnum, events);
                    if psflags & POLY_MONSTER != 0 {
                        self.transformed_from(savedat, events); // dopoly goes on
                    }
                }
                self.short_controlled_form(psflags);
            }
            MagicAsk::WereChange { mnum, exercise } => {
                if yes {
                    self.become_beast(mnum, events);
                }
                if let Some((attr, up)) = exercise {
                    self.exercise(attr, up, events);
                }
            }
            MagicAsk::RemainBeast => self.beast_form_ends(yes, events),
            _ => {}
        }
    }

    /// C `peffect_polymorph(otmp)`; true when it asks for the kind.
    // C: potion.c peffect_polymorph
    pub(crate) fn peffect_polymorph(&mut self, otmp: &ItemRecord, events: &mut Vec<GameEvent>) {
        say(
            events,
            Messages::feel_strange(self.hallucination(), self.locale),
        );
        if self.unchanging() {
            return;
        }
        if otmp.buc != nethacked_types::Buc::Blessed || self.hero.upolyd() {
            self.polyself(POLY_NOFLAGS, events);
        } else {
            self.polyself(POLY_CONTROLLED | POLY_LOW_CTRL, events);
            self.short_controlled_form(POLY_LOW_CTRL);
        }
    }

    /// `peffect_polymorph`: the form that a blessed potion (`POLY_LOW_CTRL`)
    /// gave is short, once no question is left.
    // C: part of potion.c peffect_polymorph
    fn short_controlled_form(&mut self, psflags: i32) {
        if psflags & POLY_LOW_CTRL == 0 || self.pending.is_some() {
            return;
        }
        if self.hero.mtimedone != 0 && self.hero.upolyd() {
            // C's `min` is a macro: the lesser of the two is drawn again
            if self.hero.mtimedone >= self.rn2(15) as i32 + 10 {
                self.hero.mtimedone = self.rn2(15) as i32 + 10;
            }
        }
    }

    /// The form's name (`pmname`) and level, while `Upolyd`: what the
    /// status lines show.
    // C: botl.c do_statusline1, do_statusline2
    pub fn form_shown(&self) -> Option<(&'static str, u32)> {
        let form = self.youmonst_data().filter(|_| self.hero.upolyd())?;
        Some((self.form_name(form), form.level))
    }

    /// `nh_timeout`'s `u.mtimedone`: the form's time runs out.
    // C: part of timeout.c nh_timeout
    pub(crate) fn form_time_passes(&mut self, events: &mut Vec<GameEvent>) {
        if self.hero.mtimedone == 0 {
            return;
        }
        self.hero.mtimedone -= 1;
        if self.hero.mtimedone != 0 {
            return;
        }
        if self.unchanging() {
            let level = self.youmonst_data().map_or(0, |d| d.level as i32);
            self.hero.mtimedone = self.rnd((100 * level + 1) as u32) as i32;
        } else if self.youmonst_data().is_some_and(is_were) {
            self.you_unwere(false, events); // if polycontrl, asks whether to rehumanize
        } else {
            self.rehumanize(events);
        }
    }

    /// C `you_were()`: the lycanthrope turns into her beast.
    // C: were.c you_were
    pub(crate) fn you_were(&mut self, events: &mut Vec<GameEvent>) {
        let Some(ulycn) = self.plight.ulycn else {
            return;
        };
        if self.unchanging() || self.hero.umonnum == ulycn {
            return;
        }
        if self.controllable_poly() {
            let id = self.ruleset.monsters[ulycn].id;
            let name = id.map_or("", |id| pmname(id, MonGender::Neutral));
            // skip "were" prefix to get name of beast
            let beast = an(name.strip_prefix("were").unwrap_or(name));
            let prompt = Messages::change_into(&beast, self.locale);
            let ask = MagicAsk::WereChange {
                mnum: ulycn,
                exercise: None,
            };
            self.ask_magic(ask, prompt, Vec::new());
        } else if !self.monster_nearby() {
            self.become_beast(ulycn, events);
        }
    }

    // C: part of were.c you_were
    fn become_beast(&mut self, ulycn: usize, events: &mut Vec<GameEvent>) {
        self.attack.were_changes += 1;
        self.polymon(ulycn as i32, events);
    }

    /// C `you_unwere(purify)`: she turns back, cured with `purify`.
    // C: were.c you_unwere
    pub(crate) fn you_unwere(&mut self, purify: bool, events: &mut Vec<GameEvent>) {
        if purify {
            say(events, Messages::feel_purified(self.locale));
            self.set_ulycn(None);
        }
        if !self.youmonst_data().is_some_and(is_were) {
            return;
        }
        let able = !self.unchanging() && !self.monster_nearby();
        if able && self.controllable_poly() {
            let prompt = Messages::remain_beast(self.locale).into();
            self.ask_magic(MagicAsk::RemainBeast, prompt, Vec::new());
        } else {
            self.beast_form_ends(!able, events);
        }
    }

    // C: part of were.c you_unwere
    fn beast_form_ends(&mut self, remains: bool, events: &mut Vec<GameEvent>) {
        if !self.youmonst_data().is_some_and(is_were) {
            return;
        }
        if !remains {
            self.rehumanize(events);
        } else if self.hero.mtimedone == 0 {
            // 40% of initial were change
            self.hero.mtimedone = self.rn1(200, 200);
        }
    }
}
