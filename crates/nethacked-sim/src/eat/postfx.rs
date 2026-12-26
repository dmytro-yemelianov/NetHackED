//! What a corpse does once it is eaten (C eat.c `cpostfx`, `givit`), and the
//! mimicry that a mimic's flesh brings on.

use nethacked_arena::{ItemId, MApType};
use nethacked_data::mondata::metallivorous;
use nethacked_data::props::intrinsic::{FROMOUTSIDE, INTRINSIC};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop};
use nethacked_i18n::{Conveyed, MealLine, Messages};
use nethacked_types::{AttackType, DamageType};

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::helpless::{AfterNmv, MultiReason, NoMoveMsg};
use crate::mkobj::species::Mndx;
use crate::monmove::resist::dmgtype;
use crate::monmove::wants::attacktype;
use crate::polyself::POLY_NOFLAGS;
use crate::steed::Dismount;
use crate::world::{say, SimulationWorld};

/// The species whose corpse is more than its properties.
enum Flesh {
    /// Nothing more to say.
    Done,
    /// It may still convey something.
    Intrinsics,
}

/// `mappearance` of an object of `kind`.
fn c_otyp(kind: K) -> u32 {
    u32::from(kind.obj_index().c_otyp())
}

impl SimulationWorld {
    /// C `eatmdone`: mimicking is over.
    // C: eat.c eatmdone
    pub(crate) fn eatmdone(&mut self) {
        if self.mimicry_message() {
            self.moveloop.nomovemsg = None;
        }
        let you = &mut self.arena.actors[self.player_id].mon;
        if you.m_ap_type != MApType::Nothing {
            you.pose(MApType::Nothing, 0);
        }
    }

    /// Whether what she will hear when she can move again is C's `eatmbuf`.
    fn mimicry_message(&self) -> bool {
        matches!(
            self.moveloop.nomovemsg,
            Some(NoMoveMsg::PreferMimic { .. } | NoMoveMsg::PreferYourself | NoMoveMsg::RindIntact)
        )
    }

    /// C `eatmupdate`, when hallucination is toggled: she mimics gold, or an
    /// orange.
    // C: eat.c eatmupdate
    pub(crate) fn eatmupdate(&mut self) {
        if !self.mimicry_message() {
            return;
        }
        let you = &self.arena.actors[self.player_id].mon;
        let posed = (you.m_ap_type == MApType::Object).then_some(you.mappearance);
        let (msg, look) = match self.hallucination() {
            false if posed == Some(c_otyp(K::ORANGE)) => (NoMoveMsg::PreferYourself, K::GOLD_PIECE),
            true if posed == Some(c_otyp(K::GOLD_PIECE)) => (NoMoveMsg::RindIntact, K::ORANGE),
            _ => return,
        };
        self.moveloop.nomovemsg = Some(msg);
        self.arena.actors[self.player_id].mon.mappearance = c_otyp(look);
    }

    /// C `Finish_digestion`: she swallowed a monster whole and has finished
    /// digesting its corpse.
    // C: eat.c Finish_digestion
    pub(crate) fn finish_digestion(&mut self, events: &mut Vec<GameEvent>) {
        if let Some(pm) = self.attack.corpsenm_digested.take() {
            self.cpostfx(pm, events);
        }
    }

    /// C `cpostfx(pm)`: a corpse of `pm` is completely consumed.
    // C: eat.c cpostfx
    pub(crate) fn cpostfx(&mut self, pm: Mndx, events: &mut Vec<GameEvent>) {
        // in case `afternmv' didn't get called for previously mimicking gold
        if self.mimicry_message() {
            self.eatmdone();
        }
        let id = self.ruleset.monsters[pm].id;
        let more = self.flesh_changes(id, events);
        if self.ending.game.is_some() {
            return;
        }
        if matches!(more, Flesh::Intrinsics) {
            self.corpse_conveys(pm, id, events);
        }
        let beast = match id {
            Some(M::HUMAN_WERERAT) => M::WERERAT,
            Some(M::HUMAN_WEREJACKAL) => M::WEREJACKAL,
            Some(M::HUMAN_WEREWOLF) => M::WEREWOLF,
            _ => return,
        };
        self.set_ulycn(self.species_index(beast));
        self.retouch_equipment(2, events);
    }

    /// `cpostfx`'s switch over the species.
    // C: part of eat.c cpostfx
    fn flesh_changes(&mut self, id: Option<M>, events: &mut Vec<GameEvent>) -> Flesh {
        match id {
            Some(M::WRAITH) => self.pluslvl(false, events),
            Some(M::HUMAN_WERERAT | M::HUMAN_WEREJACKAL | M::HUMAN_WEREWOLF) => {}
            Some(M::NURSE) => {
                match self.hero.upolyd() {
                    true => self.set_form_hp(self.form_hp().1, self.form_hp().1),
                    false => self.set_uhp(self.uhp().1, self.uhp().1),
                }
                let talk = self.plight.ucreamed == 0;
                self.make_blinded(0, talk, events);
                return Flesh::Intrinsics; // might also convey poison resistance
            }
            Some(M::STALKER) => {
                self.eaten_stalker(events);
                self.stun_more(60, events);
            }
            Some(M::YELLOW_LIGHT | M::GIANT_BAT) => self.stun_more(60, events),
            Some(M::BAT) => self.stun_more(30, events),
            Some(M::GIANT_MIMIC) => self.eaten_mimic(50, events),
            Some(M::LARGE_MIMIC) => self.eaten_mimic(40, events),
            Some(M::SMALL_MIMIC) => self.eaten_mimic(20, events),
            Some(M::QUANTUM_MECHANIC) => self.eaten_quantum_mechanic(events),
            Some(M::LIZARD) => {
                if self.hero.afflictions.transient.stunned > 2 {
                    self.make_stunned(2, false, events);
                }
                if self.hero.afflictions.transient.confused > 2 {
                    self.make_confused(2, false, events);
                }
                return Flesh::Intrinsics; // might convey temporary stoning resist
            }
            Some(M::CHAMELEON | M::DOPPELGANGER | M::SANDESTIN | M::GENETIC_ENGINEER) => {
                self.eaten_shapeshifter(id == Some(M::GENETIC_ENGINEER), events);
            }
            Some(M::DISPLACER_BEAST) => {
                if !self.displaced() {
                    self.toggle_displacement(None, 0, true, events);
                }
                let turns = self.d(6, 6) as i32;
                self.incr_itimeout(Prop::Displaced, turns);
            }
            Some(M::DISENCHANTER) => self.attrcurse(events),
            // life-saved; don't attempt to confer any intrinsics
            Some(M::DEATH | M::PESTILENCE | M::FAMINE) => {}
            Some(M::MIND_FLAYER | M::MASTER_MIND_FLAYER) => return self.eaten_brains(events),
            _ => return Flesh::Intrinsics,
        }
        Flesh::Done
    }

    fn stun_more(&mut self, turns: u32, events: &mut Vec<GameEvent>) {
        let stunned = self.hero.afflictions.transient.stunned;
        self.make_stunned(stunned + turns, false, events);
    }

    // C: part of eat.c cpostfx
    fn eaten_stalker(&mut self, events: &mut Vec<GameEvent>) {
        if !self.invis() {
            let turns = self.rn1(100, 50);
            self.set_itimeout(Prop::Invis, i64::from(turns));
            if !self.blind() && self.uprop(Prop::Invis).blocked == 0 {
                self.self_invis_message(events);
            }
        } else {
            if self.uprop(Prop::Invis).intrinsic & INTRINSIC == 0 {
                say(events, MealLine::Hidden.text(self.locale));
            }
            self.set_intrinsic(Prop::Invis, FROMOUTSIDE);
            self.set_intrinsic(Prop::SeeInvis, FROMOUTSIDE);
        }
    }

    /// She mimics a pile of gold, or an orange, for `turns`.
    // C: part of eat.c cpostfx
    fn eaten_mimic(&mut self, turns: u32, events: &mut Vec<GameEvent>) {
        if self.unchanging() || self.youmonst_data().is_some_and(|d| d.glyph == 'm') {
            return;
        }
        // not modelled: livelog_printf of the first change of form (M8)
        self.conducts.polyselfs += 1; // you're changing form
        let orange = self.hallucination();
        say(events, MealLine::TemptedToMimic(orange).text(self.locale));
        if self.usteed().is_some() {
            self.dismount_steed(Dismount::Fell, events); // a pile of gold can't ride
        }
        let form = self.hero.upolyd().then(|| self.youmonst_data()?.id);
        let msg = NoMoveMsg::PreferMimic {
            form: form.flatten(),
            orange,
        };
        self.nomul_helpless(turns, msg, MultiReason::PretendingToBeGold);
        self.moveloop.afternmv = Some(AfterNmv::Eatmdone);
        let look = if orange { K::ORANGE } else { K::GOLD_PIECE };
        let you = &mut self.arena.actors[self.player_id].mon;
        you.pose(MApType::Object, c_otyp(look));
    }

    // C: part of eat.c cpostfx
    fn eaten_quantum_mechanic(&mut self, events: &mut Vec<GameEvent>) {
        say(events, MealLine::VelocityUncertain.text(self.locale));
        if self.uprop(Prop::Fast).intrinsic & INTRINSIC != 0 {
            self.clear_intrinsic(Prop::Fast, INTRINSIC);
            say(events, MealLine::SeemSlower.text(self.locale));
        } else {
            self.set_intrinsic(Prop::Fast, FROMOUTSIDE);
            say(events, MealLine::SeemFaster.text(self.locale));
        }
    }

    // C: part of eat.c cpostfx
    fn eaten_shapeshifter(&mut self, engineer: bool, events: &mut Vec<GameEvent>) {
        if self.unchanging() {
            return say(events, Messages::feel_polymorph_trap(false, self.locale));
        }
        // polyself() is potentially fatal; if food is a tin, use it up early
        // to keep it out of bones
        if let Some(tin) = self.opened_tin() {
            self.use_up_tin(tin, events);
            // most tin effects end up being skipped
            let metal = self.youmonst_data().is_some_and(metallivorous);
            self.lesshungry(200 + if metal { 5 } else { 0 }, events);
            if self.ending.game.is_some() {
                return;
            }
        }
        let line = match engineer {
            true => MealLine::FreakishMetamorphosis.text(self.locale),
            false => Messages::feel_polymorph_trap(true, self.locale),
        };
        say(events, line);
        self.polyself(POLY_NOFLAGS, events);
    }

    // C: part of eat.c cpostfx
    fn eaten_brains(&mut self, events: &mut Vec<GameEvent>) -> Flesh {
        let int = Attr::Int.index();
        if self.progress.attr_base[int] < self.attr_limits(int).1 {
            if self.rn2(2) == 0 {
                say(events, MealLine::BrainFood.text(self.locale));
                events.extend(self.adjattrib(Attr::Int, 1, 0).1);
                return Flesh::Done; // don't give them telepathy, too
            }
        } else {
            say(events, MealLine::TastedBland.text(self.locale));
        }
        Flesh::Intrinsics
    }

    /// `cpostfx`'s `check_intrinsics`.
    // C: part of eat.c cpostfx
    fn corpse_conveys(&mut self, pm: Mndx, id: Option<M>, events: &mut Vec<GameEvent>) {
        let ptr = &self.ruleset.monsters[pm];
        let trips = dmgtype(ptr, DamageType::Stun)
            || dmgtype(ptr, DamageType::Hallucinate)
            || id == Some(M::VIOLET_FUNGUS);
        let magical = attacktype(ptr, AttackType::Magic) || id == Some(M::NEWT);
        if trips {
            say(events, MealLine::GreatStuff.text(self.locale));
            let turns = self.hero.afflictions.transient.hallucinating + 200;
            self.make_hallucinated(turns, false, events);
        }
        // Eating magical monsters can give you some magical energy.
        if magical {
            self.eye_of_newt_buzz(events);
        }
        // if something was chosen, give it now (givit() might fail)
        match self.corpse_intrinsic(pm) {
            -1 => events.extend(self.gainstr(false, 0, true)),
            n => {
                if let Some(prop) = u8::try_from(n).ok().and_then(Prop::from_c) {
                    self.givit(prop, pm, events);
                }
            }
        }
    }

    /// C `eye_of_newt_buzz`: a small boost of magical energy, perhaps.
    // C: eat.c eye_of_newt_buzz
    fn eye_of_newt_buzz(&mut self, events: &mut Vec<GameEvent>) {
        if self.rn2(3) == 0 && 3 * self.player_pw > 2 * self.player_max_pw {
            return;
        }
        let old_uen = self.player_pw;
        self.player_pw += self.rnd(3);
        if self.player_pw > self.player_max_pw {
            if self.rn2(3) == 0 {
                self.player_max_pw += 1;
                self.raise_uenpeak();
            }
            self.player_pw = self.player_max_pw;
        }
        if old_uen != self.player_pw {
            say(events, MealLine::MildBuzz.text(self.locale));
        }
    }

    /// C `temp_givit(type, ptr)`: acid and stoning resistance come for a time,
    /// more often.
    // C: eat.c temp_givit
    fn temp_givit(&mut self, prop: Prop, pm: Mndx) -> bool {
        let chance = match prop {
            Prop::StoneRes => 6,
            Prop::AcidRes => 3,
            _ => return false,
        };
        let level = self.ruleset.monsters[pm].level;
        level as i64 > i64::from(self.rn2(chance))
    }

    /// C `givit(type, ptr)`: tries to give her the property, by the level of
    /// the monster and what it is.
    // C: eat.c givit
    pub(crate) fn givit(&mut self, prop: Prop, pm: Mndx, events: &mut Vec<GameEvent>) {
        if !self.should_givit(Some(prop), pm) && !self.temp_givit(prop, pm) {
            return;
        }
        let what = match prop {
            Prop::FireRes => Conveyed::Fire,
            Prop::SleepRes => Conveyed::Sleep,
            Prop::ColdRes => Conveyed::Cold,
            Prop::DisintRes => Conveyed::Disintegration,
            Prop::ShockRes => Conveyed::Shock,
            Prop::PoisonRes => Conveyed::Poison(self.poison_resistance()),
            Prop::Teleport => Conveyed::Teleport,
            Prop::TeleportControl => Conveyed::TeleportControl,
            Prop::Telepat => Conveyed::Telepathy,
            Prop::AcidRes => return self.resists_a_while(prop, Conveyed::Acid, events),
            Prop::StoneRes => return self.resists_a_while(prop, Conveyed::Stone, events),
            _ => return,
        };
        if self.uprop(prop).intrinsic & FROMOUTSIDE != 0 {
            return;
        }
        let line = Messages::conveyed(what, self.hallucination(), self.locale);
        say(events, line);
        self.set_intrinsic(prop, FROMOUTSIDE);
        // If blind, make sure monsters show up.
        if prop == Prop::Telepat && self.blind() {
            self.newsym_monsters_in_view();
        }
    }

    // C: part of eat.c givit
    fn resists_a_while(&mut self, prop: Prop, what: Conveyed, events: &mut Vec<GameEvent>) {
        let resists = match prop {
            Prop::AcidRes => self.acid_resistance(),
            _ => self.stone_resistance(),
        };
        if !resists {
            let line = Messages::conveyed(what, self.hallucination(), self.locale);
            say(events, line);
        }
        let turns = self.d(3, 6) as i32;
        self.incr_itimeout(prop, turns);
    }

    /// Whether `otmp` can rot, C `is_rottable`.
    // C: mkobj.c is_rottable
    pub(super) fn is_rottable(&self, otmp: ItemId) -> bool {
        let class = self.arena.items[otmp].class;
        self.damageable(class, self.otyp(otmp)).rottable
    }
}
