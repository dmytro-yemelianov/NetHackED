//! C's `mhitm_ad_dgst`, `mhitm_ad_stck` and `mhitm_ad_wrap` (uhitm.c): a
//! swallower digests its prey, a sticky monster holds on, a snake coils.

use nethacked_arena::ActorId;
use nethacked_data::mondata::{cant_drown, is_rider, slithy};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as Pm};
use nethacked_i18n::{an, EngulfLine, Messages};
use nethacked_types::{Attack, AttackType, Tile};

use crate::end::{EndHow, Killer};
use crate::events::GameEvent;
use crate::mdeath::sticks;
use crate::mhitm_ad::MhitmData;
use crate::mon_types::MAttk;
use crate::props::effects::dist2;
use crate::trap::parts::Part;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `mhitm_ad_dgst(magr, mattk, mdef, mhm)`: a monster that swallowed
    /// another digests it whole; the hero and a swallowed hero take no
    /// damage of it here.
    // C: uhitm.c mhitm_ad_dgst
    pub fn mhitm_ad_dgst(
        &mut self,
        magr: ActorId,
        _mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        if magr == self.player_id || mdef == self.player_id {
            mhm.damage = 0; // uhitm, mhitu
            return;
        }
        // eating a Rider or its corpse is fatal
        let pd = self.mdat(mdef).and_then(|d| d.id);
        if self.mdat(mdef).is_some_and(is_rider) {
            self.dgst_rider(magr, pd, mhm, events);
            return;
        }
        // flags.verbose is on
        if !self.deaf() {
            say(events, Messages::engulf_line(EngulfLine::Burp, self.locale)); // verbalize
        }
        let c = self.arena.actors[magr].coord;
        self.wake_nearto(c, 2 * 2, events); // Burrrrp!
        mhm.damage = self.arena.actors[mdef].hp as i32;
        // Use up amulet of life saving
        if let Some(obj) = self.mlifesaver(mdef) {
            self.m_useup(mdef, obj, events);
        }
        // Is a corpse for nutrition possible?  It may kill magr
        if !self.corpse_chance(mdef, Some(magr), true, events) || self.deadmonster(magr) {
            return;
        }
        self.dgst_feeds(magr, mdef);
    }

    /// C `mhitm_ad_dgst`'s Rider: the swallower dies of it, unless its
    /// amulet saves it.
    // C: part of uhitm.c mhitm_ad_dgst
    fn dgst_rider(
        &mut self,
        magr: ActorId,
        pd: Option<Pm>,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        if self.attack.vis && self.canseemon(&self.arena.actors[magr]) {
            let rider = match pd {
                Some(Pm::FAMINE) => 0,
                Some(Pm::PESTILENCE) => 1,
                _ => 2,
            };
            let view = self.monster_view(magr);
            say(
                events,
                &Messages::rider_swallowed(&view, rider, self.locale),
            );
        }
        self.mondied(magr, events);
        mhm.done = true;
        if !self.deadmonster(magr) {
            mhm.hitflags = MAttk::MISS; // lifesaved
            return;
        }
        if self.arena.actors[magr].tameness > 0 && !self.attack.vis {
            say(
                events,
                Messages::engulf_line(EngulfLine::Queasy, self.locale),
            );
        }
        mhm.hitflags = MAttk::AGR_DIED;
    }

    /// C `mhitm_ad_dgst`'s pet: it gets half the nutrition of `mdef`'s
    /// corpse, in a quarter of the time. No nutrition from a G_NOCORPSE
    /// monster, eg, undead.
    // C: part of uhitm.c mhitm_ad_dgst
    fn dgst_feeds(&mut self, magr: ActorId, mdef: ActorId) {
        let m = &self.arena.actors[magr];
        let Some(num) = self.monsndx(mdef) else {
            return;
        };
        if m.tameness == 0 || m.mon.isminion || self.mv_no_corpse(num) {
            return;
        }
        let virtualcorpse = self.mksobj(K::CORPSE, false, false);
        let place = self.birthplace();
        self.set_corpsenm(virtualcorpse, Some(num), place);
        let mut nutrit = self.dog_nutrition(magr, virtualcorpse);
        self.dealloc_obj(virtualcorpse);
        // only 50% nutrition, 25% of normal eating time
        let m = &mut self.arena.actors[magr].mon;
        if m.meating > 1 {
            m.meating = (m.meating + 3) / 4;
        }
        if nutrit > 1 {
            nutrit /= 2;
        }
        if let Some(dog) = m.edog.as_mut() {
            dog.hungrytime += i64::from(nutrit);
        }
    }

    /// C `mhitm_ad_stck(magr, mattk, mdef, mhm)`: a sticky monster (or a
    /// sticky hero) holds on to what it hit.
    // C: uhitm.c mhitm_ad_stck
    pub fn mhitm_ad_stck(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        let negated = self.mhitm_mgc_atk_negated(magr, mdef, false, events);
        let pd_sticks = self.mdat(mdef).is_some_and(sticks);
        let barbs = self.mdat(magr).and_then(|d| d.id) == Some(Pm::BARBED_DEVIL);
        if magr == self.player_id {
            let near = dist2(self.arena.actors[mdef].coord, self.hero_coord()) <= 2; // C m_next2u
            if !negated && !pd_sticks && near {
                self.set_ustuck(Some(mdef)); // it's now stuck to you
                if barbs {
                    let view = self.monster_view(mdef);
                    say(events, &Messages::barbs_stick_to(&view, self.locale));
                }
            }
        } else if mdef == self.player_id {
            self.hitmsg(magr, mattk, None, events);
            if !negated && self.plight.ustuck.is_none() && !pd_sticks {
                self.set_ustuck(Some(magr));
                if barbs {
                    say(
                        events,
                        Messages::engulf_line(EngulfLine::BarbsStickToYou, self.locale),
                    );
                }
            }
        } else if negated {
            mhm.damage = 0;
        }
    }

    /// C `mhitm_ad_wrap(magr, mattk, mdef, mhm)`: an attacker that wraps
    /// itself around its target, then crushes or drowns it.
    // C: uhitm.c mhitm_ad_wrap
    pub fn mhitm_ad_wrap(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        let pa = self.mdat(magr);
        let coil = pa.is_some_and(|p| slithy(p) && matches!(p.glyph, 'S' | 'N'));
        if magr == self.player_id {
            self.wrap_uhitm(mattk, mdef, coil, mhm, events);
        } else if mdef == self.player_id {
            self.wrap_mhitu(magr, mattk, coil, mhm, events);
        } else {
            if self.arena.actors[magr].is_cancelled {
                mhm.damage = 0;
            }
            let seen = |w: &Self, m: ActorId| w.canseemon(&w.arena.actors[m]);
            if mhm.damage == 0 && (seen(self, magr) || seen(self, mdef)) {
                // Some_Monnam(magr), some_mon_nam(mdef)
                let (a, d) = (self.augmented_view(magr), self.augmented_view(mdef));
                say(events, &Messages::brushes_against(&a, &d, self.locale));
            }
        }
    }

    /// C `mhitm_ad_wrap`'s hero in a wrapping form: she swings around her
    /// target, then drowns or crushes it.
    // C: part of uhitm.c mhitm_ad_wrap
    fn wrap_uhitm(
        &mut self,
        mattk: &Attack,
        mdef: ActorId,
        coil: bool,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        let pd = self.mdat(mdef);
        if pd.is_some_and(sticks) {
            mhm.damage = 0;
            return;
        }
        let drowns = !pd.is_some_and(cant_drown);
        let tailmiss = !self.attack.notonhead;
        let ustuck = self.plight.ustuck;
        let view = self.monster_view(mdef);
        if ustuck.is_none() && !tailmiss && self.rn2(10) == 0 {
            if self.m_slips_free(mdef, mattk, events) {
                mhm.damage = 0;
            } else {
                say(
                    events,
                    &Messages::wrap_yourself_around(&view, coil, self.locale),
                );
                self.set_ustuck(Some(mdef));
            }
        } else if ustuck == Some(mdef) && !tailmiss {
            // Monsters don't wear amulets of magical breathing
            if self.is_pool(self.hero_coord()) && drowns {
                say(events, &Messages::you_drown(&view, self.locale));
                mhm.damage = self.arena.actors[mdef].hp as i32;
            } else if mattk.at == AttackType::Hug {
                say(events, &Messages::mon_being_crushed(&view, self.locale));
            }
        } else {
            mhm.damage = 0;
            // flags.verbose is on
            let part = (!coil || tailmiss).then_some(tailmiss);
            say(
                events,
                &Messages::you_brush_against(
                    &view,
                    part,
                    self.body_part(mdef, Part::Leg),
                    self.locale,
                ),
            );
        }
    }

    /// C `mhitm_ad_wrap`'s hero as the target: the attacker swings around
    /// her, then drowns her in its pool or crushes her.
    // not modelled: body_part(LEG) of a polymorphed form (M7)
    // C: part of uhitm.c mhitm_ad_wrap
    fn wrap_mhitu(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        coil: bool,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        let ustuck = self.plight.ustuck;
        let held = ustuck == Some(magr);
        let you_stick = self.youmonst_data().is_some_and(sticks);
        if !((!self.arena.actors[magr].is_cancelled || held) && !you_stick) {
            mhm.damage = 0;
            return;
        }
        if ustuck.is_none() && self.rn2(10) == 0 {
            if self.u_slip_free(magr, mattk, events) {
                mhm.damage = 0;
            } else {
                self.set_ustuck(Some(magr)); // before message, for botl update
                let some = self.augmented_view(magr); // Some_Monnam
                say(
                    events,
                    &Messages::wraps_itself_around_you(&some, coil, self.locale),
                );
            }
            return;
        }
        let view = self.monster_view(magr);
        if held {
            let c = self.arena.actors[magr].coord;
            if self.is_pool(c) && !self.swimming() && !self.hero_amphibious() && !self.breathless()
            {
                let tile = self.level.get_tile(c);
                let moat = *tile != Tile::Pool
                    && !tile.is_waterwall()
                    && !self.at_level(self.dungeon.topology.medusa_level)
                    && !self.is_waterlevel();
                say(events, &Messages::drowns_you(&view, self.locale)); // urgent_pline
                let ptr = self.mdat(magr);
                let pm = crate::monnam::mon_pmname(ptr, &self.arena.actors[magr]);
                let water = if moat { "moat" } else { "pool of water" };
                let killer = Killer::an(format!("{water} by {}", an(&pm)));
                events.extend(self.end_game(EndHow::Drowning, killer));
            } else if mattk.at == AttackType::Hug {
                say(events, Messages::being_squeezed(false, self.locale));
            }
        } else {
            mhm.damage = 0;
            // flags.verbose is on
            say(
                events,
                &Messages::brushes_against_you(&view, coil, self.locale),
            );
        }
    }
}
