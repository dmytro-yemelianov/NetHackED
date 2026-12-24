//! The sound a monster makes when the hero chats with it (card C1): sounds.c `domonnoise`
//! and `mon_is_gecko`. The animal sounds are pets' `animal_noise`; the speech is `speech`.

use nethacked_arena::ActorId;
use nethacked_data::mondata::is_silent;
use nethacked_data::role_tables::race_stats;
use nethacked_data::{MonsterDef, MonsterSound as Ms, MonsterSpeciesId as M};
use nethacked_i18n::{AnimalNoise, Messages, MonDoes, MonSays};

use crate::events::GameEvent;
use crate::pets::same_race;
use crate::uhitm::Shown;
use crate::world::{say, SimulationWorld};

/// What `domonnoise` has the monster do last: C's `pline_msg` (after `Monnam`), its
/// `verbl_msg` (aloud), an animal's sound, or nothing more.
pub(super) enum Reply {
    Nothing,
    Does(MonDoes),
    Says(MonSays),
    Animal(AnimalNoise),
}

impl SimulationWorld {
    /// C `domonnoise(mtmp)`: the sound `mon` makes when the hero chats with it. True when it
    /// took time (C `ECMD_TIME`).
    // C: sounds.c domonnoise
    pub fn domonnoise(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> bool {
        let Some(ptr) = self.mdat(mon) else {
            return false;
        };
        let silent = is_silent(ptr);
        // presumably nearness and sleep checks have already been made
        if self.deaf() {
            return false;
        }
        // shk_chat can handle nonverbal monsters
        if silent && !self.arena.actors[mon].mon.isshk {
            return false;
        }
        let msound = self.chat_sound(mon);
        // be sure to do this before talking; the monster might teleport away
        if !self.canspotmon(&self.arena.actors[mon]) {
            self.map_invisible(self.arena.actors[mon].coord);
        }
        let Some(reply) = self.noise_reply(mon, msound, events) else {
            return false;
        };
        self.say_reply(mon, reply, events);
        true
    }

    /// `domonnoise`'s sound for the chat: a shopkeeper sells, an orc of the hero's race (or
    /// any, to a hallucinating hero) speaks, a tame cow's sound is no bellow, and a gecko the
    /// hallucinating hero sees sells.
    // not modelled: the quest leader, who gives leader speech, and a guardian of another
    // role, who takes the sound of its role (genus) (M8)
    // C: sounds.c domonnoise
    fn chat_sound(&self, mon: ActorId) -> Ms {
        let m = &self.arena.actors[mon];
        let Some(ptr) = self.mdat(mon) else {
            return Ms::Silent;
        };
        let msound = ptr.msound;
        // C `&mons[Race_switch]`, the hero's race unpolymorphed
        let race = self.ruleset.monster(race_stats(self.hero_race).noun);
        let kin = |d: Option<&MonsterDef>| d.is_some_and(|d| same_race(ptr, d));
        if m.mon.isshk {
            Ms::Sell
        } else if msound == Ms::Orc
            && (kin(self.youmonst_data()) || kin(race) || self.hallucination())
        {
            Ms::Humanoid
        } else if msound == Ms::Moo && m.tameness == 0 {
            Ms::Bellow
        } else if self.hallucination() && self.mon_is_gecko(mon) {
            Ms::Sell
        } else {
            msound
        }
    }

    /// C `mon_is_gecko(mon)`: a gecko, or a monster the map shows as one.
    // not modelled: the random monster a hallucinating hero sees there (display, M8)
    // C: sounds.c mon_is_gecko
    fn mon_is_gecko(&self, mon: ActorId) -> bool {
        let species = self.mdat(mon).and_then(|d| d.id);
        if species == Some(M::GECKO) {
            return true;
        }
        // we might be chatting to its tail
        if species == Some(M::LONG_WORM) {
            return false;
        }
        let at = self.arena.actors[mon].coord;
        matches!(self.glyph_at(at), Shown::Monster(Some(pm)) if pm == u32::from(M::GECKO.0))
    }

    /// `domonnoise`'s switch: what `mon` does for `msound`; `None` for a chat that takes no
    /// time (C `ECMD_OK`).
    // not modelled: doconsult, the Oracle's consultation, which takes no time here (M8);
    // quest_chat, the words of the quest's leader, nemesis and guardians (M8)
    // C: sounds.c domonnoise
    fn noise_reply(&mut self, mon: ActorId, msound: Ms, ev: &mut Vec<GameEvent>) -> Option<Reply> {
        use MonDoes as D;
        use MonSays as S;
        use Reply::{Does, Says};
        let m = &self.arena.actors[mon];
        let (peaceful, at) = (m.is_peaceful, m.coord);
        Some(match msound {
            Ms::Oracle => return None,
            Ms::Priest => {
                self.priest_talk(mon, ev);
                Reply::Nothing
            }
            Ms::Leader | Ms::Nemesis | Ms::Guardian => Reply::Nothing,
            Ms::Sell => self.sell_speech(mon, ev),
            Ms::Vampire => self.vampire_speech(mon),
            Ms::Were => self.were_noise(mon, ev),
            Ms::Shriek => {
                self.aggravate(ev);
                Does(D::Shrieks)
            }
            Ms::Imitate => Does(D::ImitatesYou),
            Ms::Bones => self.rattle(mon, ev),
            Ms::Laugh => Does(D::Laughs(self.rn2(4) as usize)),
            Ms::Mumble => Does(D::Mumbles),
            Ms::Orc => Does(D::Grunts),
            Ms::Djinni => self.djinni_speech(mon),
            Ms::Boast if !peaceful => self.boast(mon, ev),
            Ms::Boast | Ms::Humanoid => self.humanoid_speech(mon),
            Ms::Seduce => self.seduce_speech(mon, ev),
            Ms::Arrest if peaceful => Says(S::JustTheFacts {
                female: self.hero_female(),
            }),
            Ms::Arrest => Says(S::Arrest(self.rn2(3) as usize)),
            Ms::Bribe | Ms::Cuss => self.cuss_speech(mon, msound, ev),
            Ms::Spell => Does(D::MuttersCantrip),
            Ms::Nurse => self.nurse_speech(mon),
            Ms::Guard if self.money_cnt() > 0 => Says(S::DropGold),
            Ms::Guard => Says(S::FollowMe),
            Ms::Soldier if peaceful => Says(S::SoldierPax(self.rn2(3) as usize)),
            Ms::Soldier => Says(S::SoldierFoe(self.rn2(3) as usize)),
            Ms::Rider => self.rider_speech(mon),
            Ms::Groan if self.rn2(3) == 0 => Does(D::Groans),
            Ms::Trumpet => {
                self.wake_nearto(at, 11 * 11, ev);
                Reply::Animal(AnimalNoise::Trumpets)
            }
            s if s.is_animal_noise() => match self.animal_noise(mon, s) {
                Some(noise) => Reply::Animal(noise),
                None if s == Ms::Hiss => return None, // no sound
                None => Reply::Nothing,
            },
            _ => Reply::Nothing,
        })
    }

    /// `MS_WERE`: at full moon it howls, by night but once in 13 and by day once in 13.
    // not modelled: Soundeffect (sound, no milestone)
    // C: sounds.c domonnoise
    fn were_noise(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> Reply {
        if !self.clock.full_moon() || self.night() == (self.rn2(13) == 0) {
            return Reply::Does(MonDoes::WhispersMoon);
        }
        let shriek = self.mdat(mon).and_then(|d| d.id) == Some(M::HUMAN_WERERAT);
        let (view, his) = (self.monster_view(mon), self.mhis(mon));
        let line = Messages::blood_curdling(&view, his, shriek, self.locale);
        say(events, &line);
        let at = self.arena.actors[mon].coord;
        self.wake_nearto(at, 11 * 11, events);
        Reply::Nothing
    }

    /// `MS_BRIBE` of a peaceful demon that is not tame bargains; else, as `MS_CUSS`, a hostile
    /// one curses and a peaceful one despairs, or hopes if it is a lawful minion.
    // C: sounds.c domonnoise
    fn cuss_speech(&mut self, mon: ActorId, msound: Ms, ev: &mut Vec<GameEvent>) -> Reply {
        let m = &self.arena.actors[mon];
        let (peaceful, tame) = (m.is_peaceful, m.tameness > 0);
        if msound == Ms::Bribe && peaceful && !tame {
            self.demon_talk(mon, ev);
            Reply::Nothing
        } else if !peaceful {
            self.cuss(mon, ev);
            Reply::Nothing
        } else if self.is_lminion(mon) {
            Reply::Says(MonSays::NotTooLate)
        } else {
            Reply::Says(MonSays::AllDoomed)
        }
    }

    /// The end of `domonnoise`: `Monnam` and what it does, or its words aloud (Death's in
    /// capital letters, without quotes).
    // C: sounds.c domonnoise
    fn say_reply(&mut self, mon: ActorId, reply: Reply, events: &mut Vec<GameEvent>) {
        let line = match reply {
            Reply::Nothing => return,
            Reply::Does(does) => Messages::mon_does(&self.monster_view(mon), does, self.locale),
            Reply::Animal(n) => Messages::animal_noise(&self.monster_view(mon), n, self.locale),
            Reply::Says(says) => {
                let death = self.mdat(mon).and_then(|d| d.id) == Some(M::DEATH);
                Messages::mon_says(&says, death, self.locale)
            }
        };
        say(events, &line);
    }
}
