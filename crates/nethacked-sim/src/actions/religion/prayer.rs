//! `#pray` (pray.c `dopray`): what the prayer will bring is settled as it
//! begins, and comes when it ends, three turns later.

use nethacked_arena::{ActorId, ItemId};
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_data::mondata::{is_demon, is_undead};
use nethacked_data::ItemKindId as K;
use nethacked_i18n::{AltarWater, Messages, PrayerLine};
use nethacked_types::{Alignment, Buc, ItemClass};

use crate::attributes::Attr;
use crate::end::Killer;
use crate::events::GameEvent;
use crate::helpless::{AfterNmv, MultiReason, NoMoveMsg};
use crate::trap::statue::Animate;
use crate::world::{say, SimulationWorld};

/// C `gp.p_type`.
const TO_MOLOCH: i32 = -2;
const PERVERSION: i32 = -1;
const TOO_SOON: i32 = 0;
const TOO_NAUGHTY: i32 = 1;
const CROSS_ALIGNED: i32 = 2;
const COALIGNED: i32 = 3;

/// The way `prayer_done` goes once Moloch has had his laugh.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Branch {
    Undead,
    Gehennom,
    TooSoon,
    Naughty,
    CrossAligned,
    Coaligned,
}

/// C's `Killer.name` of an undead form's prayer.
const UNDEAD_TURNING: &str = "residual undead turning effect";

impl SimulationWorld {
    /// The god of the altar the hero stands on.
    // C: pray.c a_align
    pub(super) fn altar_god(&self) -> Option<Alignment> {
        let altar = self.level.get_tile(self.hero_coord()).altar_of();
        altar.map(|(align, _)| align)
    }

    /// C `can_pray(praying)`: settles `p_aligntyp`, `p_trouble` and `p_type`;
    /// false when she cannot (or, not `praying`, when it is not safe).
    // C: pray.c can_pray
    pub(crate) fn can_pray(&mut self, praying: bool, events: &mut Vec<GameEvent>) -> bool {
        let ours = self.hero_alignment();
        let god = self.altar_god().unwrap_or(ours);
        self.gods.p_aligntyp = god;
        self.gods.p_trouble = self.in_trouble();
        // ok if chaotic or none (Moloch), C says; its test lets only neutral by
        if self.youmonst_data().is_some_and(is_demon) && god != Alignment::Neutral {
            if praying {
                say(events, Messages::praying_is_repugnant(self.locale));
            }
            return false;
        }
        if praying {
            // not modelled: align_gname's god of a hallucination (display RNG, M8)
            let god = self.align_gname(Some(god));
            say(events, &Messages::begin_praying(&god, self.locale));
        }
        let opposite = matches!(
            (ours, god),
            (Alignment::Lawful, Alignment::Chaotic) | (Alignment::Chaotic, Alignment::Lawful)
        );
        let alignment = match self.alignment_record {
            record if opposite => -record,
            record if ours != god => record / 2,
            record => record,
        };
        self.gods.p_type = self.prayer_type(god, alignment);
        if self.youmonst_data().is_some_and(is_undead)
            && !self.inhell()
            && (god == Alignment::Lawful || (god == Alignment::Neutral && self.rn2(10) == 0))
        {
            self.gods.p_type = PERVERSION;
        }
        praying || (self.gods.p_type == COALIGNED && !self.inhell())
    }

    /// `can_pray`'s `p_type` of a prayer to `god`, with `alignment` toward it.
    // C: part of `can_pray` (pray.c)
    fn prayer_type(&self, god: Alignment, alignment: i32) -> i32 {
        let trouble = self.gods.p_trouble;
        let patience = match trouble {
            1.. => 200, // big trouble
            0 => 0,     // not in trouble
            _ => 100,   // minor difficulty
        };
        if god == Alignment::Unaligned {
            TO_MOLOCH
        } else if self.gods.ublesscnt > patience {
            TOO_SOON
        } else if self.luck() < 0 || self.gods.ugangr != 0 || alignment < 0 {
            TOO_NAUGHTY
        } else if self.on_altar() && self.hero_alignment() != god {
            CROSS_ALIGNED
        } else {
            COALIGNED
        }
    }

    /// C `dopray()` once she is sure.
    // not modelled: the livelog, and "Force the gods to be pleased?" of wizard mode (M8)
    // C: pray.c dopray
    pub(crate) fn dopray(&mut self, events: &mut Vec<GameEvent>) {
        nethacked_core::conducts::record_altar_action(&mut self.conducts);
        // set up p_type and p_alignment
        if !self.can_pray(true, events) {
            return;
        }
        self.nomul_helpless(3, NoMoveMsg::FinishPrayer, MultiReason::Praying);
        self.moveloop.afternmv = Some(AfterNmv::PrayerDone);
        if self.gods.p_type == COALIGNED && !self.inhell() {
            // if you've been true to your god you can't die while you pray
            if !self.blind() {
                self.pray_say(PrayerLine::ShimmeringLight, events);
            }
            self.gods.uinvulnerable = true;
        }
        self.scheduler.hero_act(NORMAL_SPEED);
    }

    /// C `prayer_done()`, when the three turns are over.
    // C: pray.c prayer_done
    pub(crate) fn prayer_done(&mut self, events: &mut Vec<GameEvent>) {
        let alignment = self.gods.p_aligntyp;
        self.gods.uinvulnerable = false;
        if self.gods.p_type == TO_MOLOCH {
            // praying at an unaligned altar, not necessarily in Gehennom
            say(
                events,
                &Messages::diabolical_laughter(self.deaf(), self.locale),
            );
            self.wake_nearby(false, events);
            self.adjalign_now(-2);
            self.exercise(Attr::Wis, false, events);
            if !self.inhell() {
                // hero's god[dess] seems to be keeping his/her head down
                self.pray_say(PrayerLine::NothingElseHappens, events);
                return;
            } // else use regular Inhell result below
        }
        let ours = self.hero_alignment();
        let cross = self.on_altar() && ours != alignment;
        match self.prayer_branch() {
            Branch::Undead => self.pray_as_undead(alignment, events),
            Branch::Gehennom => self.prayed_in_gehennom(alignment, events),
            Branch::TooSoon => {
                if cross {
                    self.water_prayer(false, events);
                }
                self.prayed_too_soon(events);
            }
            Branch::Naughty => {
                if cross {
                    self.water_prayer(false, events);
                }
                self.angrygods(ours, events); // naughty
            }
            Branch::CrossAligned => {
                if self.water_prayer(false, events) {
                    // attempted water prayer on a non-coaligned altar
                    self.prayed_too_soon(events);
                } else {
                    self.pleased(alignment, events);
                }
            }
            Branch::Coaligned => {
                if self.on_altar() {
                    self.pray_revive(events);
                    self.water_prayer(true, events);
                }
                self.pleased(alignment, events); // nice
            }
        }
    }

    // C: part of `prayer_done` (pray.c)
    pub(super) fn prayer_branch(&self) -> Branch {
        match self.gods.p_type {
            PERVERSION => Branch::Undead,
            _ if self.inhell() => Branch::Gehennom,
            TOO_SOON => Branch::TooSoon,
            TOO_NAUGHTY => Branch::Naughty,
            CROSS_ALIGNED => Branch::CrossAligned,
            _ => Branch::Coaligned,
        }
    }

    /// Whether Gehennom's silence turns to anger with no draw to decide it.
    // C: part of `prayer_done` (pray.c)
    pub(super) fn surely_angry_below(&self) -> bool {
        self.alignment_record <= 0
    }

    // C: part of `prayer_done` (pray.c)
    pub(super) fn prays_to_moloch(&self) -> bool {
        self.gods.p_type == TO_MOLOCH
    }

    // C: part of `prayer_done` (pray.c)
    fn prayed_in_gehennom(&mut self, alignment: Alignment, events: &mut Vec<GameEvent>) {
        let god = self.align_gname(Some(alignment));
        say(events, &Messages::no_help_in_gehennom(&god, self.locale));
        // haltingly aligned is least likely to anger
        if self.surely_angry_below() || self.rnl(self.alignment_record as u32) != 0 {
            self.angrygods(self.hero_alignment(), events);
        }
    }

    // C: part of `prayer_done` (pray.c)
    fn prayed_too_soon(&mut self, events: &mut Vec<GameEvent>) {
        self.gods.ublesscnt += self.rnz(250);
        self.change_luck(-3);
        self.gods_upset(self.hero_alignment(), events);
    }

    /// Praying while polymorphed into an undead creature while non-chaotic.
    // C: part of `prayer_done` (pray.c)
    fn pray_as_undead(&mut self, god: Alignment, events: &mut Vec<GameEvent>) {
        let words = match god {
            Alignment::Lawful => PrayerLine::VileCreature,
            _ => PrayerLine::WalkNoMore,
        };
        self.godvoice(god, Some(words.text(self.locale)), events);
        self.pray_say(PrayerLine::FallingApart, events);
        // Gods have mastery over unchanging
        self.rehumanize(events);
        // no Half_physical_damage adjustment here
        let dmg = self.rnd(20) as i32;
        self.losehp(dmg, Killer::an(UNDEAD_TURNING), events);
        self.exercise(Attr::Con, false, events);
    }

    /// C `pray_revive()`: a dead pet on the altar lives again.
    // C: pray.c pray_revive
    fn pray_revive(&mut self, events: &mut Vec<GameEvent>) -> Option<ActorId> {
        let here = self.hero_coord();
        let was_pet = |o: &ItemId| {
            let traits = self.arena.items[*o].saved_monster_traits.as_ref();
            matches!(self.otyp(*o), Some(K::CORPSE | K::STATUE))
                && traits.is_some_and(|t| t.actor.tameness != 0 && !t.actor.mon.isminion)
        };
        let otmp = self.arena.items_at_floor(here).into_iter().find(was_pet)?;
        match self.otyp(otmp) {
            Some(K::CORPSE) => self.revive(otmp, true, events),
            _ => self.animate_statue(otmp, here, Animate::Spell, events).ok(),
        }
    }

    /// C `water_prayer(bless_water)`: the water on the altar turns holy or
    /// unholy; says whether there was any.
    // not modelled: hcolor's random color of a hallucination (display RNG, M8)
    // C: pray.c water_prayer
    pub(super) fn water_prayer(&mut self, bless: bool, events: &mut Vec<GameEvent>) -> bool {
        let bc_known = !(self.blind() || self.hallucination());
        let holy = if bless { Buc::Blessed } else { Buc::Cursed };
        let (mut changed, mut other) = (0, false);
        for otmp in self.arena.items_at_floor(self.hero_coord()) {
            let water = self.otyp(otmp) == Some(K::POT_WATER);
            let item = &mut self.arena.items[otmp];
            if water && item.buc != holy {
                item.buc = holy;
                item.obj.bknown = bc_known;
                changed += item.quantity;
            } else if item.class == ItemClass::Potion {
                other = true;
            }
        }
        if !self.blind() && changed > 0 {
            let water = AltarWater {
                changed,
                other,
                bless,
            };
            say(events, &Messages::altar_water_glows(water, self.locale));
        }
        changed > 0
    }
}
