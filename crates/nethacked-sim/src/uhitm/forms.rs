//! The blows of a hero who has taken a form (C uhitm.c `hmonas`): every
//! attack of the form in turn, by its kind.

use nethacked_arena::{ActorId, ItemId};
use nethacked_types::{Attack, AttackType as At, DamageType as Ad, ItemClass};

use crate::events::GameEvent;
use crate::mhitu::getmattk::{NATTK, NO_ATTK};
use crate::mon_types::MAttk;
use crate::weapon::{is_ammo, is_launcher, is_missile, is_weptool};
use crate::world::SimulationWorld;

/// The local variables of `hmonas` that go from one attack to the next.
pub(super) struct FormBlows {
    pub(super) i: usize,
    pub(super) mattk: Attack,
    pub(super) sum: [MAttk; NATTK],
    /// What met the target, for its `passive`.
    pub(super) weapon: Option<ItemId>,
    /// The next weapon attack is the alternate weapon's.
    altwep: bool,
    weapon_used: bool,
    pub(super) odd_claw: bool,
    pub(super) multi_claw: bool,
    multi_weap: bool,
    pub(super) attknum: u32,
    /// C `gt.twohits`.
    twohits: u8,
    bloodthirsty: bool,
}

/// How an attack of `hmonas` ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Step {
    /// C `continue`: no counter-attack.
    Next,
    /// C `break`: the target answers.
    Answer,
    /// C `goto passivedone` with no attack left.
    Done,
}

impl SimulationWorld {
    /// C `hmonas(mon)`: the hero attacks as the monster whose form she has.
    // C: uhitm.c hmonas
    pub(super) fn hmonas(
        &mut self,
        mon: ActorId,
        bloodthirsty: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        // not used here but umpteen mhitm_ad_xxxx() need this
        let near = self.m_next2u(mon);
        self.attack.vis = self.canseemon(&self.arena.actors[mon]) || near;
        let mut f = self.form_blows(mon, bloodthirsty);
        self.attack.skipdrin = false; // see mattackm(mhitm.c)
        for i in 0..NATTK {
            // target might have been knocked back so no longer in range, or an
            // engulfing vampshifted fog cloud killed and reverted to vampire
            // that's placed at another spot
            if self.ending.game.is_some() || (i > 0 && !self.still_aimed_at(mon)) {
                break;
            }
            (f.i, f.weapon) = (i, None);
            f.mattk = self.getmattk(self.player_id, mon, i, &f.sum).0;
            let brain = f.mattk.at == At::Tentacle && f.mattk.ad == Ad::DrainInt;
            if self.attack.skipdrin && brain {
                continue;
            }
            let step = self.form_attack(&mut f, mon, events);
            if step == Step::Next {
                continue;
            }
            if step == Step::Answer && self.form_is_answered(&mut f, mon, events) {
                break;
            }
            // when using dual weapons, cursed secondary weapon doesn't weld,
            // it gets dropped; do the same when multiple AT_WEAP attacks
            // simulate twoweap
            let second = self.uswapwep().filter(|o| f.weapon == Some(*o));
            if second.is_some_and(|o| self.arena.items[o].buc == nethacked_types::Buc::Cursed) {
                self.drop_uswapwep(events);
                break; // don't proceed with additional attacks
            }
            // no extra attacks if the target has died, if no longer a monster
            // or if paralyzed while attacking, i.e. floating eye
            if step == Step::Done
                || self.deadmonster(mon)
                || !self.hero.upolyd()
                || self.hero_helpless()
            {
                break;
            }
        }
        self.attack.vis = false; // reset
        !self.deadmonster(mon)
    }

    /// The start of `hmonas`: with just one touch/claw/weapon attack, both
    /// rings matter; with more than one, alternate right and left when
    /// checking whether silver ring causes successful hit.
    // C: part of uhitm.c hmonas
    fn form_blows(&self, mon: ActorId, bloodthirsty: bool) -> FormBlows {
        let sum = [MAttk::MISS; NATTK];
        let kinds = (0..NATTK).map(|i| self.getmattk(self.player_id, mon, i, &sum).0.at);
        let hands = |at: &At| matches!(at, At::Weapon | At::Claw | At::Touch);
        FormBlows {
            i: 0,
            mattk: NO_ATTK,
            sum,
            weapon: None,
            altwep: false,
            weapon_used: false,
            odd_claw: true,
            multi_claw: kinds.clone().filter(hands).count() > 1,
            multi_weap: kinds.filter(|at| *at == At::Weapon).count() > 1,
            attknum: 0,
            twohits: 0,
            bloodthirsty,
        }
    }

    /// One attack of `hmonas`, by its kind; a claw, a lich's touch or the
    /// magic of a small one uses the weapon that is in hand.
    // C: part of uhitm.c hmonas
    fn form_attack(
        &mut self,
        f: &mut FormBlows,
        mon: ActorId,
        events: &mut Vec<GameEvent>,
    ) -> Step {
        let mlet = self.youmonst_data().map_or(' ', |d| d.glyph);
        let armed = self.uwep().is_some() && !f.weapon_used;
        match f.mattk.at {
            At::Weapon => self.form_weapon(f, mon, events),
            At::Claw if armed && !self.cantwield() => self.form_weapon(f, mon, events),
            At::Claw | At::Touch if armed && mlet == 'L' => self.form_weapon(f, mon, events),
            At::Kick if self.mtrapped_in_pit(self.player_id) => Step::Next,
            At::Claw | At::Touch | At::Kick | At::Bite | At::Sting | At::Butt | At::Tentacle => {
                self.form_body(f, mon, events)
            }
            At::Hug => self.form_hug(f, mon, events),
            At::Explode => self.form_explodes(f, mon, events), // automatic hit if next to
            At::Engulf => self.form_engulfs(f, mon, events),
            // No check for uwep; if wielding nothing we want to do the normal
            // 1-2 points bare hand damage
            At::Magic if matches!(mlet, 'k' | 'o' | 'G') && !f.weapon_used => {
                self.form_weapon(f, mon, events)
            }
            // avoid passive attacks from enemy
            At::Magic | At::Passive | At::Boom => Step::Next,
            At::Breath | At::Spit | At::Gaze => Step::Answer, // all done using #monster command
        }
    }

    /// The target answers the attack, and may be knocked back by it. Whether
    /// it was.
    // C: part of uhitm.c hmonas
    fn form_is_answered(
        &mut self,
        f: &mut FormBlows,
        mon: ActorId,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let sum = f.sum[f.i];
        let died = sum == MAttk::DEF_DIED;
        let hit = sum != MAttk::MISS;
        self.passive(mon, f.weapon, hit, !died, f.mattk.at, false, events);
        if self.arena.actors.get(mon).is_none() || self.ending.game.is_some() {
            return true;
        }
        let (me, mattk) = (self.player_id, f.mattk);
        self.mhitm_knockback(me, mon, &mattk, &mut f.sum[f.i], f.weapon_used, events)
    }

    /// Whether the weapon attack after this one is the alternate weapon's:
    /// both are weapons for one hand, there is no shield, and she can bear
    /// it.
    // C: part of uhitm.c hmonas
    fn form_alternates(&self) -> bool {
        let wep = |id: Option<ItemId>| {
            id.and_then(|id| self.weapon_obj(id)).filter(|w| {
                (w.class == ItemClass::Weapon || is_weptool(w.class, w.skill)) && !w.bimanual
            })
        };
        let (Some(_), Some(swap)) = (wep(self.uwep()), wep(self.uswapwep())) else {
            return false;
        };
        let flies = is_launcher(swap.class, swap.skill)
            || is_ammo(swap.class, swap.skill)
            || is_missile(swap.class, swap.skill);
        let silver = swap.material == nethacked_data::Material::Silver && self.hate_silver();
        let artifact = self.arena.items[swap.id].artifact_id.is_some();
        self.worn.uarms.is_none() && !artifact && !flies && !silver
    }

    /// C `hmonas`'s `use_weapon`: a blow with the weapon in hand, or with the
    /// hand.
    // C: part of uhitm.c hmonas
    fn form_weapon(
        &mut self,
        f: &mut FormBlows,
        mon: ActorId,
        events: &mut Vec<GameEvent>,
    ) -> Step {
        f.odd_claw = !f.odd_claw; // see `form_touches`
        let uwep = self.uwep().and_then(|id| self.weapon_obj(id));
        // if we've already hit with a two-handed weapon, we don't get to make
        // another weapon attack
        let before = f.i.checked_sub(1).map_or(MAttk::MISS, |i| f.sum[i]);
        if f.weapon_used && before != MAttk::MISS && uwep.is_some_and(|w| w.bimanual) {
            return Step::Next;
        }
        f.weapon_used = true;
        // approximate two-weapon mode
        let second = f.altwep && self.uswapwep().is_some();
        if self.form_alternates() {
            f.altwep = !f.altwep; // toggle for next attack
        }
        let slot = |w: &Self| if second { w.uswapwep() } else { w.uwep() };
        let weapon = slot(self);
        if f.multi_weap {
            f.twohits += 1;
        }
        let as_weapon = Attack {
            at: At::Weapon,
            ..f.mattk
        };
        let blow = (&as_weapon, weapon);
        let mut swing = self.swing(mon, blow, &mut f.attknum, f.twohits, events);
        (swing.uattk, swing.bloodthirsty) = (f.mattk, f.bloodthirsty);
        let mut dhit = swing.hits() || self.plight.uswallow;
        let survived = self.known_hitum(mon, weapon, &mut dhit, swing, events);
        // the slot might now be empty if the weapon was destroyed during the
        // hit; no need to go beyond no-gloves to rings; not subject to erosion
        // damage
        f.weapon = match weapon.is_some() {
            true => slot(self),
            false => self.worn.uarmg,
        };
        if !survived {
            // enemy dead, before any special abilities used
            f.sum[f.i] = MAttk::DEF_DIED;
            return Step::Answer;
        }
        f.sum[f.i] = if dhit { MAttk::HIT } else { MAttk::MISS };
        // might be a worm that gets cut in half; if so, early return
        if !self.still_aimed_at(mon) {
            return Step::Done; // skip additional attacks
        }
        // Do not print "You hit" message; known_hitum already did it.
        if dhit && !matches!(f.mattk.ad, Ad::Spell | Ad::Phys) {
            f.sum[f.i] = self.damageum(mon, &f.mattk, 0, events);
        }
        Step::Answer
    }
}
