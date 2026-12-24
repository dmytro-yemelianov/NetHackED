//! The guardian angel of the Astral Plane (C minion.c): who receives one, and what comes in its
//! stead when conflict turns it away.

use nethacked_arena::ActorId;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, WornMask};
use nethacked_i18n::monnam::monnam_cap;
use nethacked_i18n::{AngelVoice, Messages};

use crate::events::GameEvent;
use crate::makemon::STRAT_APPEARMSG;
use crate::peace::alignment_type;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// The guardian angel `mon` has been affected by conflict and abandons the hero; `None` if
    /// it was not made yet. Two to four hostile ones replace it.
    // C: minion.c lose_guardian_angel
    pub(crate) fn lose_guardian_angel(
        &mut self,
        mon: Option<ActorId>,
        events: &mut Vec<GameEvent>,
    ) {
        if let Some(mon) = mon {
            if self.canspotmon(&self.arena.actors[mon]) {
                let who = monnam_cap(&self.monster_view(mon), self.locale);
                if self.deaf() {
                    say(events, &Messages::angel_vanishes(&who, self.locale));
                } else {
                    say(events, &Messages::angel_rebukes(&who, self.locale));
                    say(events, Messages::have_more_conflict(self.locale));
                }
            }
            self.mongone(mon, events);
        }
        for _ in 0..self.rn1(3, 2) {
            let _ = self.angel_of_her_god(false, events);
        }
    }

    /// An Angel of the hero's god beside her, if there is room.
    // C: minion.c lose_guardian_angel, gain_guardian_angel
    fn angel_of_her_god(&mut self, peaceful: bool, events: &mut Vec<GameEvent>) -> Option<ActorId> {
        let rules = std::sync::Arc::clone(&self.ruleset);
        let angel = self.species_index(M::ANGEL)?;
        let at = self.enexto(self.hero_coord(), &rules.monsters[angel])?;
        let god = alignment_type(self.hero_alignment()) as i8;
        self.mk_roamer(angel, god, at, peaceful, events)
    }

    /// She has just entered the Astral Plane: a tame guardian angel if she is worthy.
    // C: minion.c gain_guardian_angel
    pub(crate) fn gain_guardian_angel(&mut self, events: &mut Vec<GameEvent>) {
        // attempt to cure any deafness now (the divine message will be heard even if that fails)
        self.hear_again(events);
        if self.conflict() {
            self.angel_voice(AngelVoice::Conflict, events);
            // send in some hostile angels instead
            self.lose_guardian_angel(None, events);
        } else if self.alignment_record > 8 {
            // fervent
            self.angel_voice(AngelVoice::Worthy, events);
            if let Some(angel) = self.angel_of_her_god(true, events) {
                self.angel_appears(angel, events);
                self.angel_arms(angel, events);
            }
        }
    }

    /// The voice of her god and what it says.
    // C: minion.c gain_guardian_angel
    fn angel_voice(&mut self, voice: AngelVoice, events: &mut Vec<GameEvent>) {
        let deaf = self.deaf();
        say(events, Messages::angel_voice(voice, deaf, self.locale));
        say(events, Messages::angel_words(voice, self.locale));
    }

    /// The angel is the hero's, and strong enough against the foes of the endgame. It is the one
    /// tame monster without an `edog`. A hero who has kept no pet keeps that conduct: it stays
    /// peaceful.
    // C: minion.c gain_guardian_angel
    fn angel_appears(&mut self, angel: ActorId, events: &mut Vec<GameEvent>) {
        let m = &mut self.arena.actors[angel];
        m.mon.mstrategy &= !STRAT_APPEARMSG;
        if self.conducts.pets != 0 {
            (m.tameness, m.is_tame) = (10, true);
            self.conducts.pets += 1;
        }
        self.shows_up(angel); // newsym
        let blind = self.blind();
        say(events, Messages::angel_near_you(blind, self.locale));
        let level = self.rn1(8, 15) as u32;
        let hp = self.d(level, 10) + 30 + self.rnd(30);
        let m = &mut self.arena.actors[angel];
        m.level = level as _;
        (m.hp, m.max_hp) = (hp, hp);
    }

    /// Its weapon is blessed and better, and it reflects.
    // C: minion.c gain_guardian_angel
    fn angel_arms(&mut self, angel: ActorId, events: &mut Vec<GameEvent>) {
        let weapon = self.select_hwep(angel).unwrap_or_else(|| {
            let saber = self.mksobj(K::SILVER_SABER, false, false);
            let merged = self.mpickobj(angel, saber, events);
            debug_assert!(!merged, "merged weapon?");
            saber
        });
        self.bless(weapon);
        if self.arena.items[weapon].enchantment < 4 {
            let by = self.rnd(4) as i8;
            self.arena.items[weapon].enchantment += by;
        }
        let shield = self.which_armor(angel, WornMask::W_ARMS);
        if shield.and_then(|s| self.otyp(s)) != Some(K::SHIELD_OF_REFLECTION) {
            let _ = self.mongets(angel, K::AMULET_OF_REFLECTION, events);
            self.m_dowear(angel, true, events);
        }
    }
}
