//! Nasties, the Wizard's double and the wake-up call (C wizard.c
//! `pick_nasty`, `nasty`, `clonewiz`, `has_aggravatables`, `aggravate`).
#![allow(clippy::ptr_arg)] // the seams keep C's `events` vector for their callers

use nethacked_arena::{ActorId, MApType};
use nethacked_data::monster_tables::NASTIES;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, WIZAPP};
use nethacked_types::{AttackType, BranchId, Coord};

use crate::events::GameEvent;
use crate::makemon::{STRAT_APPEARMSG, STRAT_WAITFORU};
use crate::mgear::species::attacktype;
use crate::mkobj::species::{big_to_little, Mndx};
use crate::mon_types::MmFlags;
use crate::world::SimulationWorld;

/// C `MAXNASTIES`: more than this can be created.
const MAXNASTIES: i32 = 10;

/// C `S_DEMON` and `S_ANGEL`, the classes that do not summon each other.
const S_DEMON: char = '&';
const S_ANGEL: char = 'A';

/// What `nasty` keeps across its loops: the summoner's class, the
/// difficulty cap and alignment sign, where they appear, and the count.
struct Summoning {
    summoner: Option<ActorId>,
    mmflags: MmFlags,
    s_cls: Option<char>,
    difcap: u32,
    castalign: i32,
    bypos: Coord,
    count: i32,
}

impl Summoning {
    /// C: a demon does not bring an angel, nor an angel a demon.
    fn mixes(&self, m_cls: char) -> bool {
        (self.s_cls == Some(S_DEMON) && m_cls == S_ANGEL)
            || (self.s_cls == Some(S_ANGEL) && m_cls == S_DEMON)
    }
}

impl SimulationWorld {
    /// C `pick_nasty(difcap)`: a species of `nasties[]` by `ROLL_FROM`, rolled
    /// again on the Rogue level for one whose letter is not a capital. One
    /// that is genocided, at or above a non-zero `difcap` or out of place in
    /// or out of Gehennom gives way to what it grew up from (`big_to_little`),
    /// unless that one is genocided too or a juvenile.
    // C: wizard.c pick_nasty
    pub(crate) fn pick_nasty(&mut self, difcap: u32) -> Option<Mndx> {
        let mut res = self.roll_nasty()?;
        let rogue = self.current_branch == BranchId::RogueLevel;
        if rogue && !self.ruleset.monsters[res].glyph.is_ascii_uppercase() {
            res = self.roll_nasty()?;
        }
        let d = &self.ruleset.monsters[res];
        let out_of_place = if self.inhell() { "nohell" } else { "hell" };
        let mut alt = res;
        if self.is_genod(res)
            || (difcap > 0 && d.difficulty >= difcap)
            || d.gen_flags.iter().any(|f| f == out_of_place)
        {
            let little = d.id.map(big_to_little);
            alt = little.and_then(|m| self.species_index(m)).unwrap_or(res);
        }
        if alt != res && !self.is_genod(alt) {
            let mnam = self.ruleset.monsters[alt].name.as_str();
            let lastspace = mnam.rfind(' ').map(|i| &mnam[i..]);
            // only non-juveniles can become alternate choice
            let juvenile = matches!(lastspace, Some(" hatchling" | " pup" | " cub"));
            if !mnam.starts_with("baby ") && !juvenile {
                res = alt;
            }
        }
        Some(res)
    }

    /// C `ROLL_FROM(nasties)`.
    fn roll_nasty(&mut self) -> Option<Mndx> {
        let n = self.rn2(NASTIES.len() as u32) as usize;
        self.species_index(NASTIES[n])
    }

    /// C `nasty(summoner)`: nasties around the hero, or around where the
    /// summoner thinks she is; how many came, by the census.
    // C: wizard.c nasty
    pub fn nasty(&mut self, summoner: Option<ActorId>, events: &mut Vec<GameEvent>) -> i32 {
        // when a monster casts the "summon nasties" spell, it gives feedback;
        // when random post-Wizard harassment casts that, we give feedback
        let mmflags = if summoner.is_some() {
            MmFlags::NOMSG
        } else {
            MmFlags::NONE
        };
        // some candidates may be created in groups, so simple count
        // of non-null makemon() return is inadequate
        let census = self.monster_census(false);
        let count = if self.rn2(10) == 0 && self.inhell() {
            // this might summon a demon prince or lord
            self.msummon(None, events) // summons like WoY
        } else {
            let sdat = summoner.and_then(|s| self.mdat(s));
            let mut s = Summoning {
                summoner,
                mmflags,
                s_cls: sdat.map(|d| d.glyph),
                difcap: sdat.map_or(0, |d| d.difficulty), // spellcasters
                castalign: sdat.map_or(0, |d| i32::from(d.maligntyp.signum())),
                bypos: self.hero_coord(),
                count: 0,
            };
            let ulevel = self.hero_level();
            let tmp = if ulevel > 3 { ulevel / 3 } else { 1 };
            let mut i = self.rnd(tmp);
            while i > 0 && s.count < MAXNASTIES {
                for _ in 0..20 {
                    if self.one_nasty(&mut s, events) {
                        break;
                    }
                }
                i -= 1;
            }
            s.count
        };
        if count != 0 {
            self.monster_census(false) - census
        } else {
            count
        }
    }

    /// One pass of `nasty`'s inner loop; true breaks it.
    // C: wizard.c nasty
    fn one_nasty(&mut self, s: &mut Summoning, events: &mut Vec<GameEvent>) -> bool {
        // Don't create more spellcasters of the monster's level or
        // higher--avoids chain summoners filling up the level.
        let mut picked = None;
        for _ in 0..10 {
            let Some(pm) = self.pick_nasty(s.difcap) else {
                continue;
            };
            let d = &self.ruleset.monsters[pm];
            let caster =
                s.difcap > 0 && d.difficulty >= s.difcap && attacktype(d, AttackType::Magic);
            if !(caster || s.mixes(d.glyph)) {
                picked = Some(pm);
                break;
            }
        }
        let Some(makeindex) = picked else {
            return false; // goto nextj
        };
        // do this after picking the monster to place
        if let Some(summoner) = s.summoner {
            let m = &self.arena.actors[summoner].mon;
            let near = Coord::new(m.mux.max(0) as usize, m.muy.max(0) as usize);
            let def = self.ruleset.monsters[makeindex].clone();
            match near.and_then(|c| self.enexto(c, &def)) {
                Some(c) => s.bypos = c,
                None => return false,
            }
        }
        let Some(mtmp) = self.nasty_or_substitute(s, makeindex, events) else {
            return false;
        };
        self.nasty_made(s, mtmp)
    }

    /// C `nasty`: the chosen one, or a random substitute for one that is
    /// genocided, unmade when it is a spellcaster or of the wrong side.
    // C: wizard.c nasty
    fn nasty_or_substitute(
        &mut self,
        s: &Summoning,
        makeindex: Mndx,
        events: &mut Vec<GameEvent>,
    ) -> Option<ActorId> {
        // this honors genocide but overrides extinction; it ignores
        // inside-hell-only (G_HELL) & outside-hell-only (G_NOHELL)
        if let Some(mtmp) = self.makemon(Some(makeindex), Some(s.bypos), s.mmflags, events) {
            let m = &mut self.arena.actors[mtmp];
            m.mon.msleeping = false;
            (m.is_peaceful, m.is_tame, m.tameness) = (false, false, 0);
            self.set_malign(mtmp);
            return Some(mtmp);
        }
        // random monster to substitute for geno'd selection;
        // unlike direct choice, not forced to be hostile [why?];
        // limit spellcasters to inhibit chain summoning
        let mtmp = self.makemon(None, Some(s.bypos), s.mmflags, events)?;
        let d = self.mdat(mtmp)?.clone();
        let endgame = self.current_branch == BranchId::ElementalPlanes;
        // always capping for substitutes made wanton genocide become too
        // strong in the endgame
        let capped = s.difcap > 0
            && d.difficulty >= s.difcap
            && self.rn2(if endgame { 3 } else { 7 }) != 0 // usually
            && attacktype(&d, AttackType::Magic);
        if capped || s.mixes(d.glyph) {
            self.unmakemon(mtmp, MmFlags::NONE, events); // Null
            return None;
        }
        Some(mtmp)
    }

    /// C `nasty`, `if (mtmp)`: an arch-lich or an Archon caps the rest; its
    /// first spell waits; true when the count or its alignment stops the
    /// inner loop.
    // C: wizard.c nasty
    fn nasty_made(&mut self, s: &mut Summoning, mtmp: ActorId) -> bool {
        let id = self.mdat(mtmp).and_then(|d| d.id);
        if matches!(id, Some(M::ARCH_LICH | M::ARCHON)) {
            let diff = |w: &Self, pm: M| w.ruleset.monster_by_id(pm).map_or(0, |d| d.difficulty);
            let tmp = diff(self, M::ARCHON).min(diff(self, M::ARCH_LICH));
            if s.difcap == 0 || s.difcap > tmp {
                s.difcap = tmp; // rest must be lower difficulty
            }
        }
        // delay first use of spell or breath attack
        self.arena.actors[mtmp].mspec_used = self.rnd(4) as u8;
        let maligntyp = self.mdat(mtmp).map_or(0, |d| i32::from(d.maligntyp));
        s.count += 1;
        s.count >= MAXNASTIES || maligntyp == 0 || maligntyp.signum() == s.castalign
    }

    /// C `clonewiz()`: "Double Trouble"; a second Wizard next to the hero,
    /// with a fake Amulet half the time she has none, in disguise.
    // C: wizard.c clonewiz
    pub fn clonewiz(&mut self, events: &mut Vec<GameEvent>) {
        let wiz = self.species_index(M::WIZARD_OF_YENDOR);
        let at = self.hero_coord();
        let Some(mtmp2) = self.makemon(wiz, Some(at), MmFlags::NOWAIT, events) else {
            return;
        };
        let m = &mut self.arena.actors[mtmp2];
        m.mon.msleeping = false;
        (m.is_tame, m.tameness, m.is_peaceful) = (false, 0, false);
        if !self.hero_has_amulet() && self.rn2(2) != 0 {
            // give clone a fake
            let fake = self.mksobj(K::FAKE_AMULET_OF_YENDOR, true, false);
            self.add_to_minv(mtmp2, fake, events);
        }
        if !self.protection_from_shape_changers() {
            let pm = WIZAPP[self.rn2(WIZAPP.len() as u32) as usize];
            let m = &mut self.arena.actors[mtmp2].mon;
            m.pose(MApType::Monster, u32::from(pm.0));
        }
        self.shows_up(mtmp2); // newsym
    }

    /// C `has_aggravatables(mon)`: some monster of the level waits for the
    /// hero or cannot move.
    // C: wizard.c has_aggravatables
    pub fn has_aggravatables(&mut self, mon: ActorId) -> bool {
        // the inside and the outside of the Wizard's Tower do not hear each other
        let in_w_tower = self.in_w_tower_at(self.arena.actors[mon].coord);
        if in_w_tower != self.in_w_tower_at(self.hero_coord()) {
            return false;
        }
        self.fmon().into_iter().any(|mtmp| {
            let m = &self.arena.actors[mtmp];
            m.hp > 0
                && in_w_tower == self.in_w_tower_at(m.coord)
                && (m.mon.mstrategy & STRAT_WAITFORU != 0 || m.mon.msleeping || !m.mon.mcanmove)
        })
    }

    /// C `aggravate()`: every monster of the level wakes and stops waiting,
    /// and a paralysed one moves again by `rn2(5)`.
    // C: wizard.c aggravate
    pub fn aggravate(&mut self, _events: &mut Vec<GameEvent>) {
        let in_w_tower = self.in_w_tower_at(self.hero_coord());
        for mon in self.fmon() {
            let m = &self.arena.actors[mon];
            if m.hp == 0 || in_w_tower != self.in_w_tower_at(m.coord) {
                continue;
            }
            let m = &mut self.arena.actors[mon].mon;
            m.mstrategy &= !(STRAT_WAITFORU | STRAT_APPEARMSG);
            m.msleeping = false;
            if !m.mcanmove && self.rn2(5) == 0 {
                let m = &mut self.arena.actors[mon].mon;
                (m.mfrozen, m.mcanmove) = (0, true);
            }
        }
    }
}
