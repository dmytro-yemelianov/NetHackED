//! Engulfing, gazes between monsters and passive answers (C mhitu.c, mhitm.c,
//! uhitm.c): who may swallow whom, the hero let out, and the helpers of
//! `gulpmu` (gulpmu.rs), `gulpmm` and `gazemm` (mm.rs) and the four passive
//! answers (passive.rs).

use nethacked_arena::ActorId;
use nethacked_data::mondata::{amorphous, digests, enfolds, is_whirly, noncorporeal, passes_walls};
use nethacked_data::Prop;
use nethacked_data::{MonsterDef, MonsterSize};
use nethacked_i18n::monnam::{self, Article, MonsterView};
use nethacked_i18n::{Blast, BreakTrail, EngulfLine, Engulfer, Locale, Messages};
use nethacked_types::{Attack, AttackType, Coord, DamageType, Tile};

use crate::events::GameEvent;
use crate::mgear::species::attacktype;
use crate::mhitu::getmattk::NATTK;
use crate::mkobj::species::Mndx;
use crate::mtravel::RLOC_NOMSG;
use crate::throw::closed_door;
use crate::world::{say, SimulationWorld};

mod gulpmu;
mod inside;
mod mm;
mod passive;
mod passive_mon;
mod zapped;

pub(crate) use inside::engulfer_stomach;

/// C's search of `mattk[]` for the passive attack: the first `AT_NONE` slot
/// of the six (with `boom`, `AT_BOOM` as well), a slot the type leaves empty
/// being an all-zero `AT_NONE`; `None` when all six are other attacks.
pub(crate) fn first_none_slot(def: &MonsterDef, boom: bool) -> Option<Attack> {
    let zero = Attack {
        at: AttackType::Passive,
        ad: DamageType::Phys,
        n: 0,
        d: 0,
    };
    (0..NATTK)
        .map(|i| def.attacks.get(i).copied().unwrap_or(zero))
        .find(|a| a.at == AttackType::Passive || (boom && a.at == AttackType::Boom))
}

/// C `attacktype_fordmg(ptr, atyp, dtyp)`: the type's first attack of
/// `atyp` that does `dtyp` (`None`: C's `AD_ANY`).
// C: mondata.c attacktype_fordmg
pub(crate) fn attacktype_fordmg(
    ptr: &MonsterDef,
    atyp: AttackType,
    dtyp: Option<DamageType>,
) -> Option<Attack> {
    let fits = |a: &&Attack| a.at == atyp && dtyp.is_none_or(|d| a.ad == d);
    ptr.attacks.iter().take(NATTK).find(fits).copied()
}

/// How `ptr` holds what it took in: C's `digests(ptr) ? ... : enfolds(ptr)
/// ? ... : ...`.
pub(crate) fn engulfer_kind(ptr: &MonsterDef) -> Engulfer {
    if digests(ptr) {
        Engulfer::Digests
    } else if enfolds(ptr) {
        Engulfer::Enfolds
    } else {
        Engulfer::Engulfs
    }
}

/// C `um_dist(x, y, n)` (apply.c:692): `c` is more than `n` squares from
/// the hero in either direction.
// C: apply.c um_dist
pub(crate) fn um_dist(hero: Coord, c: Coord, n: i32) -> bool {
    (hero.x as i32 - c.x as i32).abs() > n || (hero.y as i32 - c.y as i32).abs() > n
}

/// C `IS_OBSTRUCTED(typ) || closed_door(x, y) || IS_TREE(typ)` of
/// `engulf_target`; the loader gives trees and iron bars the tile of stone.
fn blocks_engulfing(tile: &Tile) -> bool {
    matches!(
        tile,
        Tile::Stone | Tile::Wall { .. } | Tile::SecretDoor { .. }
    ) || closed_door(tile)
}

impl SimulationWorld {
    /// C `engulf_target(magr, mdef)`: whether `magr` may swallow `mdef`
    /// (either may be the hero): not too big, neither trapped, and both
    /// squares open to the one that does not pass walls.
    // not modelled: iron bars, which a whirly engulfer may share; the loader
    // gives them the tile of stone (M6)
    // C: mhitm.c engulf_target
    pub(crate) fn engulf_target(&self, magr: ActorId, mdef: ActorId) -> bool {
        let data = |m: ActorId| match m == self.player_id {
            true => self.youmonst_data(),
            false => self.mdat(m),
        };
        let (Some(pa), Some(pd)) = (data(magr), data(mdef)) else {
            return false;
        };
        // can't swallow something that's too big
        if pd.size >= MonsterSize::Huge || (pa.size < pd.size && !is_whirly(pa)) {
            return false;
        }
        // can't (move to) swallow if trapped
        if self.arena.actors[mdef].mon.mtrapped || self.arena.actors[magr].mon.mtrapped {
            return false;
        }
        let walls = |m: ActorId, ptr: &MonsterDef| match m == self.player_id {
            true => {
                let pw = self.uprop(Prop::PassesWalls);
                pw.intrinsic != 0 || pw.extrinsic != 0
            }
            false => passes_walls(ptr),
        };
        let open = |m: ActorId, ptr: &MonsterDef| {
            let tile = self.level.get_tile(self.arena.actors[m].coord);
            walls(m, ptr) || !blocks_engulfing(tile)
        };
        open(mdef, pd) && open(magr, pa)
    }

    /// C `expels(mtmp, mdat, message)`: the engulfer `mon`, of the form
    /// `mdat` (C passes the old one after a change; `None`: its own), lets
    /// the hero out and steps beside her.
    // not modelled: the ball and chain (M7); newsym (display)
    // C: mhitu.c expels
    pub fn expels(
        &mut self,
        mon: ActorId,
        mdat: Option<Mndx>,
        message: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let rules = std::sync::Arc::clone(&self.ruleset);
        let ptr = mdat
            .map(|m| &rules.monsters[m])
            .or_else(|| rules.monster_for_actor(&self.arena.actors[mon]));
        if let (true, Some(ptr)) = (message, ptr) {
            let view = self.monster_view(mon);
            if digests(ptr) {
                say(
                    events,
                    Messages::you_get_out(Engulfer::Digests, self.locale),
                );
            } else if enfolds(ptr) {
                say(events, &Messages::unfolds_and_releases(&view, self.locale));
            } else if let Some(attk) = attacktype_fordmg(ptr, AttackType::Engulf, None) {
                let blast = match (is_whirly(ptr), attk.ad) {
                    (true, DamageType::Elec) => Blast::Sparks,
                    (true, DamageType::Cold) => Blast::Frost,
                    (true, _) => Blast::None,
                    (false, _) => Blast::Squelch,
                };
                say(events, &Messages::expelled_from(&view, blast, self.locale));
            } // else C's impossible("Swallower has no engulfing attack?")
        }
        self.unstuck(mon, events); // ball&chain returned in unstuck()
        self.mnexto(mon, RLOC_NOMSG, events);
        // to cover for a case where mtmp is not in a next square
        if um_dist(self.hero_coord(), self.arena.actors[mon].coord, 1) {
            say(
                events,
                Messages::engulf_line(EngulfLine::LandHard, self.locale),
            );
        }
        // not modelled: spoteffects(TRUE), the traps and the water where she
        // lands (M6)
    }

    /// C `mon_reflects(mon, str)` with a format: when something of `mon`
    /// reflects, says `line` of `mon` and what it is, and makes a shield
    /// or an amulet known.
    // C: muse.c mon_reflects
    pub(crate) fn mon_reflects_say(
        &mut self,
        mon: ActorId,
        line: impl Fn(&MonsterView, &str, Locale) -> String,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let Some(refl) = self.mon_reflects(mon) else {
            return false;
        };
        let view = self.monster_view(mon);
        say(events, &line(&view, refl.name(self.locale), self.locale));
        self.reflector_known(refl);
        true
    }

    /// C `Blinded` (youprop.h, `HBlinded`): blinded from within, by the
    /// affliction timer `blinded` or an intrinsic.
    pub(crate) fn hblinded(&self) -> bool {
        self.uprop(Prop::Blinded).intrinsic != 0 || self.hero.afflictions.transient.blinded > 0
    }

    /// C `gulp_blnd_check()`: a hero who could see again inside an engulfer
    /// that blinds is blinded at once, as by a passive attack. True when it
    /// was so.
    // C: mhitu.c gulp_blnd_check
    pub fn gulp_blnd_check(&mut self, events: &mut Vec<GameEvent>) -> bool {
        let hblinded = self.hblinded();
        let Some(ustuck) = self
            .plight
            .ustuck
            .filter(|_| !hblinded && self.plight.uswallow)
        else {
            return false;
        };
        let mattk = self
            .mdat(ustuck)
            .and_then(|d| attacktype_fordmg(d, AttackType::Engulf, Some(DamageType::Blind)));
        match mattk {
            Some(mattk) if self.can_blnd(ustuck, self.player_id, mattk.at) => {
                self.plight.uswldtim += 1; // compensate for gulpmu change
                self.gulpmu(ustuck, &mattk, events);
                true
            }
            _ => false,
        }
    }

    /// C `newcham`'s engulfer of the hero that took the form `mdat`, of no
    /// engulfing attack: she breaks out of a solid one, which is left almost
    /// dead, and is let out. True when she was told (C's `msg = FALSE`).
    /// `l_oldname` is the old form's name.
    // C: part of newcham (mon.c:5411-5440)
    pub(crate) fn newcham_expels(
        &mut self,
        mon: ActorId,
        (olddata, mdat): (Mndx, Mndx),
        l_oldname: &str,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let rules = std::sync::Arc::clone(&self.ruleset);
        let (old, new) = (&rules.monsters[olddata], &rules.monsters[mdat]);
        if attacktype(new, AttackType::Engulf) {
            return false; // not modelled: swallowed(0), the swallow glyphs (display)
        }
        // Does mdat care?
        let solid = !(noncorporeal(new) || is_whirly(new) || amorphous(new) || new.glyph == 'y');
        if solid {
            let trail = if self.is_vampshifter(mon) {
                let view = self.monster_view(mon);
                BreakTrail::Shapeshifted(monnam::noname_monnam(&view, Article::None, self.locale))
            } else if digests(new) {
                BreakTrail::Stomach
            } else {
                BreakTrail::None
            };
            let emerge = amorphous(old) || is_whirly(old);
            let line = Messages::break_out_of(emerge, l_oldname, &trail, self.locale);
            say(events, &line); // do this even if msg is FALSE
            self.arena.actors[mon].hp = 1; // almost dead
        }
        self.expels(mon, Some(olddata), false, events);
        solid
    }
}
