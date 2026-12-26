//! What `;` says of a square with a creature (C pager.c `look_at_monster`,
//! `mhidden_description` and the monster branches of `lookat`): its name and
//! state, and how the hero perceives it.

use nethacked_arena::{ActorId, MApType};
use nethacked_data::mondata::{ceiling_hider, digests, hides_under, is_hider};
use nethacked_dungeon::Posed;
use nethacked_i18n::monnam::look::{Attitude, Held, Hidden, MonsterLook, SeenBy, Still};
use nethacked_i18n::monnam::{distant_monnam, mon_nam, Article};
use nethacked_i18n::{an, objnam, Messages};
use nethacked_types::{Alignment, Coord, Locale, TrapType};

use crate::makemon::STRAT_WAITMASK;
use crate::mdeath::sticks;
use crate::memory::trapname;
use crate::mturn::swap::tame;
use crate::sight::{
    MONSEEN_DETECT, MONSEEN_INFRAVIS, MONSEEN_NORMAL, MONSEEN_SEEINVIS, MONSEEN_TELEPAT,
    MONSEEN_WARNMON, MONSEEN_XRAYVIS,
};
use crate::uhitm::Shown;
use crate::world::SimulationWorld;

/// C `AM_CHAOTIC`, `AM_NEUTRAL`, `AM_LAWFUL`, `AM_MASK` and `AM_SANCTUM`
/// (align.h): the bits of an altar's mask.
pub(crate) const AM_CHAOTIC: i32 = 0x01;
pub(crate) const AM_NEUTRAL: i32 = 0x02;
pub(crate) const AM_LAWFUL: i32 = 0x04;
pub(crate) const AM_MASK: i32 = 0x07;
const AM_SANCTUM: i32 = 0x10;

impl SimulationWorld {
    /// What a mimic poses as on the map: the disguise and its C index (a map
    /// symbol, an `otyp`, a species). `None` where the map draws the monster
    /// itself, also for a mimic she senses, or what lies at its square, as
    /// for a mimic she does not see (C `PHYSICALLY_SEEN`).
    // C: display.c display_monster (`sensed`), display.h glyph_at
    pub fn disguise_shown(&self, mon: ActorId) -> Option<(MApType, u32)> {
        let m = &self.arena.actors[mon];
        let look = m.mon.mappearance;
        match self.glyph_at(m.coord) {
            // its own pose, not one that another mimic left there
            Shown::Posed(Posed::Furniture(sym)) => (m.mon.m_ap_type == MApType::Furniture
                && sym == look)
                .then_some((MApType::Furniture, look)),
            Shown::Posed(Posed::Object { otyp, .. }) => (m.mon.m_ap_type == MApType::Object
                && otyp == look)
                .then_some((MApType::Object, look)),
            Shown::Monster(Some(_)) => Some((MApType::Monster, look)),
            _ => None,
        }
    }

    /// The god of the altar a mimic poses as, and whether it is a high altar:
    /// C `Amask2align(altarmask_at(x, y) & AM_MASK)` and `AM_SANCTUM`, of
    /// the mimic's `MCORPSENM`; unaligned without one.
    // C: pray.c altarmask_at; align.h Amask2align
    pub fn mimic_altar(&self, mon: ActorId) -> (Alignment, bool) {
        let amsk = self.arena.actors[mon].mon.mcorpsenm.unwrap_or(0);
        let align = match amsk & AM_MASK {
            AM_CHAOTIC => Alignment::Chaotic,
            AM_NEUTRAL => Alignment::Neutral,
            AM_LAWFUL => Alignment::Lawful,
            // not modelled: a mask of two gods, which set_mimic_sym never makes
            _ => Alignment::Unaligned,
        };
        (align, amsk & AM_SANCTUM != 0)
    }

    /// C `lookat(x, y, buf, monbuf)` of a square that shows a creature other
    /// than the hero: what `;` says of it, and how she perceives it ("" by
    /// sight alone). `None` for any other square, which the caller names.
    // not modelled: `rndmonnam`, a statue that a hallucinating hero takes
    // for a monster (M8)
    // C: part of `lookat` (pager.c)
    pub fn lookat_creature(&mut self, at: Coord) -> Option<(String, String)> {
        if at == self.hero_coord() && self.canspotself() {
            return None; // C self_lookat
        }
        let loc = self.locale;
        if self.plight.uswallow {
            let engulfer = self.plight.ustuck?;
            let who = mon_nam(&self.monster_view(engulfer), loc);
            return Some((Messages::interior_of(&who, loc), String::new()));
        }
        let text = match self.glyph_at(at) {
            Shown::Monster(_) => match self.m_at(at) {
                Some(mon) => return Some(self.look_at_monster(mon, at)),
                None => String::new(),
            },
            Shown::Warning => {
                let mon = self.m_at(at);
                let level = mon.map_or(0, |mon| self.warning_of(&self.arena.actors[mon]));
                Messages::warning_explain(level, loc).into()
            }
            Shown::Invisible => Messages::unseen_creature_mark(loc).into(),
            _ => return None,
        };
        Some((text, String::new()))
    }

    /// C `look_at_monster(buf, monbuf, mtmp, x, y)`: what `;` says of `mon`
    /// at `at`, and how the hero perceives it ("" by sight alone). She
    /// learns the trap that holds a monster she sees.
    // not modelled: `coyotename`, a coyote's mock Latin name (C `coynames`,
    // not extracted); `iflags.save_uswallow` (M8)
    // C: pager.c look_at_monster
    pub fn look_at_monster(&mut self, mon: ActorId, at: Coord) -> (String, String) {
        let accurate = !self.hallucination();
        let loc = self.locale;
        let m = &self.arena.actors[mon];
        let attitude = match (accurate, tame(m), m.is_peaceful) {
            (true, true, _) => Attitude::Tame,
            (true, false, true) => Attitude::Peaceful,
            _ => Attitude::Neither,
        };
        let still = if m.mon.mfrozen != 0 {
            Some(Still::CantMove)
        } else if m.mon.msleeping {
            Some(Still::Asleep)
        } else {
            (m.mon.mstrategy & STRAT_WAITMASK != 0).then_some(Still::Meditating)
        };
        let look = MonsterLook {
            tail: (m.coord != at).then_some(m.mon.isshk && accurate),
            attitude,
            name: distant_monnam(&self.monster_view(mon), Article::None, loc),
            held: self.held(mon),
            still,
            leashed: m.mon.mleashed,
            in_cloud: self.cloud_at(m.coord),
            trapped_in: self.trapped_in(mon),
            hidden: self.mhidden_description(mon),
        };
        let seen = Messages::seen_by(&self.how_seen(mon), loc);
        (Messages::look_at_monster(&look, loc), seen)
    }

    /// Who holds whom, when `mon` is C's `u.ustuck`.
    // C: part of `look_at_monster` (pager.c)
    fn held(&self, mon: ActorId) -> Option<Held> {
        if self.plight.ustuck != Some(mon) {
            return None;
        }
        let def = self.ruleset.monster_for_actor(&self.arena.actors[mon]);
        let sticky = self.hero.upolyd() && self.youmonst_data().is_some_and(sticks);
        Some(match self.plight.uswallow {
            true if def.is_some_and(digests) => Held::Swallowing,
            true => Held::Engulfing,
            false if sticky => Held::BeingHeld,
            false => Held::HoldingYou,
        })
    }

    /// The trap that holds `mon` where the hero sees it, which she now knows
    /// (C `t->tseen = 1`).
    // C: part of `look_at_monster` (pager.c)
    fn trapped_in(&mut self, mon: ActorId) -> Option<&'static str> {
        let m = &self.arena.actors[mon];
        let at = m.coord;
        if !m.mon.mtrapped || !self.cansee(at) {
            return None;
        }
        let tt = self.trap_at(at)?;
        // C is_pit: PIT or SPIKED_PIT
        let holds = [
            TrapType::BearTrap,
            TrapType::Pit,
            TrapType::SpikedPit,
            TrapType::Web,
        ];
        if !holds.contains(&tt) {
            return None;
        }
        let trap = self.level.traps.get_mut(&at);
        if let Some(trap) = trap.filter(|t| !t.tseen) {
            trap.tseen = true;
        }
        // not modelled: a hallucinated trap name (`halu_trapnames`, M8)
        Some(trapname(tt))
    }

    /// C `mhidden_description(mon, MHID_PREFIX | MHID_ARTICLE | MHID_REGION)`
    /// of a monster the hero sees as itself: what it plays or where it hides.
    /// Its cloud is `MonsterLook::in_cloud`.
    // not modelled: "something" for an object mimic on a square not remembered as an
    // object: the memory keeps no mimic's object (display, M8)
    // C: pager.c mhidden_description
    pub(crate) fn mhidden_description(&mut self, mon: ActorId) -> Option<Hidden> {
        let m = &self.arena.actors[mon];
        let at = m.coord;
        match m.mon.m_ap_type {
            MApType::Furniture | MApType::Object => {
                return Some(Hidden::Mimicking(self.disguise(mon)))
            }
            // C prints its species only with MHID_ALTMON
            MApType::Monster => return None,
            MApType::Nothing if !m.mon.mundetected => return None,
            MApType::Nothing => {}
        }
        let def = self.ruleset.monster_for_actor(m);
        Some(match def {
            Some(d) if hides_under(d) => Hidden::Under(self.remembered_object_name(at)),
            Some(d) if is_hider(d) => Hidden::On((!ceiling_hider(d)).then(|| self.surface(at))),
            Some(d) if d.glyph == ';' && self.is_pool(at) => Hidden::MurkyWater, // S_EEL
            _ => Hidden::Hiding,
        })
    }

    /// The simple name of the object the hero remembers at `at`, made for
    /// the name when it is not there, with "a" for one.
    // C: part of `mhidden_description` (pager.c), objfrommap
    fn remembered_object_name(&mut self, at: Coord) -> Option<String> {
        let glyph = self.remembered_object(at)?;
        let obj = self.object_from_map(glyph, at);
        let name = objnam::simpleonames(&obj.view, self.locale);
        Some(match (self.locale, obj.view.quan) {
            (Locale::En, 1) => an(&name),
            _ => name,
        })
    }

    /// C `look_at_monster`'s `monbuf`: the ways the hero perceives `mon`,
    /// none when by normal vision alone (pager.c:485-552).
    // C: part of `look_at_monster` (pager.c)
    fn how_seen(&self, mon: ActorId) -> Vec<SeenBy> {
        let mut how = self.howmonseen(&self.arena.actors[mon]);
        if how == 0 || how == MONSEEN_NORMAL {
            return Vec::new();
        }
        let ways = [
            (MONSEEN_NORMAL, SeenBy::Normal),
            (MONSEEN_SEEINVIS, SeenBy::SeeInvisible),
            (MONSEEN_INFRAVIS, SeenBy::Infravision),
            (MONSEEN_TELEPAT, SeenBy::Telepathy),
            (MONSEEN_XRAYVIS, SeenBy::Astral),
            (MONSEEN_DETECT, SeenBy::Detection),
        ];
        let mut seen = Vec::new();
        for (bit, way) in ways {
            if how & bit != 0 {
                seen.push(way);
                how &= !bit;
            }
        }
        if how & MONSEEN_WARNMON != 0 {
            seen.push(match self.hallucination() {
                true => SeenBy::Paranoid,
                false => SeenBy::WarnedOf(self.warned_of_whom(mon)),
            });
            how &= !MONSEEN_WARNMON;
        }
        if how != 0 {
            seen.push(SeenBy::Unknown(how)); // C impossible()
        }
        seen
    }

    /// The kind of monsters that she is warned of when she senses `mon`.
    // C: part of `look_at_monster` (pager.c)
    fn warned_of_whom(&self, mon: ActorId) -> String {
        use nethacked_data::mflags::{M2_DEMON, M2_ELF, M2_HUMAN, M2_ORC};
        let of = self.mdat(mon).map_or(0, |d| d.flags2 & self.warned_kinds());
        let kinds = [
            (M2_HUMAN, "human"),
            (M2_ELF, "elf"),
            (M2_ORC, "orc"),
            (M2_DEMON, "demon"),
        ];
        let kind = kinds.into_iter().find(|(m2, _)| of & m2 != 0);
        kind.map_or_else(|| self.monster_view(mon).name, |(_, who)| who.to_string())
    }
}
