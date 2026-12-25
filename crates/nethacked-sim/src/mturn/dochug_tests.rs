//! The tests of C's `dochug` (monmove.c) that decide what a monster does before and instead of its step.

use nethacked_arena::ActorId;
use nethacked_data::mondata::{is_demon, is_wanderer};
use nethacked_data::ruleset::MonsterDef;
use nethacked_data::{MonsterSound, Skill};
use nethacked_i18n::monnam::{a_monnam_cap, monnam_cap};
use nethacked_i18n::Messages;
use nethacked_types::{AttackType, DamageType};

use super::chug::Moved;
use super::flee::Reach;
use crate::events::GameEvent;
use crate::mgear::species::attacktype;
use crate::mgear::{NEED_HTH_WEAPON, NEED_WEAPON};
use crate::mon_types::{MAttk, MMove};
use crate::monmove::RLOC_MSG;
use crate::mtravel::levels::helpless;
use crate::props::effects::dist2;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// Near the hero, within distance 8 of where it thinks she is, it wields
    /// the weapon it wants; that costs the move. Not a pick that would keep
    /// a scared monster switching, nor in a trap when it has a missile.
    // C: monmove.c dochug
    pub(super) fn wields_before_it_strikes(
        &mut self,
        mon: ActorId,
        mdat: &MonsterDef,
        reach: Reach,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let m = &self.arena.actors[mon];
        let close = dist2(m.coord, self.mux(mon)) <= 8;
        if (m.is_peaceful && !self.conflict()) || !reach.inrange || !close {
            return false;
        }
        if !attacktype(mdat, AttackType::Weapon) {
            return false;
        }
        let pick = m.mon.mw.is_some_and(|w| self.is_tool_of(w, Skill::PickAxe));
        if (reach.scared && pick) || m.mon.weapon_check != NEED_WEAPON {
            return false;
        }
        if m.mon.mtrapped && !reach.nearby && self.select_rwep(mon).0.is_some() {
            return false;
        }
        self.arena.actors[mon].mon.weapon_check = NEED_HTH_WEAPON;
        self.mon_wield_item(mon, events)
    }

    /// C's condition of a step: it is not next to the hero, flees, is scared,
    /// confused or stunned, invisible (`rn2(3)`), a leprechaun after gold
    /// (`rn2(2)`), a wanderer (`rn2(4)`), blind (`rn2(4)`), or peaceful; the
    /// draws come from left to right and stop at the first that holds.
    // C: monmove.c dochug
    pub(super) fn may_step(&mut self, mon: ActorId, mdat: &MonsterDef, reach: Reach) -> bool {
        let m = &self.arena.actors[mon];
        if !reach.nearby || m.is_fleeing || reach.scared || m.mon.mconf || m.mon.mstun {
            return true;
        }
        if m.mon.minvis && self.rn2(3) == 0 {
            return true;
        }
        if mdat.glyph == 'l' && self.findgold(self.player_id).is_none() {
            let m_gold = self.findgold(mon).is_some();
            if m_gold || self.rn2(2) != 0 {
                return true;
            }
        }
        if is_wanderer(mdat) && self.rn2(4) == 0 {
            return true;
        }
        let m = &self.arena.actors[mon];
        if self.conflict() && !m.mon.iswiz {
            return true;
        }
        if !m.mon.mcansee && self.rn2(4) == 0 {
            return true;
        }
        self.arena.actors[mon].is_peaceful
    }

    /// The end of C `dochug` (monmove.c:979-987): the special speeches of the
    /// quest's monsters; then a vile, hostile monster in range that she could
    /// see insults her.
    // C: monmove.c dochug
    pub(super) fn cuss_at_her(&mut self, mon: ActorId, reach: Reach, events: &mut Vec<GameEvent>) {
        let hero_lives = self.arena.actors.contains_key(self.player_id);
        if reach.nearby && hero_lives && !helpless(&self.arena.actors[mon]) {
            self.quest_talk(mon, events);
        }
        let m = &self.arena.actors[mon];
        let vile = reach.inrange && !m.is_peaceful && !m.mon.minvis;
        let cussing = self
            .mdat(mon)
            .is_some_and(|d| d.msound == MonsterSound::Cuss);
        if vile && cussing && self.couldsee(m.coord) && self.rn2(5) == 0 {
            self.cuss(mon, events);
        }
    }

    /// C `dochug`'s Demonic Blackmail (monmove.c:802-824): a peaceful demon
    /// next to the hero asks for money. Where it takes her to be elsewhere it
    /// whispers at thin air, and goes away from a demon hero or gets angry;
    /// else `demon_talk`. True when she paid it off; a bribe that waits for
    /// her answer leaves the question set ([`Self::monster_asks`]).
    // C: monmove.c dochug
    pub(super) fn demon_blackmail(
        &mut self,
        mon: ActorId,
        mdat: &MonsterDef,
        reach: Reach,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let m = &self.arena.actors[mon];
        let asks = reach.nearby && mdat.msound == MonsterSound::Bribe;
        if !asks || !m.is_peaceful || m.is_tame || self.plight.uswallow {
            return false;
        }
        if self.mux(mon) == self.hero_coord() {
            return self.demon_talk(mon, events) != 0;
        }
        let image = self.mux(mon);
        let seen = self.cansee(image);
        let who = seen.then(|| monnam_cap(&self.monster_view(mon), self.locale));
        say(
            events,
            &Messages::whispers_at_thin_air(who.as_deref(), self.locale),
        );
        if self.youmonst_data().is_some_and(is_demon) {
            // "Good hunting, brother"
            if !self.tele_restrict(mon, events) {
                self.rloc(mon, RLOC_MSG, events);
            }
        } else {
            let m = &mut self.arena.actors[mon];
            (m.mon.minvis, m.mon.perminvis) = (false, false);
            // Why?  For the same reason in real demon talk
            let who = a_monnam_cap(&self.monster_view(mon), self.locale);
            say(events, &Messages::gets_angry(&who, self.locale));
            self.arena.actors[mon].is_peaceful = false;
            self.set_malign(mon);
            // since no way is an image going to pay it off
        }
        false
    }

    /// C `dochug`'s undirected spell (monmove.c:884): a monster that will not
    /// attack her and is within distance 7 casts `castmu(.., FALSE, FALSE)`
    /// for each `AT_MAGC` of `AD_SPEL` or `AD_CLRC`; a hit bypasses `m_move`.
    // C: monmove.c dochug
    pub(super) fn cast_undirected(
        &mut self,
        mon: ActorId,
        mdat: &MonsterDef,
        moved: &mut Moved,
        events: &mut Vec<GameEvent>,
    ) {
        let m = &self.arena.actors[mon];
        if m.mspec_used != 0 || dist2(m.coord, self.hero_coord()) > 49 {
            return;
        }
        for a in &mdat.attacks {
            let spell = matches!(a.ad, DamageType::Clerical | DamageType::Spell);
            if a.at == AttackType::Magic && spell {
                let hit = self.castmu(mon, a, false, false, events);
                if hit.contains(MAttk::HIT) {
                    moved.status = MMove::Done;
                    break;
                }
            }
        }
    }
}
