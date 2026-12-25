//! The hero's standing with the gods: C `struct you`'s fields and the
//! globals of a prayer, with C's names.

use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_i18n::{Messages, OfferLine};
use nethacked_types::Alignment;
use serde::{Deserialize, Serialize};

use crate::events::GameEvent;
use crate::mon_types::MmFlags;
use crate::world::{say, SimulationWorld};

/// C `u.ualignbase[]`'s indexes.
// C: you.h:457
pub const A_CURRENT: usize = 0;
pub const A_ORIGINAL: usize = 1;

/// What the gods hold about the hero.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeroGods {
    /// C `u.ugangr`: how angry the gods are.
    // C: you.h:482
    pub ugangr: i32,
    /// C `u.ugifts`: artifacts bestowed.
    // C: you.h:483
    pub ugifts: i32,
    /// C `u.ublesscnt`: turns before a prayer is safe.
    // C: you.h:484
    pub ublesscnt: i32,
    /// C `u.uinvulnerable`: nothing touches her while she prays.
    // C: you.h:435
    pub uinvulnerable: bool,
    /// C `u.ualign.abuse`: the sum of the alignment she has lost.
    // C: align.h:13
    pub ualign_abuse: u32,
    /// C `u.ualignbase[CONVERT]`: the current and the original alignment.
    // C: you.h:459
    pub ualignbase: [Alignment; 2],
    /// C `u.moreluck`: the luck bonus of a carried luck stone.
    // C: you.h:460
    pub moreluck: i32,
    /// C `gp.p_trouble`: the trouble a prayer was heard in.
    // C: decl.h:795
    pub p_trouble: i32,
    /// C `gp.p_type`: (-1) really naughty to 3 really good.
    // C: decl.h:796
    pub p_type: i32,
    /// C `gp.p_aligntyp`: the god prayed to.
    // C: decl.h:794
    pub p_aligntyp: Alignment,
}

impl Default for HeroGods {
    /// C `u_init_misc`: no prayers just yet.
    // C: u_init.c:1005
    fn default() -> Self {
        Self {
            ugangr: 0,
            ugifts: 0,
            ublesscnt: 300,
            uinvulnerable: false,
            ualign_abuse: 0,
            ualignbase: [Alignment::Neutral; 2],
            moreluck: 0,
            p_trouble: 0,
            p_type: 0,
            p_aligntyp: Alignment::Neutral,
        }
    }
}

impl HeroGods {
    /// The gods of a new hero of alignment `align`.
    // C: u_init.c:1005 u_init_misc
    pub(crate) fn aligned(align: Alignment) -> Self {
        Self {
            ualignbase: [align; 2],
            ..Self::default()
        }
    }
}

/// Why her alignment changes (C `A_CG_*`).
// C: hack.h
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AlignChange {
    Convert,
    HelmOn,
    HelmOff,
}

impl SimulationWorld {
    /// C `Luck`: `u.uluck` and `u.moreluck`.
    // C: you.h:464
    pub(crate) fn luck(&self) -> i32 {
        self.player_luck + self.gods.moreluck
    }

    /// C `uchangealign(newalign, reason)`: her alignment changes, for good at an altar or while
    /// she wears a helm of opposite alignment.
    // not modelled: the livelog (M8)
    // C: attrib.c uchangealign
    pub(crate) fn uchangealign(
        &mut self,
        newalign: Alignment,
        reason: AlignChange,
        events: &mut Vec<GameEvent>,
    ) {
        let old = self.hero_alignment();
        self.divine_protection = 0; // lose divine protection
        if reason == AlignChange::Convert {
            self.gods.ualignbase[A_CURRENT] = newalign;
        }
        // a worn helm of opposite alignment blocks a conversion's change
        let helm = self.otyp(self.worn.uarmh) == Some(K::HELM_OF_OPPOSITE_ALIGNMENT);
        if reason != AlignChange::Convert || !helm {
            if let Some(hero) = self.arena.actors.get_mut(self.player_id) {
                hero.alignment = newalign;
            }
        }
        let new = self.hero_alignment();
        let (halluc, loc) = (self.hallucination(), self.locale);
        match reason {
            AlignChange::Convert => {
                let line = match new != old {
                    true => OfferLine::SuddenNewDirection,
                    false => OfferLine::NewDirection,
                };
                say(events, line.text(loc));
            }
            AlignChange::HelmOn => {
                self.adjalign_now(-7); // for abuse -- record will be cleared shortly
                say(events, Messages::helm_mind(true, halluc, loc));
                let xtime = self.rn1(2, 3) as u32;
                self.make_confused(xtime, false, events);
                if self.is_astral_level() {
                    self.summon_furies(None, events);
                } else if self.rn2(50) < self.gods.ualign_abuse {
                    self.summon_furies(Some(1), events);
                }
            }
            AlignChange::HelmOff => say(events, Messages::helm_mind(false, halluc, loc)),
        }
        if new != old {
            self.alignment_record = 0; // slate is wiped clean
            self.retouch_equipment(0, events);
        }
    }

    /// C `summon_furies(limit)`: `limit` of them come, or with `None` as many
    /// as there are.
    // C: makemon.c summon_furies
    fn summon_furies(&mut self, limit: Option<u32>, events: &mut Vec<GameEvent>) {
        let Some(erinys) = self.species_index(M::ERINYS) else {
            return;
        };
        let flags = MmFlags::ADJACENTOK | MmFlags::NOWAIT;
        let mut made = 0;
        while !self.is_gone(erinys) && limit.is_none_or(|limit| made < limit) {
            self.makemon(Some(erinys), Some(self.hero_coord()), flags, events);
            made += 1;
        }
    }
}
