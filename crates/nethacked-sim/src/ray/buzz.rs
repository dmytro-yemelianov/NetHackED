//! C zap.c `dobuzz`: the ray's walk over the map, a step at a time, and its
//! bounce (`bounce_dir`).

use nethacked_arena::ActorId;
use nethacked_data::attack_tables::{
    is_hero_spell, zaptype, EXPL_FIERY, ZT_ACID, ZT_COLD, ZT_DEATH, ZT_FIRE, ZT_LIGHTNING,
    ZT_POISON_GAS, ZT_SLEEP,
};
use nethacked_data::{mondata, ItemKindId as K, MonsterSpeciesId as M, Prop};
use nethacked_i18n::Messages;
use nethacked_types::{Coord, Tile};

use super::bounce::zapdir_to_glyph;
use super::{exclam, zt_breath, zt_spell, MAGIC_COOKIE};
use crate::events::GameEvent;
use crate::mdeath::{KilledHow, XKILL_GIVEMSG, XKILL_NOCORPSE};
use crate::monmove::isok;
use crate::monmove::lined::M_SEEN_REFL;
use crate::throw::{closed_door, zap_pos};
use crate::trap::parts::Part;
use crate::world::{say, SimulationWorld};

/// What C draws of a ray with `tmp_at` (display.c): each square it is
/// seen in, with C's zap symbol `zapdir_to_glyph(dx, dy, beam) -
/// GLYPH_ZAP_OFF`, `(beam << 2) | dir`: `beam` the kind of ray (0..7) and
/// `dir` 0 `|`, 1 `-`, 2 `\`, 3 `/`.
pub(crate) type RayDraw = Vec<(Coord, u8)>;

/// The state of C `dobuzz`'s loop.
pub(super) struct Ray {
    pub(super) kind: i32,
    pub(super) nd: i32,
    pub(super) fltyp: i32,
    pub(super) damgtype: i32,
    pub(super) hdmgtype: i32,
    pub(super) spell: Option<K>,
    pub(super) fireball: bool,
    pub(super) sx: i32,
    pub(super) sy: i32,
    pub(super) lsx: i32,
    pub(super) lsy: i32,
    pub(super) dx: i32,
    pub(super) dy: i32,
    pub(super) range: i32,
    pub(super) sayhit: bool,
    pub(super) saymiss: bool,
    pub(super) forcemiss: bool,
    pub(super) gas_hit: bool,
    /// The hero's ray broke the door of a shop.
    pub(super) shopdamage: bool,
    pub(super) drawn: RayDraw,
}

/// Whether the loop goes on.
#[derive(PartialEq, Eq)]
pub(super) enum Flow {
    Go,
    Stop,
}

impl Ray {
    /// The ray at its start: `fltyp` C's `zaptype(type)`, `hdmgtype` the
    /// kind that is drawn.
    fn new(
        (kind, nd, fltyp, hdmgtype): (i32, i32, i32, i32),
        at: Coord,
        (dx, dy): (i32, i32),
        range: i32,
        (sayhit, saymiss, forcemiss): (bool, bool, bool),
    ) -> Self {
        let (sx, sy) = (at.x as i32, at.y as i32);
        Ray {
            kind,
            nd,
            fltyp,
            damgtype: fltyp % 10,
            hdmgtype,
            spell: is_hero_spell(kind).then(|| K(K::SPE_MAGIC_MISSILE.0 + (fltyp % 10) as u16)),
            fireball: kind == zt_spell(ZT_FIRE),
            sx,
            sy,
            lsx: sx,
            lsy: sy,
            dx,
            dy,
            range,
            sayhit,
            saymiss,
            forcemiss,
            gas_hit: false,
            shopdamage: false,
            drawn: Vec::new(),
        }
    }
}

impl SimulationWorld {
    /// C `dobuzz` (zap.c:4780): its start, its loop and its end.
    // C: zap.c dobuzz
    pub(super) fn dobuzz_ray(
        &mut self,
        kind: i32,
        nd: i32,
        at: Coord,
        (dx, dy): (i32, i32),
        flags: (bool, bool, bool),
        events: &mut Vec<GameEvent>,
    ) {
        let fltyp = zaptype(kind);
        let hdmgtype = if self.hallucination() {
            self.rn2(6) as i32
        } else {
            fltyp % 10
        };
        if self.plight.uswallow {
            self.buzz_engulfed(kind, nd, fltyp, events);
            return;
        }
        // not modelled: newsym(u.ux, u.uy) for a monster's ray (display)
        let mut range = self.rn1(7, 7);
        if dx == 0 && dy == 0 {
            range = 1;
        }
        let save_bhitpos = self.attack.bhitpos;
        let mut r = Ray::new((kind, nd, fltyp, hdmgtype), at, (dx, dy), range, flags);
        // the ray goes before what it did on its way
        let first = events.len();
        self.buzz_walk(&mut r, events);
        // C tmp_at(DISP_END, 0)
        let squares = std::mem::take(&mut r.drawn);
        events.insert(first, GameEvent::RayDrawn { squares });
        if r.fireball && self.ending.game.is_none() {
            let at = Coord::new_unchecked(r.sx as usize, r.sy as usize);
            let dam = self.d(12, 6) as i32;
            self.explode(at, r.kind, dam, 0, EXPL_FIERY, events);
        }
        if r.shopdamage && self.ending.game.is_none() {
            let verb = match r.damgtype {
                ZT_FIRE => "burn away",
                ZT_COLD => "shatter",
                ZT_ACID => "damage", // a wall rather than a door
                ZT_DEATH => "disintegrate",
                _ => "destroy",
            };
            self.pay_for_damage(verb, false, events);
        }
        self.attack.bhitpos = save_bhitpos;
    }

    /// C `dobuzz` with `u.uswallow` (zap.c:4802): the ray strikes the
    /// engulfer from inside; a monster's ray does nothing.
    // C: zap.c dobuzz
    fn buzz_engulfed(&mut self, kind: i32, nd: i32, fltyp: i32, events: &mut Vec<GameEvent>) {
        if kind < 0 {
            return;
        }
        let Some(ustuck) = self.plight.ustuck else {
            return;
        };
        let (tmp, _otmp) = self.zhitm(ustuck, kind, nd, events);
        let Some(ustuck) = self.plight.ustuck else {
            self.plight.uswallow = false;
            return;
        };
        let fltxt = self.flash_str(fltyp, false);
        let who = self.mon_nam(&self.arena.actors[ustuck]);
        say(
            events,
            &Messages::ray_rips_into(&fltxt, &who, exclam(tmp), self.locale),
        );
        // Using disintegration from the inside only makes a hole...
        if tmp == MAGIC_COOKIE {
            self.arena.actors[ustuck].hp = 0;
        }
        if self.arena.actors[ustuck].hp == 0 {
            self.killed(ustuck, events);
        }
    }

    /// C `dobuzz`'s `while (range-- > 0)` (zap.c:4829).
    // C: zap.c dobuzz
    fn buzz_walk(&mut self, r: &mut Ray, events: &mut Vec<GameEvent>) {
        r.drawn.clear();
        let mut glyph = zapdir_to_glyph(r.dx, r.dy, r.hdmgtype);
        while r.range > 0 {
            r.range -= 1;
            r.lsx = r.sx;
            r.sx += r.dx;
            r.lsy = r.sy;
            r.sy += r.dy;
            let here = isok(r.sx, r.sy);
            let Some(c) = here.filter(|c| !matches!(self.level.get_tile(*c), Tile::Stone)) else {
                if self.buzz_bounce(r, &mut glyph, events) == Flow::Stop {
                    break;
                }
                continue;
            };
            if self.buzz_step(r, c, glyph, events) == Flow::Stop {
                break;
            }
            let tile = self.level.get_tile(c);
            let bounces = !zap_pos(tile) || (closed_door(tile) && r.range >= 0);
            if bounces && self.buzz_bounce(r, &mut glyph, events) == Flow::Stop {
                break;
            }
        }
    }

    /// One square of C `dobuzz`'s loop (zap.c:4835-4993): it is drawn, the
    /// floor takes the ray, then a monster or the hero there.
    // C: zap.c dobuzz
    fn buzz_step(&mut self, r: &mut Ray, c: Coord, glyph: u8, events: &mut Vec<GameEvent>) -> Flow {
        let mut mon = self.m_at(c);
        if self.cansee(c) {
            // reveal/unreveal invisible monsters before tmp_at()
            match mon {
                Some(m) if !self.canspotmon(&self.arena.actors[m]) => self.map_invisible(c),
                Some(_) => {}
                None => {
                    self.unmap_invisible(c);
                }
            }
            let last = isok(r.lsx, r.lsy).is_some_and(|l| self.cansee(l));
            if zap_pos(self.level.get_tile(c)) || last {
                r.drawn.push((c, glyph));
            }
        }
        // hit() and miss() need gb.bhitpos to match the target
        self.attack.bhitpos = Some(c);
        r.gas_hit = r.damgtype == ZT_POISON_GAS;
        if !r.fireball && !r.gas_hit {
            r.range += self.zap_over_floor(c, r.kind, &mut r.shopdamage, true, None, events);
            // zap with fire -> melt ice -> drown monster
            mon = self.m_at(c);
        }
        if let Some(mon) = mon {
            if r.fireball {
                return Flow::Stop;
            }
            if r.kind >= 0 {
                self.arena.actors[mon].mon.mstrategy &= !crate::makemon::STRAT_WAITMASK;
            }
            if self.buzz_monster(r, mon, events) == Flow::Stop {
                return Flow::Stop;
            }
        } else if c == self.hero_coord()
            && r.range >= 0
            && self.buzz_hero(r, c, events) == Flow::Stop
        {
            return Flow::Stop; // C zhitu: done() does not return
        }
        // gas that missed or that hit without being reflected leaves a cloud
        if r.gas_hit {
            self.zap_over_floor(c, r.kind, &mut r.shopdamage, true, None, events);
        }
        Flow::Go
    }

    /// C `dobuzz`'s `buzzmonst` (zap.c:4870): the ray hits `mon`, which
    /// reflects it or takes it, or misses.
    // C: zap.c dobuzz
    fn buzz_monster(&mut self, r: &mut Ray, mon: ActorId, events: &mut Vec<GameEvent>) -> Flow {
        let mc = self.arena.actors[mon].coord;
        self.attack.notonhead = Some(mc) != self.attack.bhitpos;
        let mac = self.find_mac(mon);
        if !r.forcemiss && self.zap_hit(mac, r.spell) {
            if let Some(refl) = self.mon_reflects(mon) {
                if self.cansee(mc) {
                    let fltxt = self.flash_str(r.fltyp, false);
                    self.ray_hit(&fltxt, mon, exclam(0), events);
                    // not modelled: shieldeff (display)
                    let who = self.mon_nam(&self.arena.actors[mon]);
                    let what = refl.name(self.locale);
                    say(
                        events,
                        &Messages::ray_reflects_from_mon(&who, what, self.locale),
                    );
                    self.reflector_known(refl);
                    r.gas_hit = false;
                }
                r.dx = -r.dx;
                r.dy = -r.dy;
            } else if self.buzz_strikes(r, mon, events) == Flow::Stop {
                return Flow::Stop;
            }
            r.range -= 2;
        } else {
            let seen = self.canseemon(&self.arena.actors[mon]) && !self.disguised_as_non_mon(mon);
            if r.saymiss || seen {
                let fltxt = self.flash_str(r.fltyp, false);
                self.ray_miss(&fltxt, mon, events);
            }
        }
        Flow::Go
    }

    /// C `mon_reflects(mon, str)`'s `makeknown` of what it names.
    pub(crate) fn reflector_known(&mut self, refl: nethacked_i18n::Reflector) {
        use nethacked_data::ItemKindId as K;
        match refl {
            nethacked_i18n::Reflector::Shield => self.makeknown(K::SHIELD_OF_REFLECTION),
            nethacked_i18n::Reflector::Amulet => self.makeknown(K::AMULET_OF_REFLECTION),
            _ => {}
        }
    }

    /// C `dobuzz` (zap.c:4882-4950): `zhitm` strikes `mon`; a Rider and
    /// Death shrug off what would kill them; the rest dies or is told.
    // C: zap.c dobuzz
    fn buzz_strikes(&mut self, r: &mut Ray, mon: ActorId, events: &mut Vec<GameEvent>) -> Flow {
        let mon_could_move = self.arena.actors[mon].mon.mcanmove;
        let (tmp, otmp) = self.zhitm(mon, r.kind, r.nd, events);
        let ptr = self.mdat(mon).cloned();
        if ptr.as_ref().is_some_and(mondata::is_rider) && r.kind.abs() == zt_breath(ZT_DEATH) {
            self.rider_reintegrates(r, mon, events);
            let m = &mut self.arena.actors[mon];
            m.hp = m.max_hp;
            return Flow::Stop;
        }
        if ptr.as_ref().and_then(|d| d.id) == Some(M::DEATH) && r.damgtype == ZT_DEATH {
            if self.canseemon(&self.arena.actors[mon]) {
                let fltxt = self.flash_str(r.fltyp, false);
                self.ray_hit(&fltxt, mon, ".", events);
                let who = self.ray_monnam(mon);
                let blast = r.kind == zt_breath(ZT_DEATH);
                for line in Messages::death_absorbs(&who, blast, self.locale) {
                    say(events, &line);
                }
            }
            return Flow::Stop;
        }
        if tmp == MAGIC_COOKIE {
            let fltxt = self.flash_str(r.fltyp, false);
            self.disintegrate_mon(mon, r.kind, &fltxt, events);
        } else if self.arena.actors[mon].hp == 0 {
            self.buzz_kills(r, mon, events);
        } else {
            self.buzz_wounds(r, mon, tmp, otmp, mon_could_move, events);
        }
        Flow::Go
    }

    /// C `dobuzz` (zap.c:4887-4900): a Rider's body comes back.
    fn rider_reintegrates(&mut self, r: &Ray, mon: ActorId, events: &mut Vec<GameEvent>) {
        if !self.canseemon(&self.arena.actors[mon]) {
            return;
        }
        let fltxt = self.flash_str(r.fltyp, false);
        self.ray_hit(&fltxt, mon, ".", events);
        let who = self.ray_monnam(mon);
        let (eyes, one) = self.eyes_word();
        for line in Messages::rider_reintegrates(&who, &eyes, one, self.locale) {
            say(events, &line);
        }
    }

    /// C `dobuzz` (zap.c:4915-4931): the ray killed `mon`.
    fn buzz_kills(&mut self, r: &Ray, mon: ActorId, events: &mut Vec<GameEvent>) {
        if r.kind < 0 {
            // mon has just been killed by another monster
            let fltxt = self.flash_str(r.fltyp, false);
            let how = KilledHow::Attack(nethacked_types::DamageType::RandomBreath);
            self.monkilled(mon, Some(&fltxt), how, events);
        } else {
            let mut xkflags = XKILL_GIVEMSG;
            // fire leaves no corpse of a paper or straw golem
            if r.damgtype == ZT_FIRE && self.mdat(mon).is_some_and(mondata::completelyburns) {
                xkflags |= XKILL_NOCORPSE;
            }
            self.xkilled(mon, xkflags, events);
        }
    }

    /// C `dobuzz` (zap.c:4932-4948): `mon` lives; it is told hit, or its
    /// armor that the ray destroyed; it falls asleep or wakes.
    fn buzz_wounds(
        &mut self,
        r: &Ray,
        mon: ActorId,
        tmp: i32,
        otmp: Option<nethacked_arena::ItemId>,
        mon_could_move: bool,
        events: &mut Vec<GameEvent>,
    ) {
        match otmp {
            None => {
                if r.sayhit || self.canseemon(&self.arena.actors[mon]) {
                    let fltxt = self.flash_str(r.fltyp, false);
                    self.ray_hit(&fltxt, mon, exclam(tmp), events);
                }
            }
            Some(otmp) => {
                // some armor was destroyed; no damage done
                if self.canseemon(&self.arena.actors[mon]) {
                    let who = self.ray_monnam(mon);
                    let what = self.distant_name(otmp, nethacked_i18n::objnam::xname);
                    say(
                        events,
                        &Messages::mon_item_disintegrated(&who, &what, self.locale),
                    );
                }
                self.m_useup(mon, otmp, events);
            }
        }
        if mon_could_move && !self.arena.actors[mon].mon.mcanmove {
            self.slept_monst(mon, events);
        }
        if r.damgtype != ZT_SLEEP {
            self.wakeup(mon, r.kind >= 0, events);
        }
    }

    /// C `dobuzz` at the hero's square (zap.c:4958-4993). Stop when the ray
    /// killed her: C's `done` does not return.
    // C: zap.c dobuzz
    fn buzz_hero(&mut self, r: &mut Ray, c: Coord, events: &mut Vec<GameEvent>) -> Flow {
        self.nomul();
        if let Some(steed) = self.usteed() {
            if self.rn2(3) == 0 && self.mon_reflects(steed).is_none() {
                return self.buzz_monster(r, steed, events);
            }
        }
        let uac = self.arena.actors[self.player_id].ac; // C u.uac
        if !r.forcemiss && self.zap_hit(uac, None) {
            r.range -= 2;
            let fltxt = self.flash_str(r.fltyp, false);
            say(events, &Messages::ray_hits_you(&fltxt, self.locale));
            if self.h_or_e(Prop::Reflecting) {
                if !self.blind() {
                    self.ureflects("But %s reflects from your %s!", Some("it"), events);
                } else {
                    say(events, Messages::ray_not_affected(self.locale));
                }
                self.monstseesu(M_SEEN_REFL);
                r.dx = -r.dx;
                r.dy = -r.dy;
                r.gas_hit = false;
            } else {
                // flash_str here only used for killer; suppress hallucination
                let fltxt = self.flash_str(r.fltyp, true);
                self.zhitu(r.kind, r.nd, &fltxt, c, events);
                if self.ending.game.is_some() {
                    return Flow::Stop;
                }
                self.monstunseesu(M_SEEN_REFL);
            }
        } else if !self.blind() {
            let fltxt = self.flash_str(r.fltyp, false);
            say(events, &Messages::ray_whizzes_by(&fltxt, self.locale));
        } else if r.damgtype == ZT_LIGHTNING {
            let arm = self.body_part(self.player_id, Part::Arm);
            say(events, &Messages::arm_tingles(arm, self.locale));
        }
        if r.damgtype == ZT_LIGHTNING {
            let duration = self.d(r.nd.max(0) as u32, 50);
            self.flashburn(i64::from(duration), true, events);
        }
        self.stop_occupation(events);
        self.nomul();
        Flow::Go
    }
}
