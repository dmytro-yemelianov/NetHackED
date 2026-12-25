//! Casting a spell (C spell.c `docast`, `getspell`, `spelleffects`).

use nethacked_arena::ItemId;
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_data::{ItemKindId as K, Prop, WandDir};
use nethacked_i18n::{CasterLine, Messages};
use nethacked_types::{Buc, Coord, Direction, SkillLevel};
use serde::{Deserialize, Serialize};

use super::spell_skilltype;
use crate::attributes::Attr;
use crate::end::Killer;
use crate::events::GameEvent;
use crate::question::MagicAsk;
use crate::trap::parts::Part;
use crate::world::{maybe_half_phys, say, SimulationWorld};

/// Where a spell goes, when its caster has said so already.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SpellAim {
    /// `spelleffects`'s `atme`.
    AtMe,
    /// She is asked, where C asks her.
    Ask,
    /// C's `getdir` was answered.
    Toward(Direction),
    /// C's `getpos` was answered.
    At(Coord),
}

/// A spell in the air: `spelleffects`'s `pseudo` and `force`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Casting {
    pub book: ItemId,
    pub force: bool,
}

/// How far the effect of a spell came.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Effect {
    Done,
    /// The answer to C's question does the rest.
    Asked,
}

impl SimulationWorld {
    /// C `docast()`, with the spell already picked from the menu.
    // C: spell.c docast, getspell
    pub(crate) fn docast(&mut self, spell: usize, aim: SpellAim, events: &mut Vec<GameEvent>) {
        if self.num_spells() == 0 {
            say(
                events,
                Messages::caster_line(CasterLine::NoSpells, self.locale),
            );
            return;
        }
        if self.rejectcasting(events) {
            return; // no spell chosen
        }
        let Some(otyp) = self.spells.spl_book.get(spell).map(|s| s.sp_id) else {
            say(events, Messages::never_mind(self.locale));
            return;
        };
        if self.spelleffects_aimed(otyp, aim, false, events) != 0 {
            self.scheduler.hero_act(NORMAL_SPEED);
        }
    }

    /// C `spelleffects(spell_otyp, atme, force)`: she casts the spell of the
    /// book `otyp`; `force`, a wizard's, needs no knowledge. 1 when it took
    /// time; 0 too while the spell asks where it goes.
    // C: spell.c spelleffects
    pub(crate) fn spelleffects(
        &mut self,
        otyp: K,
        atme: bool,
        force: bool,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let aim = if atme { SpellAim::AtMe } else { SpellAim::Ask };
        self.spelleffects_aimed(otyp, aim, force, events)
    }

    // C: spell.c spelleffects
    fn spelleffects_aimed(
        &mut self,
        otyp: K,
        aim: SpellAim,
        force: bool,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        if !force {
            match self.spelleffects_check(self.spell_idx(otyp), events) {
                Ok(energy) => self.player_pw -= energy,
                Err(res) => return res,
            }
        }
        self.exercise(Attr::Wis, true, events);
        // a temporary "false" object containing the spell stats
        let book = self.mksobj(otyp, false, false);
        let pseudo = &mut self.arena.items[book];
        pseudo.buc = Buc::Uncursed;
        pseudo.quantity = 20; // do not let useup get it
        let casting = Casting { book, force };
        match self.spell_effect(casting, otyp, aim, events) {
            None => {
                self.obfree(book); // C: impossible("Unknown spell")
                0
            }
            Some(Effect::Asked) => 0,
            Some(Effect::Done) => {
                self.spell_is_cast(casting, events);
                1
            }
        }
    }

    /// The end of `spelleffects`: she gains skill, and the false book goes.
    // C: part of spell.c spelleffects
    pub(crate) fn spell_is_cast(&mut self, casting: Casting, events: &mut Vec<GameEvent>) {
        let otyp = self.otyp(casting.book);
        if let Some(otyp) = otyp.filter(|_| self.ending.game.is_none() && !casting.force) {
            let lev = self.spell_idx(otyp).map(|i| self.spells.spl_book[i].sp_lev);
            self.use_skill(spell_skilltype(otyp), lev.unwrap_or(0) as u16, events);
        }
        self.obfree(casting.book);
    }

    /// `spelleffects`'s switch; `None` for what is no spell.
    // C: part of spell.c spelleffects
    fn spell_effect(
        &mut self,
        casting: Casting,
        otyp: K,
        aim: SpellAim,
        events: &mut Vec<GameEvent>,
    ) -> Option<Effect> {
        let book = casting.book;
        let skilled = self.spell_skill(otyp) >= SkillLevel::Skilled;
        match otyp {
            K::SPE_FIREBALL | K::SPE_CONE_OF_COLD if skilled => {
                return Some(self.throwspell(casting, aim, events));
            }
            _ if self.is_wandlike(otyp) => {
                return Some(self.wandlike_spell(casting, otyp, aim, events));
            }
            K::SPE_JUMPING => return Some(self.jumping_spell(casting, aim, events)),
            K::SPE_MAGIC_MAPPING | K::SPE_CREATE_MONSTER => self.scrolllike_spell(book, events),
            K::SPE_REMOVE_CURSE
            | K::SPE_CONFUSE_MONSTER
            | K::SPE_DETECT_FOOD
            | K::SPE_CAUSE_FEAR
            | K::SPE_IDENTIFY
            | K::SPE_CHARM_MONSTER => {
                self.bless_if(skilled, book); // equivalent to blessed scroll
                self.scrolllike_spell(book, events);
            }
            K::SPE_INVISIBILITY => self.potionlike_spell(book, events),
            K::SPE_HASTE_SELF
            | K::SPE_DETECT_TREASURE
            | K::SPE_DETECT_MONSTERS
            | K::SPE_LEVITATION
            | K::SPE_RESTORE_ABILITY => {
                self.bless_if(skilled, book); // equivalent to blessed potion
                self.potionlike_spell(book, events);
            }
            K::SPE_CURE_BLINDNESS => self.healup(0, 0, false, true, events),
            K::SPE_CURE_SICKNESS => self.cure_sickness(events),
            K::SPE_CREATE_FAMILIAR => {
                self.make_familiar(self.hero_coord(), false, events);
            }
            K::SPE_CLAIRVOYANCE => self.clairvoyance(book, skilled, events),
            K::SPE_PROTECTION => self.cast_protection(events),
            K::SPE_CHAIN_LIGHTNING => self.cast_chain_lightning(events),
            _ => return None,
        }
        Some(Effect::Done)
    }

    /// A high skill yields the effect of a blessed thing.
    fn bless_if(&mut self, skilled: bool, book: ItemId) {
        if skilled {
            self.arena.items[book].buc = Buc::Blessed;
        }
    }

    /// The spells that are duplicates of wand effects.
    // C: part of spell.c spelleffects
    fn is_wandlike(&self, otyp: K) -> bool {
        matches!(
            otyp,
            K::SPE_FIREBALL
                | K::SPE_CONE_OF_COLD
                | K::SPE_FORCE_BOLT
                | K::SPE_SLEEP
                | K::SPE_MAGIC_MISSILE
                | K::SPE_KNOCK
                | K::SPE_SLOW_MONSTER
                | K::SPE_WIZARD_LOCK
                | K::SPE_DIG
                | K::SPE_TURN_UNDEAD
                | K::SPE_POLYMORPH
                | K::SPE_TELEPORT_AWAY
                | K::SPE_CANCELLATION
                | K::SPE_FINGER_OF_DEATH
                | K::SPE_LIGHT
                | K::SPE_DETECT_UNSEEN
                | K::SPE_HEALING
                | K::SPE_EXTRA_HEALING
                | K::SPE_DRAIN_LIFE
                | K::SPE_STONE_TO_FLESH
        )
    }

    /// Whether `spelleffects` asks a direction for the spell `otyp`.
    // C: part of spell.c spelleffects
    fn spell_is_directed(&self, otyp: K) -> bool {
        self.oc_dir(otyp).is_some_and(|d| d != WandDir::NoDir)
    }

    // C: part of spell.c spelleffects
    fn wandlike_spell(
        &mut self,
        casting: Casting,
        otyp: K,
        aim: SpellAim,
        events: &mut Vec<GameEvent>,
    ) -> Effect {
        let book = casting.book;
        if !self.spell_is_directed(otyp) {
            self.weffects(book, (0, 0, 0), events);
            return Effect::Done;
        }
        if matches!(otyp, K::SPE_HEALING | K::SPE_EXTRA_HEALING) {
            // healing and extra healing are actually potion effects, but
            // they've been extended to take a direction like wands
            self.bless_if(self.spell_skill(otyp) >= SkillLevel::Skilled, book);
        }
        let dir = match aim {
            SpellAim::AtMe => {
                self.plight.set_udir(0, 0, 0);
                Some(Direction::None)
            }
            SpellAim::Toward(dir) => self.getdir(dir, events),
            SpellAim::Ask | SpellAim::At(_) => {
                let prompt = Messages::in_what_direction(self.locale);
                let ask = MagicAsk::CastDirection { casting };
                self.ask_magic(ask, prompt.into(), Vec::new());
                return Effect::Asked;
            }
        };
        self.cast_toward(book, dir.is_some(), events);
        Effect::Done
    }

    /// The directed spell of `book` goes where `u.dx`, `u.dy` and `u.dz`
    /// say; where `getdir` was cancelled (not `aimed`), they are those of
    /// her last direction, or what the last ball of fire left there.
    // C: part of spell.c spelleffects
    pub(crate) fn cast_toward(&mut self, book: ItemId, aimed: bool, events: &mut Vec<GameEvent>) {
        if !aimed {
            say(events, Messages::energy_is_released(self.locale));
        }
        match self.plight.way() {
            (0, 0, 0) => {
                // the two balls of an unskilled caster fall through to force bolt
                let physical = matches!(
                    self.otyp(book),
                    Some(K::SPE_FORCE_BOLT | K::SPE_CONE_OF_COLD | K::SPE_FIREBALL)
                );
                self.cast_at_herself(book, physical, events);
            }
            way => self.weffects(book, way, events),
        }
    }

    /// The spell of `book` strikes its caster; `physical` is C's
    /// `physical_damage`.
    // C: spell.c spelleffects
    pub(super) fn cast_at_herself(
        &mut self,
        book: ItemId,
        physical: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let mut damage = self.zapyourself(book, true, events);
        if damage == 0 {
            return;
        }
        if physical {
            damage = maybe_half_phys(damage, self.half_physical_damage());
        }
        let how = format!("zapped {}self with a spell", self.uhim());
        self.losehp(damage, Killer::bare(how), events);
    }

    // C: part of spell.c spelleffects
    fn cure_sickness(&mut self, events: &mut Vec<GameEvent>) {
        let was_sick = self.uprop(Prop::Sick).intrinsic != 0;
        let was_slimed = self.slimed_left() != 0;
        // cure conditions (which updates status) before feedback
        self.healup(0, 0, true, false, events);
        if was_sick || !was_slimed {
            say(events, Messages::not_ill(was_sick, self.locale));
        }
        if was_slimed {
            let line = Messages::slime_disappears(self.locale);
            self.make_slimed(0, Some(line), events);
        }
    }

    // C: part of spell.c spelleffects
    fn clairvoyance(&mut self, book: ItemId, skilled: bool, events: &mut Vec<GameEvent>) {
        use nethacked_core::ac::ArmorSlot;
        if self.uprop(Prop::Clairvoyant).blocked == 0 {
            self.bless_if(skilled, book); // detect monsters as well as map
            self.do_vicinity_map(Some(book), events);
        } else if self.worn_in(ArmorSlot::Helmet).and_then(|h| self.otyp(h)) == Some(K::CORNUTHAUM)
        {
            // at present, only one thing blocks clairvoyance
            let head = self.body_part(self.player_id, Part::Head);
            say(events, &Messages::sense_pointy_hat(head, self.locale));
        }
    }

    // C: part of spell.c spelleffects
    fn jumping_spell(
        &mut self,
        casting: Casting,
        aim: SpellAim,
        events: &mut Vec<GameEvent>,
    ) -> Effect {
        let at = match aim {
            SpellAim::At(at) => Some(at),
            _ => None,
        };
        let skill = self.spell_skill(K::SPE_JUMPING);
        let Some(took) = self.jump((skill as i32).max(1), at, Some(casting), events) else {
            return Effect::Asked;
        };
        self.jump_is_cast(took, events);
        Effect::Done
    }

    /// The spell of jumping is over; `took` if she moved, or tried to.
    // C: part of spell.c spelleffects
    pub(crate) fn jump_is_cast(&mut self, took: bool, events: &mut Vec<GameEvent>) {
        if !took {
            say(events, Messages::nothing_happens(self.locale));
        }
    }
}
