//! C explode.c `explode`: its start, the 3x3 mask, the sound and the
//! monsters the blast strikes; `explosionmask`.

use nethacked_arena::{ActorId, MApType};
use nethacked_data::attack_tables::EXPLOSION;
use nethacked_data::symbols::cmap;
use nethacked_data::{mondata, ItemKindId as K, ObjIdx, Prop, RoleId, WandDir};
use nethacked_i18n::grammar::s_suffix;
use nethacked_i18n::Messages;
use nethacked_types::{Coord, DamageType, ItemClass};

use super::{BURNING_OIL, MON_EXPLODE, TRAP_EXPLODE};
use crate::events::GameEvent;
use crate::mdeath::{KilledHow, XKILL_GIVEMSG, XKILL_NOCONDUCT, XKILL_NOCORPSE, XKILL_NOMSG};
use crate::monmove::isok;
use crate::ray::{c_oclass, PHYS_EXPL_TYPE};
use crate::world::{say, SimulationWorld};

/// C `EXPL_NONE` (explode.c:18): nothing resists.
const EXPL_NONE: u8 = 0;
/// C `EXPL_MON` (explode.c:19): the monster there resists.
const EXPL_MON: u8 = 1;
/// C `EXPL_HERO` (explode.c:20): the hero there resists.
pub(super) const EXPL_HERO: u8 = 2;
/// C `EXPL_SKIP` (explode.c:21): off the map.
const EXPL_SKIP: u8 = 4;

/// The state of one C `explode` call.
pub(super) struct Boom {
    pub(super) at: Coord,
    pub(super) kind: i32,
    pub(super) dam: i32,
    /// C `damu`, the hero's share.
    pub(super) damu: i32,
    pub(super) olet: i32,
    /// C `exploding_wand_typ`.
    pub(super) wand_typ: Option<K>,
    /// C `mdef`: the one monster the hero is blamed for.
    pub(super) mdef: Option<ActorId>,
    pub(super) inside_engulfer: bool,
    pub(super) grabbed: bool,
    /// C `grabbing` and `grabxy`.
    pub(super) grabbing: Option<Coord>,
    pub(super) you_exploding: bool,
    pub(super) adtyp: DamageType,
    /// C `str`, the name of the blast in its messages.
    pub(super) str: String,
    /// C `unmorphed_str` with its " explosion": the blast of a shapeshifter by
    /// the shape it had, in the lines that name it.
    pub(super) unmorphed: Option<String>,
    pub(super) mask: [[u8; 3]; 3],
    /// C `expltype`, the colour of the blast.
    pub(super) expltype: i32,
    /// C `uhurt`: 0 unhurt, 1 items damaged, 2 she and her items damaged.
    pub(super) uhurt: u8,
    /// The hero's blast broke the door of a shop.
    pub(super) shopdamage: bool,
}

impl Boom {
    /// The square `i`, `j` of the mask; the middle can be one off the map (-1 wraps).
    fn square(&self, i: usize, j: usize) -> Coord {
        let near = |c: usize, i: usize| c.wrapping_add(i).wrapping_sub(1);
        Coord::new_unchecked(near(self.at.x, i), near(self.at.y, j))
    }

    /// C `unmorphed_str ? s_suffix(unmorphed_str) : str` and its suffix.
    pub(super) fn told(&self) -> &str {
        self.unmorphed.as_deref().unwrap_or(&self.str)
    }
}

/// C `explode`'s `switch (abs(type) % 10)` (explode.c:316-347): the kind
/// of damage and the name of the blast.
fn boom_adtyp(kind: i32, olet: i32) -> Option<(DamageType, &'static str)> {
    let wand = olet == c_oclass(ItemClass::Wand);
    Some(match kind.abs() % 10 {
        0 => (DamageType::MagicMissile, "magical blast"),
        1 if olet == BURNING_OIL => (DamageType::Fire, "burning oil"),
        1 if olet == c_oclass(ItemClass::Scroll) => (DamageType::Fire, "tower of flame"),
        1 => (DamageType::Fire, "fireball"),
        2 => (DamageType::Cold, "ball of cold"),
        4 if wand => (DamageType::Disintegrate, "death field"),
        4 => (DamageType::Disintegrate, "disintegration field"),
        5 => (DamageType::Elec, "ball of lightning"),
        6 => (DamageType::DrainStr, "poison gas cloud"),
        7 => (DamageType::Acid, "splash of acid"),
        // impossible("explosion base type %d?")
        _ => return None,
    })
}

/// "gas spore's explosion" from the killer "... morphed into a gas spore":
/// the lines name the shape the hero sees.
// C: part of explode (explode.c)
fn shape_explosion(killer: &str) -> Option<String> {
    let (_, shape) = ["morphed into an ", "morphed into a "]
        .iter()
        .find_map(|s| killer.split_once(s))?;
    Some(format!("{} explosion", s_suffix(shape)))
}

impl SimulationWorld {
    /// [`Self::explode`] with C's `svk.killer.name`, `killer`, that a
    /// `MON_EXPLODE` names the blast and the hero's death with.
    // C: explode.c explode
    #[allow(clippy::too_many_arguments)]
    pub fn explode_as(
        &mut self,
        at: Coord,
        kind: i32,
        dam: i32,
        olet: i32,
        expltype: i32,
        killer: &str,
        events: &mut Vec<GameEvent>,
    ) {
        let Some(mut b) = self.boom_start(at, kind, dam, olet, expltype, killer) else {
            return;
        };
        let visible = self.boom_mask(&mut b);
        self.boom_show(&mut b, visible, events);
        // apply effects to monsters and floor objects first, in case the
        // damage to the hero is fatal and leaves bones
        if dam != 0 {
            for i in 0..3 {
                for j in 0..3 {
                    self.boom_square(&mut b, i, j, events);
                }
            }
        }
        // Do your injury last
        if b.uhurt != 0 {
            self.boom_hero(&b, events);
        }
        if b.shopdamage && self.ending.game.is_none() {
            let verb = match b.adtyp {
                DamageType::Fire => "burn away",
                DamageType::Cold => "shatter",
                DamageType::Disintegrate => "disintegrate",
                _ => "destroy",
            };
            self.pay_for_damage(verb, false, events);
        }
        // explosions are noisy
        let mut noise = (dam * dam).max(50);
        if b.inside_engulfer {
            noise = (noise + 3) / 4;
        }
        self.wake_nearto(at, noise, events);
    }

    /// C `explode`'s start (explode.c:224-348): the kind and the name of
    /// the blast, who holds whom; `None` for a kind C finds impossible.
    fn boom_start(
        &mut self,
        at: Coord,
        kind: i32,
        dam: i32,
        olet: i32,
        expltype: i32,
        killer: &str,
    ) -> Option<Boom> {
        let you_exploding = olet == MON_EXPLODE && kind >= 0;
        let (kind, damu, wand_typ) = self.boom_olet(kind, dam, olet);
        // hero gets credit/blame for killing this monster, not others
        let mdef = if expltype < 0 { self.m_at(at) } else { None };
        // if hero is engulfed and caused the explosion, only hero and
        // engulfer will be affected
        let inside_engulfer = self.plight.uswallow && kind >= 0;
        let (mut grabbed, mut grabbing) = (false, None);
        if let Some(st) = self.plight.ustuck.filter(|_| !self.plight.uswallow) {
            let sticks = self.youmonst_data().is_some_and(crate::mdeath::sticks);
            if self.hero.polymorph.is_some() && sticks {
                grabbing = Some(self.arena.actors[st].coord);
            } else {
                grabbed = true;
            }
        }
        let mut str = (olet == MON_EXPLODE && !you_exploding).then(|| killer.to_string());
        // not modelled: do_hallu, rndmonnam's names for a hallucinating
        // hero, do_name.c, which no lane ports (reported)
        let adtyp = if kind == PHYS_EXPL_TYPE {
            DamageType::Phys
        } else {
            let (adtyp, adstr) = boom_adtyp(kind, olet)?;
            str.get_or_insert_with(|| adstr.to_string());
            adtyp
        };
        let str = str.unwrap_or_default();
        let monster = olet == MON_EXPLODE && !you_exploding;
        let unmorphed = monster.then(|| shape_explosion(killer)).flatten();
        let (mask, uhurt) = ([[0; 3]; 3], 0);
        Some(Boom {
            at,
            kind,
            dam,
            damu,
            olet,
            wand_typ,
            mdef,
            inside_engulfer,
            grabbed,
            grabbing,
            you_exploding,
            adtyp,
            str,
            unmorphed,
            mask,
            expltype,
            uhurt,
            shopdamage: false,
        })
    }

    /// C `explode`'s object class (explode.c:224-264): a wand's retributive
    /// strike takes its ray's kind, and the role cuts the hero's damage;
    /// what `zap_over_floor` is told exploded.
    fn boom_olet(&self, kind: i32, dam: i32, olet: i32) -> (i32, i32, Option<K>) {
        if olet != c_oclass(ItemClass::Wand) {
            let wand_typ = match olet {
                o if o == BURNING_OIL => Some(K::POT_OIL),
                o if o == c_oclass(ItemClass::Scroll) => Some(K::SCR_FIRE),
                _ => None,
            };
            // a trap is hardcoded to a generic magic explosion
            return (if olet == TRAP_EXPLODE { 0 } else { kind }, dam, wand_typ);
        }
        let (mut kind, mut wand_typ) = (kind, None);
        if kind < 0 {
            let otyp = -kind;
            wand_typ = ObjIdx::from_c_otyp(otyp as u16).and_then(ObjIdx::kind);
            let def = wand_typ.and_then(|k| self.ruleset.item_by_id(k));
            let ray = def.is_some_and(|d| d.wand_dir == Some(WandDir::Ray));
            let dig_or_sleep = matches!(wand_typ, Some(K::WAN_DIGGING | K::WAN_SLEEP));
            let first = i32::from(K::WAN_MAGIC_MISSILE.obj_index().c_otyp());
            // impossible("explode: wand has bad zap type (%d).") gives 0
            let zap = Some(otyp - first).filter(|t| ray && !dig_or_sleep && (0..=9).contains(t));
            kind = zap.unwrap_or(0);
        }
        // not modelled: PM_CLERIC, a role this build has not
        let damu = if self.role_is(RoleId::Monk) || self.role_is(RoleId::Wizard) {
            dam / 5
        } else if self.role_is(RoleId::Healer) || self.role_is(RoleId::Knight) {
            dam / 2
        } else {
            dam
        };
        (kind, damu, wand_typ)
    }

    /// C `explode`'s `explmask` (explode.c:350-382): who resists on each
    /// square; an unseen monster is remembered. Whether the hero sees any.
    fn boom_mask(&mut self, b: &mut Boom) -> bool {
        let mut visible = false;
        for (i, row) in b.mask.iter_mut().enumerate() {
            for (j, cell) in row.iter_mut().enumerate() {
                let xx = b.at.x as i32 + i as i32 - 1;
                let yy = b.at.y as i32 + j as i32 - 1;
                let Some(c) = isok(xx, yy) else {
                    *cell = EXPL_SKIP;
                    continue;
                };
                *cell = EXPL_NONE;
                if self.hero_coord() == c {
                    *cell = self.explosionmask(self.player_id, b.adtyp, b.olet);
                }
                // not modelled: u.usteed (M7)
                let mtmp = self.m_at(c).filter(|&m| self.arena.actors[m].hp > 0);
                if let Some(m) = mtmp {
                    *cell |= self.explosionmask(m, b.adtyp, b.olet);
                    if self.cansee(c) && !self.canspotmon(&self.arena.actors[m]) {
                        self.map_invisible(c);
                    }
                } else {
                    self.unmap_invisible(c);
                }
                visible |= self.cansee(c);
            }
        }
        visible
    }

    /// C `explode`'s `tmp_at` of the blast (explode.c:388-438): each square
    /// on the map, with its part of `explosion[3][3]`. Not modelled: the
    /// shield effect of `flags.sparkle`, which ends on the same blast (M8).
    fn boom_drawn(&self, b: &Boom) -> GameEvent {
        let mut squares = Vec::new();
        for (i, (mask, glyphs)) in b.mask.iter().zip(EXPLOSION).enumerate() {
            for (j, (&m, glyph)) in mask.iter().zip(glyphs).enumerate() {
                if m == EXPL_SKIP {
                    continue;
                }
                let part = glyph - cmap::S_expl_tl;
                squares.push((b.square(i, j), part as u8));
            }
        }
        GameEvent::ExplosionDrawn {
            expltype: b.expltype as u8,
            squares,
        }
    }

    /// C `explode`'s show and sound (explode.c:384-453): an unseen blast
    /// is heard; else "Boom!".
    fn boom_show(&mut self, b: &mut Boom, visible: bool, events: &mut Vec<GameEvent>) {
        let mut didmsg = false;
        if visible {
            // Start the explosion
            events.push(self.boom_drawn(b));
        } else {
            if b.olet == MON_EXPLODE || b.olet == TRAP_EXPLODE {
                b.str = "explosion".into();
            }
            if !self.deaf() && b.olet != c_oclass(ItemClass::Scroll) {
                // not modelled: Soundeffect(se_blast, 75) (sound)
                if let Some(hear) = self.you_hear() {
                    say(events, &Messages::a_blast(hear, self.locale));
                }
                didmsg = true;
            }
        }
        if !self.deaf() && !didmsg {
            say(events, Messages::boom(self.locale));
        }
    }

    /// One square of C `explode`'s blast (explode.c:458-500): the hero is
    /// hurt there, the floor takes it, then the monster there.
    fn boom_square(&mut self, b: &mut Boom, i: usize, j: usize, events: &mut Vec<GameEvent>) {
        let mask = b.mask[i][j];
        if mask == EXPL_SKIP {
            return;
        }
        let c = b.square(i, j);
        if self.hero_coord() == c {
            b.uhurt = if mask & EXPL_HERO != 0 { 1 } else { 2 };
            // a hero who explodes in a polyform leaves her gear unharmed
            if !self.attack.mon_moving && b.you_exploding {
                b.uhurt = 0;
            }
        } else if b.inside_engulfer {
            // for inside_engulfer, only <u.ux,u.uy> is affected
            return;
        }
        // Affect the floor unless the player caused the explosion from
        // inside their engulfer.
        let hero_inside = self.plight.uswallow && !self.attack.mon_moving;
        if !hero_inside {
            self.zap_over_floor(c, b.kind, &mut b.shopdamage, false, b.wand_typ, events);
        }
        // not modelled: u.usteed (M7)
        if let Some(mtmp) = self.m_at(c) {
            self.boom_strikes(b, mtmp, c, mask, events);
        }
    }

    /// C `explode` (explode.c:500-550): the blast strikes `mtmp` at `c`.
    fn boom_strikes(
        &mut self,
        b: &mut Boom,
        mtmp: ActorId,
        c: Coord,
        mask: u8,
        events: &mut Vec<GameEvent>,
    ) {
        if self.engulfing_u(mtmp) {
            self.engulfer_explosion_msg(b.adtyp, b.olet, events);
        } else if self.cansee(c) {
            if self.arena.actors[mtmp].mon.m_ap_type != MApType::Nothing {
                self.seemimic(mtmp, events);
            }
            let name = self.ray_monnam(mtmp);
            say(
                events,
                &Messages::caught_in_explosion(&name, b.told(), self.locale),
            );
        }
        let itemdmg = self.destroy_items(mtmp, b.adtyp, b.dam, events);
        if b.adtyp == DamageType::Fire {
            self.burnarmor(mtmp, events);
            // not modelled: ignite_items(mtmp->minvent) (M7)
        }
        let mut mdam = 0;
        if mask & EXPL_MON != 0 {
            // damage from burning items is not of the blast's type: ignored
            // for golemeffects (explode.c:518-524)
            self.golemeffects(mtmp, b.adtyp, b.dam, events);
        } else {
            // resist with 0 and do the damage here, to tell it first
            mdam = b.dam;
            if self.resist(mtmp, b.olet, 0, 0, events) {
                if self.cansee(c) || b.inside_engulfer {
                    let name = self.ray_monnam(mtmp);
                    say(
                        events,
                        &Messages::resists_explosion(&name, b.told(), self.locale),
                    );
                }
                mdam = (b.dam + 1) / 2;
            }
            // a grabber reaching into the hero's spot is hit twice
            let next2u = crate::props::effects::dist2(self.hero_coord(), b.at) <= 2;
            if b.grabbed && self.plight.ustuck == Some(mtmp) && next2u {
                mdam *= 2;
            }
            // resisting the opposite element makes it more vulnerable
            if self.resists_elem(mtmp, Prop::ColdRes) && b.adtyp == DamageType::Fire
                || self.resists_elem(mtmp, Prop::FireRes) && b.adtyp == DamageType::Cold
            {
                mdam *= 2;
            }
        }
        let m = &mut self.arena.actors[mtmp];
        m.hp = (i64::from(m.hp) - i64::from(mdam + itemdmg)).max(0) as u32;
        self.boom_kills(b, mtmp, events);
    }

    /// C `explode` (explode.c:551-580): a monster the blast killed dies by
    /// the hero's hand or of the blast; one that lives is angry with her. A
    /// golem the fire burns away turns the rest of the blast into AD_RBRE.
    fn boom_kills(&mut self, b: &mut Boom, mtmp: ActorId, events: &mut Vec<GameEvent>) {
        if self.arena.actors[mtmp].hp > 0 {
            if !self.attack.mon_moving {
                // all affected monsters, even if mdef is set
                self.setmangry(mtmp, true, events);
            }
            return;
        }
        let mdat = self.mdat(mtmp);
        let burns = b.adtyp == DamageType::Fire && mdat.is_some_and(mondata::completelyburns);
        let nonliving = mdat.is_some_and(mondata::nonliving);
        let xkflg = if burns { XKILL_NOCORPSE } else { 0 };
        if !self.attack.mon_moving {
            self.xkilled(mtmp, XKILL_GIVEMSG | xkflg, events);
        } else if b.mdef == Some(mtmp) {
            // mdef killed itself curing its sliming: the hero gets the
            // credit and the blame, but keeps her pacifism
            let m = &self.arena.actors[mtmp];
            if self.cansee(m.coord) || self.canspotmon(m) {
                let how = match (burns, nonliving) {
                    (true, _) => "burned completely",
                    (_, true) => "destroyed",
                    _ => "killed",
                };
                let name = self.ray_monnam(mtmp);
                say(events, &Messages::explosion_kills(&name, how, self.locale));
            }
            self.xkilled(mtmp, XKILL_NOMSG | XKILL_NOCONDUCT | xkflg, events);
        } else {
            if burns {
                b.adtyp = DamageType::RandomBreath; // no corpse
            }
            self.monkilled(mtmp, Some(""), KilledHow::Attack(b.adtyp), events);
        }
    }

    /// C `explosionmask(m, adtyp, olet)` (explode.c:26): `EXPL_HERO` or
    /// `EXPL_MON` when `m` resists a blast of `adtyp`.
    // C: explode.c explosionmask
    fn explosionmask(&self, m: ActorId, adtyp: DamageType, olet: i32) -> u8 {
        use DamageType as D;
        let wand = olet == c_oclass(ItemClass::Wand);
        let dead_or_demon =
            |d: &nethacked_data::MonsterDef| mondata::nonliving(d) || mondata::is_demon(d);
        if m == self.player_id {
            let res = match adtyp {
                D::MagicMissile => self.antimagic(),
                D::Fire => self.fire_resistance(),
                D::Cold => self.cold_resistance(),
                D::Disintegrate if wand => self.youmonst_data().is_some_and(dead_or_demon),
                D::Disintegrate => self.disint_resistance(),
                D::Elec => self.shock_resistance(),
                D::DrainStr => self.poison_resistance(),
                D::Acid => self.acid_resistance(),
                // AD_PHYS, and impossible("explosion type %d?")
                _ => false,
            };
            return if res { EXPL_HERO } else { EXPL_NONE };
        }
        let res = match adtyp {
            D::MagicMissile => self.resists_magm(m),
            D::Fire => self.resists_elem(m, Prop::FireRes),
            D::Cold => self.resists_elem(m, Prop::ColdRes),
            D::Disintegrate if wand => {
                self.mdat(m).is_some_and(dead_or_demon) || self.is_vampshifter(m)
            }
            D::Disintegrate => self.resists_elem(m, Prop::DisintRes),
            D::Elec => self.resists_elem(m, Prop::ShockRes),
            D::DrainStr => self.resists_elem(m, Prop::PoisonRes),
            D::Acid => self.resists_elem(m, Prop::AcidRes),
            _ => false,
        };
        if res {
            EXPL_MON
        } else {
            EXPL_NONE
        }
    }
}
