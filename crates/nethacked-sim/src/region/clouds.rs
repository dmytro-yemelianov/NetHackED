//! Gas clouds (region.c): how one grows, what it does to those inside, how it
//! thins and what of it the hero sees.

use nethacked_arena::ActorId;
use nethacked_data::mondata::{haseyes, is_silent, nonliving};
use nethacked_data::props::intrinsic::TIMEOUT;
use nethacked_data::symbols::cmap::{S_cloud, S_digbeam, S_grave, S_poisoncloud};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop};
use nethacked_dungeon::region::{NhRect, NhRegion, REG_NOT_HEROS};
use nethacked_i18n::{makeplural, Messages};
use nethacked_types::{Coord, DamageType};

use super::shape::*;
use crate::attack_state::PlnMsg;
use crate::end::Killer;
use crate::events::GameEvent;
use crate::mdeath::KilledHow;
use crate::monmove::flags::PoisonGas;
use crate::monmove::lined::M_SEEN_POISON;
use crate::props::accessible_at;
use crate::props::effects::dist2;
use crate::splev::selection::Selection;
use crate::throw::isok;
use crate::trap::parts::Part;
use crate::world::{maybe_half_phys, say, SimulationWorld};

/// C's `callbacks[]`: the only two deeds a region has.
const INSIDE_GAS_CLOUD: i16 = 0;
const EXPIRE_GAS_CLOUD: i16 = 1;

/// C `GLYPH_CMAP_B_OFF` (display.h `enum glyph_offsets`): the glyph number of
/// `S_grave`; the regions keep C's numbers.
const GLYPH_CMAP_B_OFF: i32 = 4011;
/// C `GLYPH_CMAP_C_OFF`: the glyph number of `S_digbeam`.
const GLYPH_CMAP_C_OFF: i32 = 4083;

/// C `MAX_CLOUD_SIZE`.
const MAX_CLOUD_SIZE: usize = 150;

/// C `gg.gas_cloud_diss_within`, `gg.gas_cloud_diss_seen`: the clouds that go
/// in one `run_regions`.
#[derive(Default)]
pub(super) struct Dissipated {
    pub within: bool,
    pub seen: usize,
}

/// C `cmap_to_glyph(damage ? S_poisoncloud : S_cloud)`.
// C: display.h cmap_to_glyph
pub(super) fn cloud_glyph(poison: bool) -> i32 {
    match poison {
        true => GLYPH_CMAP_C_OFF + (S_poisoncloud - S_digbeam) as i32,
        false => GLYPH_CMAP_B_OFF + (S_cloud - S_grave) as i32,
    }
}

impl SimulationWorld {
    /// C `(*callbacks[f])(reg, who)`: `who` is `None` for the hero.
    pub(super) fn callback(
        &mut self,
        f: i16,
        region: usize,
        who: Option<ActorId>,
        diss: &mut Dissipated,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        match (f, who) {
            (INSIDE_GAS_CLOUD, None) => self.hero_inside_gas_cloud(region, events),
            (INSIDE_GAS_CLOUD, Some(mon)) => self.inside_gas_cloud(region, mon, events),
            (EXPIRE_GAS_CLOUD, _) => self.expire_gas_cloud(region, diss),
            _ => true,
        }
    }

    /// The cloud is at its end: a thick one thins first and stays (false).
    // C: region.c expire_gas_cloud
    fn expire_gas_cloud(&mut self, region: usize, diss: &mut Dissipated) -> bool {
        let reg = &mut self.level.regions[region];
        if reg.arg >= 5 {
            reg.arg /= 2; // it dissipates, let's do less damage
            reg.ttl = 2;
            return false;
        }
        // C's first pass unblocks what no longer blocks the view: nothing, as
        // `does_block` still finds this cloud; `remove_region` does it
        if !self.blind() && !self.plight.uswallow {
            let here = self.hero_coord();
            let covered: Vec<Coord> = squares(&self.level.regions[region]).collect();
            diss.within |= covered.contains(&here);
            let seen = covered.iter().filter(|&&c| c != here && self.cansee(c));
            diss.seen += seen.count();
        }
        true
    }

    /// The hero in a cloud: it stings, and burns the lungs of one who does
    /// not resist poison. False: she is not the monster that died.
    // C: region.c inside_gas_cloud
    fn hero_inside_gas_cloud(&mut self, region: usize, events: &mut Vec<GameEvent>) -> bool {
        let fog = self.youmonst_data().and_then(|d| d.id) == Some(M::FOG_CLOUD);
        let dam = self.fog_keeps_cloud(region, fog);
        if dam < 1 || self.m_poisongas_ok(self.player_id) == PoisonGas::Ok {
            return false;
        }
        let (here, loc) = (self.hero_coord(), self.locale);
        if !self.blind() {
            let eyes = makeplural(self.body_part(self.player_id, Part::Eye));
            say(events, &Messages::eyes_sting(&eyes, false, loc));
            self.make_blinded(1, false, events);
        }
        if self.poison_resistance() {
            say(events, Messages::you_cough(loc));
            self.wake_nearto(here, 2, events);
            self.monstseesu(M_SEEN_POISON);
            return false;
        }
        let lungs = makeplural(self.body_part(self.player_id, Part::Lung));
        say(events, &Messages::burning_your_lungs(&lungs, loc));
        say(events, Messages::cough_and_spit_blood(loc));
        self.wake_nearto(here, 2, events);
        let dam = self.rnd(dam as u32) as i32 + 5;
        let mut dam = maybe_half_phys(dam, self.half_physical_damage());
        if self.half_gas_damage() {
            dam = (dam + 1) / 2; // worn towel
        }
        if !self.losehp(dam, Killer::an("gas cloud"), events) {
            self.monstunseesu(M_SEEN_POISON);
        }
        false
    }

    /// A monster in a cloud; whether the cloud killed it.
    // C: region.c inside_gas_cloud
    fn inside_gas_cloud(
        &mut self,
        region: usize,
        mtmp: ActorId,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let rules = std::sync::Arc::clone(&self.ruleset);
        let mdat = rules.monster_for_actor(&self.arena.actors[mtmp]);
        let dam = self.fog_keeps_cloud(region, mdat.and_then(|d| d.id) == Some(M::FOG_CLOUD));
        if dam < 1 || self.m_poisongas_ok(mtmp) == PoisonGas::Ok {
            return false;
        }
        let at = self.arena.actors[mtmp].coord;
        if !mdat.is_some_and(is_silent) {
            if self.cansee(at) || dist2(at, self.hero_coord()) < 8 {
                let line = Messages::mon_coughs(&self.monster_view(mtmp), self.locale);
                say(events, &line);
            }
            self.wake_nearto(at, 2, events);
        }
        let hers = heros_fault(&self.level.regions[region]);
        if hers {
            self.setmangry(mtmp, true, events);
        }
        let m = &mut self.arena.actors[mtmp];
        if m.mon.mcansee && mdat.is_some_and(haseyes) {
            m.mon.mblinded = 1;
            m.mon.mcansee = false;
        }
        if self.resists_elem(mtmp, Prop::PoisonRes) {
            return false;
        }
        let dam = self.rnd(dam as u32) + 5;
        let m = &mut self.arena.actors[mtmp];
        m.hp = m.hp.saturating_sub(dam);
        if m.hp > 0 {
            return false;
        }
        if hers {
            self.killed(mtmp, events);
        } else {
            let how = KilledHow::Attack(DamageType::DrainStr); // AD_DRST
            self.monkilled(mtmp, Some("gas cloud"), how, events);
        }
        // not lifesaved
        (self.arena.actors.get(mtmp)).is_none_or(|m| m.hp == 0)
    }

    /// The damage of the cloud; a fog cloud inside keeps any cloud alive.
    // C: part of `inside_gas_cloud` (region.c)
    fn fog_keeps_cloud(&mut self, region: usize, fog: bool) -> i32 {
        let reg = &mut self.level.regions[region];
        if reg.ttl < 20 && fog {
            reg.ttl += 5;
        }
        reg.arg
    }

    /// C `Half_gas_damage`: a damp or wet towel round her head.
    // C: youprop.h Half_gas_damage
    pub(crate) fn half_gas_damage(&self) -> bool {
        let ublindf = self.worn.ublindf;
        ublindf
            .is_some_and(|o| self.otyp(o) == Some(K::TOWEL) && self.arena.items[o].enchantment > 0)
    }

    // C: region.c is_hero_inside_gas_cloud
    fn is_hero_inside_gas_cloud(&self) -> bool {
        self.gas_round_hero().next().is_some()
    }

    /// The gas clouds the hero is in.
    fn gas_round_hero(&self) -> impl Iterator<Item = (usize, &NhRegion)> {
        let regions = self.level.regions.iter().enumerate();
        regions.filter(|(_, r)| hero_inside(r) && r.inside_f == INSIDE_GAS_CLOUD)
    }

    /// Puts a cloud on the level; the hero is told when it wraps her and she
    /// was in none (`inside_cloud`).
    // C: region.c make_gas_cloud
    fn make_gas_cloud(
        &mut self,
        mut cloud: NhRegion,
        damage: i32,
        inside_cloud: bool,
        events: &mut Vec<GameEvent>,
    ) -> usize {
        if !self.in_mklev && !self.attack.mon_moving {
            cloud.player_flags &= !REG_NOT_HEROS; // assume player has created it
        }
        cloud.inside_f = INSIDE_GAS_CLOUD;
        cloud.expire_f = EXPIRE_GAS_CLOUD;
        cloud.arg = damage;
        cloud.visible = true;
        cloud.glyph = cloud_glyph(damage != 0);
        let region = self.add_region(cloud);
        if !self.in_mklev && !inside_cloud && self.is_hero_inside_gas_cloud() {
            let line = Messages::enveloped_in_cloud(damage != 0, self.locale);
            self.say_flagged(events, line, PlnMsg::EnvelopedInGas);
        }
        region
    }

    /// C `create_gas_cloud(x, y, cloudsize, damage)`: a cloud grows outward
    /// from `at` to at most `cloudsize` squares, in a random order of the
    /// directions; the region's index.
    // C: region.c create_gas_cloud
    pub(crate) fn create_gas_cloud(
        &mut self,
        at: Coord,
        cloudsize: i32,
        damage: i32,
        events: &mut Vec<GameEvent>,
    ) -> Option<usize> {
        // a cloud of one square round her who does not mind it is no news
        let own = !self.attack.mon_moving && at == self.hero_coord() && cloudsize == 1;
        let inside_cloud = self.is_hero_inside_gas_cloud()
            || (own && (damage == 0 || self.m_poisongas_ok(self.player_id) == PoisonGas::Ok));
        let cloudsize = (cloudsize.max(1) as usize).min(MAX_CLOUD_SIZE);
        let mut spots = vec![at];
        let mut curridx = 0;
        while curridx < spots.len() && spots.len() < cloudsize {
            self.spread_cloud(&mut spots, curridx, cloudsize);
            curridx += 1;
        }
        let mut cloud = create_region(&[]);
        for c in &spots {
            let (x, y) = (c.x as i16, c.y as i16);
            let (lx, ly, hx, hy) = (x, y, x, y);
            add_rect_to_reg(&mut cloud, NhRect { lx, ly, hx, hy });
        }
        // constrained in a small space, it has more time to live
        let ttl = i64::from(self.rn1(3, 4));
        cloud.ttl = ttl * cloudsize as i64 / spots.len() as i64;
        Some(self.make_gas_cloud(cloud, damage, inside_cloud, events))
    }

    /// C `create_gas_cloud_selection(sel, damage)`: a cloud over the selection, which stays
    /// for ever; the region's index.
    // C: region.c create_gas_cloud_selection
    pub(crate) fn create_gas_cloud_selection(
        &mut self,
        sel: &mut Selection,
        damage: i32,
        events: &mut Vec<GameEvent>,
    ) -> usize {
        let inside_cloud = self.is_hero_inside_gas_cloud();
        let mut r = crate::world::NhRect::default();
        sel.selection_getbounds(&mut r);
        let mut cloud = create_region(&[]);
        for (x, y) in (r.lx..=r.hx).flat_map(|x| (r.ly..=r.hy).map(move |y| (x, y))) {
            if sel.selection_getpoint(x.into(), y.into()) != 0 {
                let (lx, ly, hx, hy) = (x, y, x, y);
                add_rect_to_reg(&mut cloud, NhRect { lx, ly, hx, hy });
            }
        }
        self.make_gas_cloud(cloud, damage, inside_cloud, events)
    }

    /// The squares round `spots[curridx]` that the cloud takes, the four
    /// directions in a random order.
    // C: part of `create_gas_cloud` (region.c)
    fn spread_cloud(&mut self, spots: &mut Vec<Coord>, curridx: usize, cloudsize: usize) {
        let from = spots[curridx];
        let mut dirs = [(0, -1), (0, 1), (-1, 0), (1, 0)];
        for i in (1..=dirs.len()).rev() {
            let swapidx = self.rn2(i as u32) as usize;
            dirs.swap(swapidx, i - 1);
        }
        let mut nvalid = 0;
        for (dx, dy) in dirs {
            let to = isok(from.x as isize + dx, from.y as isize + dy);
            if let Some(to) = to.filter(|c| self.valid_cloud_pos(*c)) {
                nvalid += 1;
                // disrupt the search at random, so that a cloud in the open
                // is not always a rhombus
                if nvalid == 4 && self.rn2(2) == 0 {
                    continue;
                }
                if !spots.contains(&to) {
                    spots.push(to);
                }
            }
            if spots.len() >= cloudsize {
                break;
            }
        }
    }

    // C: read.c valid_cloud_pos
    pub(crate) fn valid_cloud_pos(&self, c: Coord) -> bool {
        let tile = self.level.get_tile(c);
        accessible_at(tile) || tile.is_pool() || tile.is_lava()
    }

    /// C `region_danger()`: the hero is in gas that hurts her.
    // C: region.c region_danger
    pub(crate) fn region_danger(&self) -> bool {
        // harmless if she needs no breath, no worse than a nuisance if she
        // resists poison
        self.is_hero_inside_gas_cloud()
            && !(self.youmonst_data().is_some_and(nonliving) || self.breathless())
            && !self.poison_resistance()
    }

    /// C `region_safety()`: a prayer takes the hero out of the gas, or the gas
    /// from her.
    // C: region.c region_safety
    pub(crate) fn region_safety(&mut self, events: &mut Vec<GameEvent>) {
        let (mut n, mut r) = (0, None);
        for (i, reg) in self.gas_round_hero() {
            if n == 0 && reg.ttl >= 0 {
                r = Some(i);
            }
            n += 1;
        }
        match r {
            Some(r) if n == 1 => {
                self.remove_region(r);
                say(events, Messages::enveloping_cloud_dissipates(self.locale));
            }
            None if n == 0 => say(events, Messages::cloud_has_dissipated(self.locale)),
            _ => {
                // several clouds or one without an end
                self.safe_teleds(false, events);
                // perhaps there was no safe place for her
                if self.region_danger() {
                    let turns = self.d(4, 4) + 4;
                    self.set_itimeout(Prop::MagicalBreathing, i64::from(turns));
                    say(events, Messages::able_to_breathe(self.locale));
                }
            }
        }
        // maybe cure blindness too
        if self.hero.afflictions.transient.blinded == 1 {
            self.make_blinded(0, true, events);
        }
    }

    /// C `phaze_dialogue()`: she is about to be solid again.
    // C: timeout.c phaze_dialogue
    pub(crate) fn phaze_dialogue(&mut self, events: &mut Vec<GameEvent>) {
        let walls = self.uprop(Prop::PassesWalls);
        if walls.extrinsic != 0 || walls.intrinsic & !TIMEOUT != 0 {
            return;
        }
        let left = walls.intrinsic & TIMEOUT;
        if left % 2 != 0 {
            let line = Messages::phaze_text(left / 2, self.locale);
            line.into_iter().for_each(|l| say(events, l));
        }
    }

    /// C `region_dialogue()`: a prayer's breath runs out in the gas.
    // C: timeout.c region_dialogue
    pub(crate) fn region_dialogue(&mut self, events: &mut Vec<GameEvent>) {
        let r = self.uprop(Prop::MagicalBreathing).intrinsic & TIMEOUT;
        // she may have come to need no breath, or have left the cloud
        self.hero_props.get_mut(Prop::MagicalBreathing).intrinsic &= !TIMEOUT;
        let danger = !self.breathless() && self.region_danger();
        self.hero_props.get_mut(Prop::MagicalBreathing).intrinsic |= r;
        if danger && r % 2 != 0 {
            let line = Messages::breath_text(r / 2, self.locale);
            line.into_iter().for_each(|l| say(events, l));
        }
    }
}
