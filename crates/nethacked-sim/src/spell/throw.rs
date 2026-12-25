//! The ball of fire or cold a skilled caster places (C spell.c `throwspell`
//! and its part of `spelleffects`).

use nethacked_data::attack_tables::{EXPL_FIERY, EXPL_FROSTY};
use nethacked_data::ItemKindId as K;
use nethacked_i18n::{Messages, ThrowLine};
use nethacked_types::{Coord, DoorState, Tile};

use super::cast::{Casting, Effect, SpellAim};
use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::question::MagicAsk;
use crate::throw::isok;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `throwspell()`: she chooses where the ball goes. Where it cannot
    /// go anywhere the spell is cast all the same.
    // not modelled: display_spell_target_positions and
    // can_center_spell_location, which light the squares of getpos (M8)
    // C: spell.c throwspell
    pub(super) fn throwspell(
        &mut self,
        casting: Casting,
        aim: SpellAim,
        events: &mut Vec<GameEvent>,
    ) -> Effect {
        let refusal = if self.plight.uinwater {
            ThrowLine::ThisWeather
        } else if self.is_waterlevel() {
            ThrowLine::WaitForSun
        } else {
            let SpellAim::At(at) = aim else {
                let prompt = Messages::cast_where(self.locale);
                say(events, prompt);
                self.ask_magic(MagicAsk::CastWhere { casting }, prompt.into(), Vec::new());
                return Effect::Asked;
            };
            self.throwspell_at(casting, at, events);
            return Effect::Done;
        };
        say(events, Messages::throw_line(refusal, self.locale));
        Effect::Done
    }

    /// `throwspell` with the square she gave.
    // C: part of spell.c throwspell
    pub(crate) fn throwspell_at(
        &mut self,
        casting: Casting,
        cc: Coord,
        events: &mut Vec<GameEvent>,
    ) {
        let here = self.hero_coord();
        let seen = |w: &Self| {
            let spotted = |m| w.canspotmon(&w.arena.actors[m]);
            cc == here || w.cansee(cc) || w.m_at(cc).is_some_and(spotted)
        };
        let refusal = if here.chebyshev_distance(cc) > 10 {
            ThrowLine::TooFar
        } else if self.plight.uswallow {
            say(
                events,
                Messages::throw_line(ThrowLine::CutShort, self.locale),
            );
            self.exercise(Attr::Wis, false, events); // What were you THINKING!
            let dz = self.plight.udz.into();
            self.plight.set_udir(0, 0, dz);
            self.throw_balls(casting, events);
            return;
        } else if !seen(self) || self.level.get_tile(cc).is_stwall() {
            ThrowLine::NoLock
        } else {
            let dest = (cc.x as isize, cc.y as isize);
            let step = |w: &mut Self, x, y| w.spell_aim_step(x, y);
            let (_, (x, y)) = self.walk_path(here, dest, step);
            let at = isok(x, y).unwrap_or(here);
            let dz = self.plight.udz.into();
            self.plight.set_udir(at.x as i32, at.y as i32, dz);
            self.throw_balls(casting, events);
            return;
        };
        say(events, Messages::throw_line(refusal, self.locale));
    }

    /// C `spell_aim_step(arg, x, y)`: whether the ball flies over (x, y).
    // C: spell.c spell_aim_step
    fn spell_aim_step(&self, x: isize, y: isize) -> bool {
        isok(x, y).is_some_and(|at| {
            let tile = self.level.get_tile(at);
            let open = DoorState::Open;
            tile.zap_pos() || matches!(tile, Tile::Door { state, .. } if *state == open)
        })
    }

    /// Two to nine explosions about the square in `u.dx` and `u.dy`, where C
    /// keeps each blast's square, too. They strike the caster if both are 0,
    /// where an engulfer holds her, and `u.dz` is no old way up or down.
    // C: spell.c spelleffects
    fn throw_balls(&mut self, casting: Casting, events: &mut Vec<GameEvent>) {
        let Some(otyp) = self.otyp(casting.book) else {
            return;
        };
        let expltype = match otyp {
            K::SPE_CONE_OF_COLD => EXPL_FROSTY,
            _ => EXPL_FIERY,
        };
        let kind = i32::from(otyp.0) - i32::from(K::SPE_MAGIC_MISSILE.0) + 10;
        let (cx, cy, dz) = self.plight.way();
        for _ in 0..self.rnd(8) + 1 {
            match self.plight.way() {
                (0, 0, 0) => self.cast_at_herself(casting.book, false, events),
                (x, y, _) => {
                    let at = Coord::new_unchecked(x as usize, y as usize);
                    let dam = self.spell_damage_bonus(self.hero_level() as i32 / 2 + 1);
                    self.explode(at, kind, dam, 0, expltype, events);
                }
            }
            if self.ending.game.is_some() {
                return; // C: done() does not come back
            }
            let x = cx + self.rnd(3) as i32 - 2;
            let y = cy + self.rnd(3) as i32 - 2;
            let free = isok(x as isize, y as isize).is_some_and(|c| {
                self.cansee(c) && !self.level.get_tile(c).is_stwall() && !self.plight.uswallow
            });
            // else the spell is reflected back to center
            let (x, y) = if free { (x, y) } else { (cx, cy) };
            self.plight.set_udir(x, y, dz);
        }
    }
}
