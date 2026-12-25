//! The speech of `domonnoise` (card C1): what a monster that talks says, by its sound.

use nethacked_arena::ActorId;
use nethacked_core::ac::ArmorSlot;
use nethacked_data::mondata::{is_dwarf, is_elf, is_gnome, is_mplayer, is_silent, likes_magic};
use nethacked_data::monsters::pmname;
use nethacked_data::role_tables::race_stats;
use nethacked_data::{MonGender, MonsterSpeciesId as M, RaceId, RoleId};
use nethacked_i18n::{an, Messages, MonDoes as D, MonSays as S};
use nethacked_types::ItemClass;

use super::noise::Reply::{self, Does, Says};
use crate::events::GameEvent;
use crate::helpless::MultiReason;
use crate::weapon::is_weptool;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// The hero's polymorphed form (C `u.umonnum` when `Upolyd`).
    pub(super) fn hero_form(&self) -> Option<M> {
        if !self.hero.upolyd() {
            return None;
        }
        self.youmonst_data().and_then(|d| d.id)
    }

    /// `MS_SELL`: the shopkeeper's pitch, or GEICO's slogan to a hallucinating hero.
    // C: sounds.c domonnoise
    pub(super) fn sell_speech(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> Reply {
        let silent = self.mdat(mon).is_some_and(is_silent);
        let isshk = self.arena.actors[mon].mon.isshk;
        if !self.hallucination() || silent || (isshk && self.rn2(2) == 0) {
            self.shk_chat(mon, events);
            return Reply::Nothing;
        }
        Says(S::FifteenMinutes(self.currency(15)))
    }

    /// `MS_VAMPIRE`: by tameness, peacefulness, the night, and what the hero is.
    // not modelled: body_part(BLOOD) of a polymorphed hero (M7)
    // C: sounds.c domonnoise
    pub(super) fn vampire_speech(&mut self, mon: ActorId) -> Reply {
        let isnight = self.night();
        let form = self.hero_form();
        let kindred = matches!(form, Some(M::VAMPIRE | M::VAMPIRE_LEADER));
        let nightchild = matches!(form, Some(M::WOLF | M::WINTER_WOLF | M::WINTER_WOLF_CUB));
        let (female, m) = (self.hero_female(), &self.arena.actors[mon]);
        Says(if m.tameness > 0 {
            if kindred {
                S::GoodTimeMaster { night: isnight }
            } else {
                S::Craving {
                    child: nightchild,
                    midnight: self.midnight(),
                    night: isnight,
                }
            }
        } else if m.is_peaceful {
            if kindred && isnight {
                S::GoodFeeding { female }
            } else if nightchild && isnight {
                S::NiceToHearYou
            } else {
                S::OnlyPotions
            }
        } else if kindred {
            S::HuntingGround
        } else if matches!(form, Some(M::SILVER_DRAGON | M::BABY_SILVER_DRAGON)) {
            S::SilverSheen {
                young: form == Some(M::BABY_SILVER_DRAGON),
            }
        } else if self.rn2(2) == 0 {
            S::SuckYourBlood
        } else {
            let gender = if female {
                MonGender::Female
            } else {
                MonGender::Male
            };
            // C urace.individual (role.c): only a human has a word of its own
            let noun = match self.hero_race {
                RaceId::Human if female => "woman",
                RaceId::Human => "man",
                race => race_stats(race).noun,
            };
            let who = form.map_or(noun, |pm| pmname(pm, gender));
            S::ComeAfter(an(who))
        })
    }

    /// `MS_BONES`: the rattle that freezes the hero two turns.
    // C: sounds.c domonnoise
    pub(super) fn rattle(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> Reply {
        let view = self.monster_view(mon);
        for line in Messages::rattles_noisily(&view, self.locale) {
            say(events, &line);
        }
        self.nomul_wake(2, true);
        self.moveloop.multi_reason = Some(MultiReason::ScaredByRattling);
        Reply::Nothing
    }

    /// `MS_DJINNI`: out of wishes, free, or cross.
    // C: sounds.c domonnoise
    pub(super) fn djinni_speech(&self, mon: ActorId) -> Reply {
        let m = &self.arena.actors[mon];
        let species = self.mdat(mon).and_then(|d| d.id);
        Says(if m.tameness > 0 {
            S::OutOfWishes
        } else if m.is_peaceful && species == Some(M::WATER_DEMON) {
            return Does(D::Gurgles);
        } else if m.is_peaceful {
            S::ImFree
        } else if species != Some(M::PRISONER) {
            S::TeachYou
        } else {
            S::GetMeOut // vague because prisoner might already be out of cell
        })
    }

    /// `MS_BOAST` of a hostile giant.
    // C: sounds.c domonnoise
    pub(super) fn boast(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> Reply {
        match self.rn2(4) {
            0 => {
                let his = self.mhis(mon);
                let view = self.monster_view(mon);
                say(events, &Messages::boasts_gems(&view, his, self.locale));
                Reply::Nothing
            }
            1 => Does(D::ComplainsMutton),
            _ => {
                let at = self.arena.actors[mon].coord;
                self.wake_nearto(at, 7 * 7, events);
                Does(D::FeeFie)
            }
        }
    }

    /// C `mplayer_talk` of a hostile player monster.
    // C: mplayer.c mplayer_talk
    fn mplayer_talk(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let same = self.monsndx(mon) == self.role_monster();
        let n = self.rn2(3) as usize;
        let words = Messages::mplayer_talk(same, n, self.locale);
        say(events, &Messages::verbalize(&words, self.locale));
    }

    /// `MS_HUMANOID`: a threat, or a peaceful one's state, need or interest.
    // C: sounds.c domonnoise
    pub(super) fn humanoid_speech(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> Reply {
        let m = &self.arena.actors[mon];
        if !m.is_peaceful {
            if self.in_endgame() && self.mdat(mon).is_some_and(is_mplayer) {
                self.mplayer_talk(mon, events);
                return Reply::Nothing;
            }
            return Does(D::ThreatensYou);
        }
        let (hp, max, at, mm) = (m.hp, m.max_hp, m.coord, &m.mon);
        let moves = self.scheduler.turn as i64;
        let fed = mm.edog.as_ref().is_some_and(|e| moves > e.hungrytime);
        let hungry = m.tameness > 0 && !mm.isminion && fed;
        let (dazed, blind, trapped) = (mm.mconf || mm.mstun, !mm.mcansee, mm.mtrapped);
        if m.is_fleeing {
            Does(D::WantsNothing)
        } else if hp < max / 4 {
            Does(D::Moans)
        } else if dazed {
            Says(if self.rn2(3) == 0 {
                S::Huh
            } else if self.rn2(2) != 0 {
                S::What
            } else {
                S::Eh
            })
        } else if blind {
            Says(S::CantSee)
        } else if trapped {
            if let Some(t) = self.level.traps.get_mut(&at) {
                t.tseen = true;
            }
            Says(S::Trapped)
        } else if hp < max / 2 {
            Does(D::AsksPotion)
        } else if hungry {
            Says(S::Hungry)
        } else {
            self.interests(mon)
        }
    }

    /// The interests of a peaceful humanoid that is well (sounds.c:1052-1101).
    // C: sounds.c domonnoise
    fn interests(&mut self, mon: ActorId) -> Reply {
        let m = &self.arena.actors[mon];
        let (hp, max) = (m.hp, m.max_hp);
        let Some(d) = self.mdat(mon) else {
            return Does(D::DiscussesExploration);
        };
        let (species, mlet) = (d.id, d.glyph);
        let (elf, dwarf, magic, gnome) = (is_elf(d), is_dwarf(d), likes_magic(d), is_gnome(d));
        if elf {
            Does(D::CursesOrcs)
        } else if dwarf {
            Does(D::TalksMining)
        } else if magic {
            Does(D::TalksSpellcraft)
        } else if mlet == 'C' {
            Does(D::DiscussesHunting) // C `S_CENTAUR`
        } else if gnome {
            let gnomeplan = if self.hallucination() { self.rn2(4) } else { 0 };
            Says(match gnomeplan {
                1 => S::PhaseOne,
                3 => S::PhaseThree,
                _ => S::ManyEnter,
            })
        } else if species == Some(M::HOBBIT) {
            let hurt = hp < max && (max <= 10 || hp <= max - 10);
            Does(if hurt {
                D::ComplainsConditions
            } else {
                D::AsksOneRing
            })
        } else if species == Some(M::ARCHEOLOGIST) {
            Does(D::SpelunkerToday)
        } else if species == Some(M::TOURIST) {
            Says(S::Aloha)
        } else {
            Does(D::DiscussesExploration)
        }
    }

    /// `MS_SEDUCE` (SYSOPT_SEDUCE on): a seducer of the other sex seduces; else she flirts.
    // C: sounds.c domonnoise
    pub(super) fn seduce_speech(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> Reply {
        let nymph = self.mdat(mon).is_some_and(|d| d.glyph == 'n'); // C `S_NYMPH`
        let you = self.player_id;
        if !nymph && self.could_seduce(mon, you, None) == 1 {
            self.doseduce(mon, events);
            return Reply::Nothing;
        }
        // C `mtmp->female`, by its name's gender
        let swval = if self.poly_gender() != self.gender(mon) {
            self.rn2(3)
        } else {
            0
        };
        match swval {
            2 => Says(S::HelloSailor),
            1 => Does(D::ComesOnToYou),
            _ => Does(D::CajolesYou),
        }
    }

    /// `MS_NURSE`: a cancelled nurse hates her job; else she asks the hero to put away her
    /// weapon, undress or relax.
    // C: sounds.c domonnoise
    pub(super) fn nurse_speech(&self, mon: ActorId) -> Reply {
        if self.arena.actors[mon].is_cancelled {
            return Says(S::HateThisJob);
        }
        let weapon = self
            .uwep()
            .and_then(|w| self.weapon_obj(w))
            .is_some_and(|o| o.class == ItemClass::Weapon || is_weptool(o.class, o.skill));
        let armor = [
            ArmorSlot::Cloak,
            ArmorSlot::Suit,
            ArmorSlot::Helmet,
            ArmorSlot::Shield,
            ArmorSlot::Gloves,
            ArmorSlot::Boots,
        ];
        Says(if weapon {
            S::WeaponAway
        } else if armor.into_iter().any(|s| self.worn_in(s).is_some()) {
            if self.role_is(RoleId::Healer) {
                S::DocCooperate
            } else {
                S::Undress
            }
        } else if self.worn_in(ArmorSlot::Shirt).is_some() {
            S::TakeOffShirt
        } else {
            S::Relax
        })
    }

    /// `MS_RIDER`: Death may read Sandman; the Riders ask who the hero thinks she is.
    // not modelled: the tribute, Death's word on a novel she carries, once
    // (`context.tribute.Deathnotice`, u_have_novel, noveltitle) (M8); Death_quote, a passage
    // of the tribute file, which would speak on two draws in three (M8)
    // C: sounds.c domonnoise
    pub(super) fn rider_speech(&mut self, mon: ActorId) -> Reply {
        let death = self.mdat(mon).and_then(|d| d.id) == Some(M::DEATH);
        if death {
            let _quote = self.rn2(3); // Death_quote's chance
        }
        if death && self.rn2(10) == 0 {
            Does(D::ReadsSandman)
        } else {
            Says(S::War)
        }
    }
}
