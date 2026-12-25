//! What a hero's inside does to a monster that she does not digest (C
//! uhitm.c `gulpum`, the damage types).

use nethacked_arena::ActorId;
use nethacked_data::mondata::{amphibious, breathless, enfolds, flaming};
use nethacked_data::{MonsterSpeciesId as Pm, Prop};
use nethacked_i18n::{GulpLine, Messages};
use nethacked_types::{Attack, DamageType as Ad};

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// One of `gulpum`'s lines about `mdef`.
    // C: part of uhitm.c gulpum
    pub(super) fn gulp_say(&mut self, mdef: ActorId, line: GulpLine, events: &mut Vec<GameEvent>) {
        let whom = self.mon_nam(&self.arena.actors[mdef]);
        say(events, &Messages::gulp_line(line, &whom, self.locale));
    }

    /// The damage of one round inside her, of `dam` rolled.
    // C: part of uhitm.c gulpum
    pub(super) fn gulpum_hurts(
        &mut self,
        mdef: ActorId,
        mattk: &Attack,
        dam: i32,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        match mattk.ad {
            Ad::Phys => self.gulpum_phys(mdef, dam, events),
            Ad::Acid => {
                self.gulp_say(mdef, GulpLine::Goo, events);
                if !self.resists_elem(mdef, Prop::AcidRes) {
                    return dam;
                }
                self.gulp_say(mdef, GulpLine::GooHarmless, events);
                0
            }
            Ad::Blind => {
                self.gulpum_blinds(mdef, mattk, dam, events);
                0
            }
            Ad::Elec | Ad::Cold | Ad::Fire => self.gulpum_element(mdef, mattk.ad, dam, events),
            Ad::DrainEnergy => {
                if self.rn2(4) == 0 {
                    self.xdrainenergym(mdef, true, events);
                }
                0
            }
            _ => dam,
        }
    }

    /// AD_PHYS: a fog cloud's moisture, or the crush and the debris.
    // C: part of uhitm.c gulpum
    fn gulpum_phys(&mut self, mdef: ActorId, dam: i32, events: &mut Vec<GameEvent>) -> i32 {
        let form = self.youmonst_data();
        let squashes = form.is_some_and(enfolds);
        if form.is_none_or(|d| d.id != Some(Pm::FOG_CLOUD)) {
            let line = match squashes {
                true => GulpLine::Squashed,
                false => GulpLine::Pummeled,
            };
            self.gulp_say(mdef, line, events);
            return dam;
        }
        self.gulp_say(mdef, GulpLine::Laden, events);
        let breathes_not = |d: &nethacked_data::MonsterDef| breathless(d) || amphibious(d);
        if !self
            .mdat(mdef)
            .is_some_and(|d| breathes_not(d) && !flaming(d))
        {
            return dam;
        }
        self.gulp_say(mdef, GulpLine::Unharmed, events);
        0
    }

    /// AD_BLND: it cannot see in there.
    // C: part of uhitm.c gulpum
    fn gulpum_blinds(
        &mut self,
        mdef: ActorId,
        mattk: &Attack,
        dam: i32,
        events: &mut Vec<GameEvent>,
    ) {
        if !self.can_blnd(self.player_id, mdef, mattk.at) {
            return;
        }
        if self.arena.actors[mdef].mon.mcansee {
            self.gulp_say(mdef, GulpLine::CantSee, events);
        }
        let m = &mut self.arena.actors[mdef].mon;
        m.mcansee = false;
        m.mblinded = (dam + i32::from(m.mblinded)).min(127) as u8;
    }

    /// AD_ELEC, AD_COLD and AD_FIRE, which hurt one time in two.
    // C: part of uhitm.c gulpum
    fn gulpum_element(
        &mut self,
        mdef: ActorId,
        ad: Ad,
        mut dam: i32,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        if self.rn2(2) == 0 {
            return 0;
        }
        let (resistance, safe, hurt) = match ad {
            Ad::Cold => (Prop::ColdRes, GulpLine::Chilly, Some(GulpLine::Freezing)),
            Ad::Fire => (Prop::FireRes, GulpLine::Hot, Some(GulpLine::Burning)),
            _ => {
                self.gulp_say(mdef, GulpLine::Crackles, events);
                (Prop::ShockRes, GulpLine::Unhurt, None)
            }
        };
        if self.resists_elem(mdef, resistance) {
            self.gulp_say(mdef, safe, events);
            dam = 0;
        } else if let Some(line) = hurt {
            self.gulp_say(mdef, line, events);
        }
        self.golemeffects(mdef, ad, dam, events);
        dam
    }
}
