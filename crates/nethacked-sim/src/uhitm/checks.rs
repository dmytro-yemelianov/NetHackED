//! What the hero finds when she attacks (C `uhitm.c` `attack_checks`), and
//! the 'I' that marks a monster she felt and does not see (C `display.c`
//! `map_invisible`, `unmap_invisible`, `unmap_object`).
// not modelled: the steed; a hero who hides or is polymorphed (M7). The
// displaced image is the monsters' (mhitu.c `wildmiss`, mhitu/miss.rs).

use nethacked_arena::{ActorId, ItemId, MApType};
use nethacked_data::mondata::hides_under;
use nethacked_dungeon::Posed;
use nethacked_i18n::{monnam, Locale, Messages};
use nethacked_types::{Coord, DamageType};

use crate::events::GameEvent;
use crate::makemon::STRAT_WAITMASK;
use crate::memory::posed_as;
use crate::monmove::resist::dmgtype;
use crate::mturn::swap::tame;
use crate::question::{AttackQuestion, PendingQuestion};
use crate::world::{say, SimulationWorld};

/// What the map shows at a square (C `glyph_at`), as far as the hero's
/// attacks and searches ask.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shown {
    /// A monster: the C index of the one a mimic plays, `None` for itself.
    Monster(Option<u32>),
    /// The digit of a monster she is warned of.
    Warning,
    /// The 'I' of a monster she felt (C `GLYPH_INVISIBLE`).
    Invisible,
    /// An object on the floor.
    Object(ItemId),
    /// The furniture or the object a mimic plays, or played where she remembers it.
    Posed(Posed),
    /// A map symbol (C `cmap::S_*`): terrain, a trap.
    Cmap(usize),
    /// A square she has never seen.
    Unexplored,
}

impl SimulationWorld {
    /// What the map shows at `at` now: a monster she spots (a mimic as what
    /// it plays), the digit of one she is warned of, else what she remembers.
    // C: display.h glyph_at; display.c newsym, display_monster
    pub(crate) fn glyph_at(&self, at: Coord) -> Shown {
        if let Some(mon) = self.m_at(at).filter(|&m| self.arena.actors[m].coord != at) {
            if self.wseg_shown(mon, at) {
                return Shown::Monster(None); // a long worm's tail
            }
        } else if let Some(mon) = self.m_at(at) {
            let m = &self.arena.actors[mon];
            if self.canspotmon(m) {
                let sensed = self.protection_from_shape_changers() || self.sensemon(m);
                return match m.mon.m_ap_type {
                    MApType::Nothing => Shown::Monster(None),
                    _ if sensed => Shown::Monster(None),
                    MApType::Monster => Shown::Monster(Some(m.mon.mappearance)),
                    _ => posed_as(&m.mon).map_or(Shown::Monster(None), Shown::Posed),
                };
            }
            if self.mon_warning(m) {
                return Shown::Warning;
            }
        }
        if self.level.remembered_unseen.contains(&at) {
            return Shown::Invisible;
        }
        let Some(glyph) = self.remembered_glyph(at) else {
            return Shown::Unexplored;
        };
        if let Some(posed) = self.remembered_pose(at) {
            return Shown::Posed(posed);
        }
        let is_shown = |id: &ItemId| self.map_glyph_of(*id).0 == glyph;
        if let Some(id) = self.arena.items_at_floor(at).into_iter().find(is_shown) {
            return Shown::Object(id);
        }
        match self.trap_glyph(at) == Some(glyph) {
            true => Shown::Cmap(self.seen_trap_sym(at).unwrap_or_default()),
            false => Shown::Cmap(self.terrain_sym(at)),
        }
    }

    /// Whether the map shows the segment of `worm`'s tail at `at`: in sight
    /// when the worm is not invisible to her, out of sight when she senses
    /// it; never by warning.
    // C: display.c newsym
    fn wseg_shown(&self, worm: ActorId, at: Coord) -> bool {
        let m = &self.arena.actors[worm];
        if at == self.hero_coord() {
            return false;
        }
        match self.cansee(at) {
            true => self.mon_visible(m),
            false => self.sensemon(m),
        }
    }

    /// C `attack_checks(mtmp, wep)`: whether the hero's attack on `mtmp` stops
    /// before a blow, because she finds what she did not know was there or
    /// is asked first about a peaceful one. `forcefight` is C's
    /// `context.forcefight` (the `F` command). `flags.confirm` is on, C's
    /// default. A kick, which has no `wep`, calls it too; a polearm is not
    /// modelled.
    // C: uhitm.c attack_checks
    pub fn attack_checks(
        &mut self,
        mtmp: ActorId,
        wep: Option<ItemId>,
        forcefight: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        // if you're close enough to attack, alert any waiting monster
        self.arena.actors[mtmp].mon.mstrategy &= !STRAT_WAITMASK;
        if self.engulfing_u(mtmp) || forcefight {
            return false; // `F`: the caller maps the 'I' after the blow
        }
        // the cases which change what the map shows return without reading it
        let at = self.attack.bhitpos.unwrap_or(self.arena.actors[mtmp].coord);
        let glyph = self.glyph_at(at);
        let marked = matches!(glyph, Shown::Warning | Shown::Invisible);
        let m = &self.arena.actors[mtmp];
        let under = !self.blind() && m.mon.mundetected && self.mdat(mtmp).is_some_and(hides_under);
        if !self.canspotmon(m) && !marked && !under {
            self.felt_unseen(mtmp, events);
            return true;
        }
        let m = &self.arena.actors[mtmp];
        let shape_seen = self.protection_from_shape_changers() || self.sensemon(m);
        if m.mon.m_ap_type != MApType::Nothing && !shape_seen && glyph != Shown::Warning {
            // a mimic where she remembers an unseen monster: she attacks it
            if glyph == Shown::Invisible {
                self.seemimic(mtmp, events);
                return false;
            }
            self.stumble_onto_mimic(mtmp, events);
            return true;
        }
        if let Some(stop) = self.find_hider(mtmp, glyph, events) {
            return stop;
        }
        // she senses the monster of the cases above: it wakes
        let m = &self.arena.actors[mtmp];
        if (m.mon.mundetected || m.mon.m_ap_type != MApType::Nothing) && self.sensemon(m) {
            self.arena.actors[mtmp].mon.mundetected = false;
            self.wakeup(mtmp, true, events);
        }
        !self.wants_blood(mtmp, wep, forcefight) && self.confirm_attack(mtmp)
    }

    /// The hero bumps into a monster she does not spot: she marks it with an
    /// 'I', an invisible mimic may hold her as a seen one does, and it wakes
    /// as from an attack (which on Elbereth costs alignment and the
    /// engraving), its disguise gone.
    // C: uhitm.c attack_checks
    fn felt_unseen(&mut self, mtmp: ActorId, events: &mut Vec<GameEvent>) {
        say(events, Messages::wait_unseen_there(self.locale));
        self.map_invisible(self.arena.actors[mtmp].coord);
        let shape = self.arena.actors[mtmp].mon.m_ap_type;
        if shape != MApType::Nothing && !self.protection_from_shape_changers() {
            self.mimic_holds_hero(mtmp);
        }
        self.wakeup(mtmp, true, events);
    }

    /// A mimic that does not flee and sticks holds the hero next to it.
    // C: uhitm.c attack_checks, stumble_onto_mimic
    pub(super) fn mimic_holds_hero(&mut self, mtmp: ActorId) {
        let m = &self.arena.actors[mtmp];
        let sticky = self
            .mdat(mtmp)
            .is_some_and(|d| dmgtype(d, DamageType::Sticky));
        let next2u = m.coord.is_adjacent(self.hero_coord()); // C m_next2u
        if self.plight.ustuck.is_none() && !m.is_fleeing && sticky && next2u {
            self.set_ustuck(Some(mtmp));
        }
    }

    /// A monster hidden under an object or in water that the hero does not
    /// see comes out. `Some(true)`: she stops for it; `Some(false)`: she
    /// attacks the 'I' she remembered there; `None`: she goes on.
    // C: uhitm.c attack_checks
    fn find_hider(&mut self, mtmp: ActorId, glyph: Shown, ev: &mut Vec<GameEvent>) -> Option<bool> {
        let ptr = self.mdat(mtmp)?;
        let hider = hides_under(ptr) || ptr.glyph == ';'; // S_EEL
        let m = &self.arena.actors[mtmp];
        if !m.mon.mundetected || self.canseemon(m) || glyph == Shown::Warning || !hider {
            return None;
        }
        let m = &mut self.arena.actors[mtmp].mon;
        (m.mundetected, m.msleeping) = (false, false);
        if glyph == Shown::Invisible {
            self.seemimic(mtmp, ev);
            return Some(false);
        }
        if self.tp_sensemon(&self.arena.actors[mtmp]) || self.detect_monsters() {
            return None;
        }
        self.hider_line(mtmp, ev);
        Some(true)
    }

    /// "Wait!  There's a snake hiding under a dagger!", and its kin.
    // C: uhitm.c attack_checks
    fn hider_line(&mut self, mtmp: ActorId, events: &mut Vec<GameEvent>) {
        let view = self.monster_view(mtmp);
        // unseen if invisible and she cannot see invisible (C strcmp, not strcmpi)
        let notseen = monnam::l_monnam(&view, Locale::En) == "it";
        let name = (!notseen).then(|| monnam::l_monnam(&view, self.locale));
        let m = &self.arena.actors[mtmp];
        let at = m.coord;
        let line = if !self.blind() && self.hallucination() {
            Messages::hallu_hider_appears(tame(m), name.as_deref(), self.locale)
        } else if self.blind() || (self.is_pool(at) && !self.plight.uinwater) {
            Messages::wait_hidden_monster(self.locale).into()
        } else if let Some(&obj) = self.arena.items_at_floor(at).first() {
            Messages::wait_hiding_under(name.as_deref(), &self.doname_drawn(obj), self.locale)
        } else {
            return;
        };
        say(events, &line);
    }

    /// C `go.override_confirmation`: Stormbringer in her hand wants the blood
    /// of the peaceful `mtmp`, and she is not asked.
    // C: uhitm.c attack_checks
    pub(crate) fn wants_blood(&self, mtmp: ActorId, wep: Option<ItemId>, forcefight: bool) -> bool {
        self.is_art(wep, "ART_STORMBRINGER")
            && self.gives_pause(mtmp)
            && !forcefight
            && !self.engulfing_u(mtmp)
    }

    /// Whether `mtmp` is one she thinks twice about: a peaceful one, and she
    /// has her wits about her.
    // C: uhitm.c attack_checks
    fn gives_pause(&self, mtmp: ActorId) -> bool {
        let m = &self.arena.actors[mtmp];
        let peaceful = m.is_peaceful || tame(m); // all tame monsters are also peaceful
        peaceful && !self.confusion() && !self.hallucination() && !self.stunned()
    }

    /// C asks before the hero hits a peaceful monster she spots, while she is
    /// not confused, hallucinating or stunned (`paranoid_confirm:hit` is off,
    /// so `y` or `n`). The question stops the attack, and `y` goes on with
    /// it ([`Self::answer_attack`]).
    // C: uhitm.c attack_checks
    fn confirm_attack(&mut self, mtmp: ActorId) -> bool {
        let m = &self.arena.actors[mtmp];
        if !self.gives_pause(mtmp) || !self.canspotmon(m) {
            return false;
        }
        let prompt = Messages::really_attack(&self.mon_nam(m), self.locale);
        let target = mtmp;
        self.pending = Some(PendingQuestion::Attack(AttackQuestion {
            prompt,
            target,
            spent: 0,
            asker: Default::default(),
        }));
        true
    }

    /// C `map_invisible(x, y)`: the map shows an 'I' at `at`, never on the
    /// hero's own square.
    // C: display.c map_invisible
    pub(crate) fn map_invisible(&mut self, at: Coord) {
        if at != self.hero_coord() {
            self.level.remembered_unseen.insert(at);
            self.level.posed.remove(&at); // the 'I' takes the place of the glyph
            if let Some(saw) = self.level.last_seen.get_mut(&at) {
                saw.object = None;
            }
        }
    }

    /// C `unmap_invisible(x, y)`: the 'I' at `at` goes; whether there was one.
    /// C's `newsym` is the memory's update at the end of the step.
    // C: display.c unmap_invisible
    pub(crate) fn unmap_invisible(&mut self, at: Coord) -> bool {
        if !self.level.remembered_unseen.contains(&at) {
            return false;
        }
        self.unmap_object(at);
        true
    }

    /// C `covers_traps(x, y)`: water seen from above, or lava, hides what lies in it.
    // C: display.h covers_traps
    pub(crate) fn covers_traps(&self, at: Coord) -> bool {
        let tile = self.level.get_tile(at);
        (tile.is_pool() && !self.plight.uinwater) || tile.is_lava()
    }

    /// C `unmap_object(x, y)`: the memory of `at` forgets its object or 'I'
    /// and keeps a seen trap, else the terrain of a square seen before.
    // not modelled: a remembered engraving (`map_engraving`), a dark room
    // square remembered dark (M8)
    // C: display.c unmap_object
    pub(crate) fn unmap_object(&mut self, at: Coord) {
        self.level.remembered_unseen.remove(&at);
        let glyph = match self.trap_glyph(at).filter(|_| !self.covers_traps(at)) {
            Some(trap) => trap,
            None if self.level.memory.contains_key(&at) => self.terrain_glyph(at),
            None => return,
        };
        self.level.remember(at, glyph, None);
        self.unmap_last_seen(at);
    }
}
