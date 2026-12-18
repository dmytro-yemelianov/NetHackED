//! The sounds of pets (P1; C sounds.c `growl_sound`, `growl`, `yelp`,
//! `whimper`, `beg`, `maybe_gasp`, and of `domonnoise` its head, its tail and
//! the sounds of animals).
//!
//! C stops a run (`svc.context.run`) after each sound; the engine has no
//! running yet (not modelled).

use nethacked_arena::ActorId;
use nethacked_data::mondata::{carnivorous, herbivorous, is_silent};
use nethacked_data::{MonsterSound as Ms, MonsterSpeciesId as M};
use nethacked_i18n::{AnimalNoise, Messages, HALLU_SOUNDS};

use crate::events::GameEvent;
use crate::peace::alignment_type;
use crate::world::{say, SimulationWorld};

/// C `growl_sound(mtmp)` of a species' sound (sounds.c:351): the verb of a
/// growl.
// C: sounds.c growl_sound
pub fn growl_sound(msound: Ms) -> &'static str {
    match msound {
        Ms::Mew | Ms::Hiss => "hiss",
        Ms::Bark | Ms::Growl => "growl",
        Ms::Roar => "roar",
        Ms::Bellow => "bellow",
        Ms::Buzz => "buzz",
        Ms::Sqeek => "squeal",
        Ms::Sqawk => "screech",
        Ms::Neigh => "neigh",
        Ms::Wail => "wail",
        Ms::Groan => "groan",
        Ms::Moo => "low",
        Ms::Silent => "commotion",
        _ => "scream",
    }
}

/// The verb of `yelp` (sounds.c:441-464), by the sound and the hero's
/// deafness.
fn yelp_verb(msound: Ms, deaf: bool) -> Option<&'static str> {
    let (heard, seen) = match msound {
        Ms::Mew => ("yowl", "arch"),
        Ms::Bark | Ms::Growl => ("yelp", "recoil"),
        Ms::Roar => ("snarl", "bluff"),
        Ms::Sqeek => ("squeal", "quiver"),
        Ms::Sqawk => ("screak", "thrash"),
        Ms::Wail => ("wail", "cringe"),
        _ => return None,
    };
    Some(if deaf { seen } else { heard })
}

/// The verb of `whimper` (sounds.c:492-503).
fn whimper_verb(msound: Ms) -> Option<&'static str> {
    match msound {
        Ms::Mew | Ms::Growl => Some("whimper"),
        Ms::Bark => Some("whine"),
        Ms::Sqeek => Some("squeal"),
        _ => None,
    }
}

impl SimulationWorld {
    /// C `helpless(mon)` (monst.h:251): asleep or unable to move.
    pub(crate) fn mon_helpless(&self, mon: ActorId) -> bool {
        let m = &self.arena.actors[mon].mon;
        m.msleeping || !m.mcanmove
    }

    /// `msound` and `mlevel` of `mon`'s species.
    fn sound_of(&self, mon: ActorId) -> (Ms, i32) {
        self.mdat(mon)
            .map_or((Ms::Silent, 0), |d| (d.msound, d.level as i32))
    }

    /// C `ROLL_FROM(h_sounds)`: a hallucinating hero hears this.
    fn hallu_sound(&mut self) -> &'static str {
        HALLU_SOUNDS[self.rn2(HALLU_SOUNDS.len() as u32) as usize]
    }

    /// C `growl(mtmp)`: the sound of a seriously abused pet; it wakes those
    /// within `mlevel * 18`. A sleeping or silent one makes none. True when
    /// its line is still the last one (C `iflags.last_msg == PLNMSG_GROWL`).
    // C: sounds.c growl
    pub fn growl(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> bool {
        let (msound, mlevel) = self.sound_of(mon);
        if self.mon_helpless(mon) || msound == Ms::Silent {
            return false;
        }
        // presumably nearness and soundok checks have already been made
        let verb = if self.hallucination() {
            self.hallu_sound()
        } else {
            growl_sound(msound)
        };
        let mut growled = None; // iflags.last_msg = PLNMSG_GROWL, at this line
        if self.canseemon(&self.arena.actors[mon]) || !self.deaf() {
            let view = self.monster_view(mon);
            growled = Some(events.len());
            say(events, &Messages::mon_noise(&view, verb, true, self.locale));
        }
        let at = self.arena.actors[mon].coord;
        self.wake_nearto(at, mlevel * 18, events);
        // every later line clears iflags.last_msg (pline.c:280-281)
        let line = |e: &GameEvent| matches!(e, GameEvent::LogMessage { .. });
        growled.is_some_and(|at| !events[at + 1..].iter().any(line))
    }

    /// C `yelp(mtmp)`: the sound of a mistreated pet; it wakes those within
    /// `mlevel * 12`.
    // C: sounds.c yelp
    pub fn yelp(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let (msound, mlevel) = self.sound_of(mon);
        if self.mon_helpless(mon) || msound == Ms::Silent {
            return;
        }
        let verb = if self.hallucination() {
            Some(self.hallu_sound())
        } else {
            yelp_verb(msound, self.deaf())
        };
        if let Some(verb) = verb {
            let view = self.monster_view(mon);
            say(events, &Messages::mon_noise(&view, verb, true, self.locale));
            let at = self.arena.actors[mon].coord;
            self.wake_nearto(at, mlevel * 12, events);
        }
    }

    /// C `whimper(mtmp)`: the sound of a distressed pet; it wakes those
    /// within `mlevel * 6`.
    // C: sounds.c whimper
    pub fn whimper(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let (msound, mlevel) = self.sound_of(mon);
        if self.mon_helpless(mon) || msound == Ms::Silent {
            return;
        }
        let verb = if self.hallucination() {
            Some(self.hallu_sound())
        } else {
            whimper_verb(msound)
        };
        if let Some(verb) = verb {
            let view = self.monster_view(mon);
            say(
                events,
                &Messages::mon_noise(&view, verb, false, self.locale),
            );
            let at = self.arena.actors[mon].coord;
            self.wake_nearto(at, mlevel * 6, events);
        }
    }

    /// C `beg(mtmp)`: a pet says it is hungry, by its kind of voice.
    // C: sounds.c beg
    pub fn beg(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let Some(ptr) = self.mdat(mon) else {
            return;
        };
        let (msound, eater) = (ptr.msound, carnivorous(ptr) || herbivorous(ptr));
        let silent = is_silent(ptr);
        if self.mon_helpless(mon) || !eater {
            return;
        }
        // presumably nearness and soundok checks have already been made
        if !silent && msound.is_animal_noise() {
            self.domonnoise(mon, events);
        } else if msound as u8 >= Ms::Humanoid as u8 && msound != Ms::Other {
            if !self.canspotmon(&self.arena.actors[mon]) {
                self.map_invisible(self.arena.actors[mon].coord);
            }
            say(events, Messages::pet_says_hungry(self.locale));
        } else if self.canspotmon(&self.arena.actors[mon]) {
            let view = self.monster_view(mon);
            say(events, &Messages::mon_seems_famished(&view, self.locale));
        }
    }

    /// C `maybe_gasp(mon)`: the hero attacked a peaceful in the sight of
    /// `mon`, a humanoid; the exclamation it makes, if any.
    // not modelled: a renegade or co-aligned angel (EMIN, M5c); a priest's
    // own god (EPRI, M5c), the species' alignment stands for it
    // C: sounds.c maybe_gasp
    pub fn maybe_gasp(&mut self, mon: ActorId) -> Option<String> {
        let ptr = self.mdat(mon)?;
        let mut msound = ptr.msound;
        let (species, mlet, maligntyp) = (ptr.id, ptr.glyph, ptr.maligntyp);
        // C `urole.guardnum`
        let quest = nethacked_core::get_role_quest_config_or_default(&self.role_name);
        let guardnum = self.ruleset.monster(quest.guardian_name).and_then(|d| d.id);
        let coaligned = alignment_type(self.hero_alignment()) == i32::from(maligntyp.signum());
        // other roles' guardians and cross-aligned priests don't gasp
        if (msound == Ms::Guardian && species != guardnum) || (msound == Ms::Priest && !coaligned) {
            msound = Ms::Silent;
        }
        let dogasp = match msound {
            Ms::Humanoid | Ms::Arrest | Ms::Soldier | Ms::Guard | Ms::Nurse | Ms::Seduce => true,
            Ms::Leader | Ms::Guardian | Ms::Sell | Ms::Oracle | Ms::Priest | Ms::Boast => true,
            Ms::Imitate => true,
            // comprehensible word(s) if the hero is a similar type of creature
            Ms::Orc | Ms::Grunt | Ms::Laugh | Ms::Roar | Ms::Bellow | Ms::Djinni => {
                self.youmonst_data().is_some_and(|y| y.glyph == mlet)
            }
            Ms::Vampire | Ms::Were | Ms::Spell => {
                self.youmonst_data().is_some_and(|y| y.glyph == mlet)
            }
            _ => false,
        };
        if !dogasp {
            return None;
        }
        let i = self.rn2(Messages::gasps()) as usize;
        Some(Messages::gasp(i, self.locale).to_string())
    }

    /// C `domonnoise(mtmp)`: the sound `mon` makes. True when it took time
    /// (C `ECMD_TIME`).
    // not modelled: speech (the leader, a guardian of another role, a
    // shopkeeper, an orc that speaks to its kin, a hallucinated gecko that
    // sells, and every sound beyond MS_ANIMAL; M5c)
    // C: sounds.c domonnoise
    pub fn domonnoise(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> bool {
        let Some(ptr) = self.mdat(mon) else {
            return false;
        };
        let (mut msound, silent) = (ptr.msound, is_silent(ptr));
        // presumably nearness and sleep checks have already been made
        if self.deaf() || (silent && !self.arena.actors[mon].mon.isshk) {
            return false;
        }
        if msound == Ms::Moo && self.arena.actors[mon].tameness == 0 {
            msound = Ms::Bellow;
        }
        // before it talks: it may teleport away
        if !self.canspotmon(&self.arena.actors[mon]) {
            self.map_invisible(self.arena.actors[mon].coord);
        }
        if !msound.is_animal_noise() {
            return true;
        }
        let Some(noise) = self.animal_noise(mon, msound) else {
            return msound != Ms::Hiss; // a peaceful hiss is no sound
        };
        let view = self.monster_view(mon);
        say(events, &Messages::animal_noise(&view, noise, self.locale));
        if noise == AnimalNoise::Trumpets {
            let at = self.arena.actors[mon].coord;
            self.wake_nearto(at, 11 * 11, events);
        }
        true
    }

    /// The animal sounds of `domonnoise` (sounds.c:837-955).
    // not modelled: the full moon at night, when a dog howls (no clock)
    // C: sounds.c domonnoise
    fn animal_noise(&mut self, mon: ActorId, msound: Ms) -> Option<AnimalNoise> {
        use AnimalNoise as N;
        let m = &self.arena.actors[mon];
        let (tame, peaceful) = (m.tameness, m.is_peaceful);
        let moves = self.scheduler.turn as i64;
        let hungrytime = m.mon.edog.as_ref().map_or(0, |e| e.hungrytime);
        let upset = m.mon.mconf || m.is_fleeing || m.mon.mtrapped || tame < 5;
        let species = self.mdat(mon).and_then(|d| d.id);
        let pick = |yes: bool, a: N, b: N| if yes { a } else { b };
        Some(match msound {
            Ms::Bark if !peaceful => N::Growls,
            Ms::Bark if tame > 0 && (upset || moves > hungrytime) => N::Whines,
            Ms::Bark if tame > 0 && hungrytime > moves + 1000 => N::Yips,
            Ms::Bark if species == Some(M::DINGO) => return None, // dingos do not bark
            Ms::Bark => N::Barks,
            Ms::Mew if tame > 0 && upset => N::Yowls,
            Ms::Mew if tame > 0 && moves > hungrytime => N::Meows,
            Ms::Mew if tame > 0 && hungrytime > moves + 1000 => N::Purrs,
            Ms::Mew if tame > 0 => N::Mews,
            Ms::Mew | Ms::Growl => pick(peaceful, N::Snarls, N::GrowlsAngrily),
            Ms::Roar => pick(peaceful, N::Snarls, N::Roars),
            Ms::Sqeek => N::Squeaks,
            Ms::Sqawk if species == Some(M::RAVEN) && !peaceful => N::Nevermore,
            Ms::Sqawk => N::Squawks,
            Ms::Hiss if !peaceful => N::Hisses,
            Ms::Hiss => return None,
            Ms::Buzz => pick(peaceful, N::Drones, N::BuzzesAngrily),
            Ms::Grunt => N::Grunts,
            Ms::Neigh if tame < 5 => N::Neighs,
            Ms::Neigh if moves > hungrytime => N::Whinnies,
            Ms::Neigh => N::Whickers,
            Ms::Moo => N::Moos,
            Ms::Bellow => N::Bellows,
            Ms::Chirp => N::Chirps,
            Ms::Wail => N::WailsMournfully,
            Ms::Gurgle => N::Gurgles,
            Ms::Burble => N::Burbles,
            Ms::Trumpet => N::Trumpets,
            _ => return None,
        })
    }
}
