//! Cancellation of a monster or of the hero (zap.c `cancel_monst`).

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::monsters::DamageType;
use nethacked_data::MonsterSpeciesId as M;
use nethacked_i18n::grammar::s_suffix;
use nethacked_i18n::Messages;

use crate::afflict::NOTELL;
use crate::events::GameEvent;
use crate::mdeath::KilledHow;
use crate::ray::c_oclass;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `cancel_monst(mdef, obj, youattack, allow_cancel_kill, self_cancel)`:
    /// the magic of the monster or of the hero goes, with that of its pack for
    /// `self_cancel`. False if it resisted.
    // not modelled: disp.botl, the status line is drawn every step (M8)
    // C: zap.c cancel_monst
    pub(crate) fn cancel_monst(
        &mut self,
        mdef: ActorId,
        obj: ItemId,
        youattack: bool,
        allow_cancel_kill: bool,
        self_cancel: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let youdefend = mdef == self.player_id;
        let resisted = match youdefend {
            true => !youattack && self.antimagic(),
            false => {
                let oclass = c_oclass(self.arena.items[obj].class);
                self.resist(mdef, oclass, 0, NOTELL, events)
            }
        };
        if resisted {
            return false;
        }
        if self_cancel {
            let pack = match youdefend {
                true => self.invent(),
                false => self.minvent(mdef),
            };
            for otmp in pack {
                self.cancel_item(otmp, events);
            }
            if youdefend {
                self.find_ac();
            }
        }
        if youdefend {
            self.cancel_form(events);
            return true;
        }
        self.arena.actors[mdef].is_cancelled = true;
        // force shapeshifter into its base form or mimic to unhide
        self.normal_shape(mdef, events);
        if self.mdat(mdef).is_some_and(|d| d.id == Some(M::CLAY_GOLEM)) {
            if self.canseemon(&self.arena.actors[mdef].clone()) {
                let whose = s_suffix(&self.mon_nam(&self.arena.actors[mdef]));
                say(
                    events,
                    &Messages::writing_vanishes(Some(&whose), self.locale),
                );
            }
            // !allow_cancel_kill is for Magicbane, where clay golem
            // will be killed somewhere back up the call/return chain...
            match (allow_cancel_kill, youattack) {
                (false, _) => {}
                (true, true) => self.killed(mdef, events),
                (true, false) => {
                    let how = KilledHow::Attack(DamageType::Spell);
                    self.monkilled(mdef, Some(""), how, events);
                }
            }
        }
        true
    }

    /// `cancel_monst` of a hero in another form, a were's too.
    // C: part of zap.c cancel_monst
    fn cancel_form(&mut self, events: &mut Vec<GameEvent>) {
        if !self.hero.upolyd() {
            return;
        }
        if self
            .youmonst_data()
            .is_some_and(|d| d.id == Some(M::CLAY_GOLEM))
        {
            if !self.blind() {
                say(events, &Messages::writing_vanishes(None, self.locale));
            } else {
                // note: "dark" rather than "heavy" is intentional...
                let line =
                    Messages::light_headed(self.you_feel(), self.hallucination(), self.locale);
                say(events, &line);
            }
            self.form_dies(events); // fatal; death handled by rehumanize()
            return;
        }
        if self.unchanging() && self.form_hp().0 > 0 {
            say(events, Messages::amulet_hot_then_cools(self.locale));
        } else {
            self.rehumanize(events);
        }
    }
}
