//! The hero's melee (C `uhitm.c`).

use nethacked_arena::{ActorId, ActorRecord, ItemId};
use nethacked_core::combat::{
    attack_hits, ordinary_hero_attribute_hit_bonus, ordinary_hero_strength_damage_bonus,
    to_hit_value,
};
use nethacked_i18n::Messages;
use nethacked_types::AttackType as At;

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::weapon::{Target, WeaponObj};
use crate::world::{say, SimulationWorld};
use crate::worm::slice_or_chop;

mod bare_hands;
mod blow_msg;
mod checks;
mod forms;
mod hitmon;
mod hmon;
mod lance;
mod mimic;
mod misc_obj;
mod potion;
mod roll;
mod silver;
mod splash;
mod survived;
mod weapon_hit;

pub(crate) use checks::Shown;
pub(crate) use hitmon::Hmon;
pub(crate) use hmon::Blow;

/// C `struct _hitmon_data`: the fields of a hit the engine has.
#[derive(Debug, Clone)]
pub(crate) struct HitData {
    pub(crate) dmg: i32,
    pub(crate) thrown: Hmon,
    /// C `gt.twohits` of a melee hit: 1 and 2 of two hits, 0 of a single one.
    pub(crate) twohits: u8,
    /// C `dieroll`: the d20 that has already scored a hit.
    pub(crate) dieroll: i32,
    pub(crate) use_weapon_skill: bool,
    pub(crate) train_weapon_skill: bool,
    pub(crate) get_dmg_bonus: bool,
    /// C `hittxt`: the blow said its own line.
    pub(crate) hittxt: bool,
    pub(crate) barehand_silver_rings: bool,
    pub(crate) silvermsg: bool,
    pub(crate) silverobj: bool,
    /// C `dryit`: the wet towel loses some of its wetness.
    pub(crate) dryit: bool,
    pub(crate) lightobj: bool,
    pub(crate) ispoisoned: bool,
    pub(crate) unpoisonmsg: bool,
    pub(crate) needpoismsg: bool,
    pub(crate) poiskilled: bool,
    pub(crate) destroyed: bool,
    /// C `jousting`: 1 a joust, -1 the lance breaks.
    #[allow(dead_code)] // card H1 sets and reads it
    pub(crate) jousting: i32,
    /// C `already_killed`: the blow has seen to the death itself.
    #[allow(dead_code)] // card H1 sets and reads it
    pub(crate) already_killed: bool,
    /// C `doreturn` and `retval`: the hit ends here, whether `mon` lives.
    pub(crate) doreturn: Option<bool>,
    pub(crate) saved_oname: String,
}

impl HitData {
    pub(crate) fn new(blow: Blow<'_>) -> Self {
        let thrown = blow.thrown;
        HitData {
            dmg: 0,
            thrown,
            twohits: if thrown == Hmon::Melee {
                blow.twohits
            } else {
                0
            },
            dieroll: blow.dieroll,
            use_weapon_skill: false,
            train_weapon_skill: false,
            get_dmg_bonus: true,
            hittxt: false,
            barehand_silver_rings: false,
            silvermsg: false,
            silverobj: false,
            dryit: false,
            lightobj: false,
            ispoisoned: false,
            unpoisonmsg: false,
            needpoismsg: false,
            poiskilled: false,
            destroyed: false,
            jousting: 0,
            already_killed: false,
            doreturn: None,
            saved_oname: String::new(),
        }
    }
}

impl SimulationWorld {
    /// The end of `do_attack`: her blows at `mon`. `bloodthirsty`: Stormbringer
    /// overrode confirmation.
    // C: uhitm.c do_attack
    pub(crate) fn hero_attacks(
        &mut self,
        mon: ActorId,
        bloodthirsty: bool,
        events: &mut Vec<GameEvent>,
    ) {
        self.hitum(mon, bloodthirsty, events);
    }

    /// The hero's weapon attack: one hit, or two with two weapons (or a
    /// martial artist's double punch), each answered by the target's
    /// `passive`. Returns whether `mon` lives. Not modelled: Cleaver's
    /// `hitum_cleave` (M7c); `mon_maybe_unparalyze` (M7-35).
    // C: uhitm.c hitum
    fn hitum(&mut self, mon: ActorId, bloodthirsty: bool, events: &mut Vec<GameEvent>) -> bool {
        let wepbefore = self.uwep();
        let secondwep = if self.worn().twoweap() {
            self.uswapwep()
        } else {
            None
        };
        let oldumort = self.ending.umortality;
        let twohits = if self.uwep().is_some() {
            self.worn().twoweap()
        } else {
            self.double_punch()
        };
        let Some(at) = self.arena.actors.get(mon).map(|a| a.coord) else {
            return false;
        };
        let uwep = self.uwep();
        let (mut malive, mhit) =
            self.hitum_one(mon, (uwep, uwep), u8::from(twohits), bloodthirsty, events);
        let wep_was_destroyed = wepbefore.is_some() && self.uwep().is_none();
        self.passive(
            mon,
            self.uwep(),
            mhit,
            malive,
            At::Weapon,
            wep_was_destroyed,
            events,
        );
        // second attack for two-weapon combat or skilled unarmed combat;
        // won't occur if Stormbringer overrode confirmation (assumes
        // Stormbringer is primary weapon), if hero became paralyzed by passive counter-attack, or
        // if hero was killed by passive counter-attack and got life-saved,
        // or if monster was killed or knocked to different location
        let still_there = self.actor_at(at) == Some(mon);
        let stopped = bloodthirsty || self.hero_helpless() || self.ending.umortality > oldumort;
        if twohits && malive && still_there && !stopped && self.ending.game.is_none() {
            // C rolls the second to-hit with uswapwep, two weapons or not
            let roll = self.uswapwep();
            let mhit;
            (malive, mhit) = self.hitum_one(mon, (roll, secondwep), 2, false, events);
            // second passive counter-attack only occurs if second attack hits
            if mhit {
                let gone = secondwep.is_some() && self.uswapwep().is_none();
                self.passive(mon, secondwep, mhit, malive, At::Weapon, gone, events);
            }
        }
        malive
    }

    /// One of `hitum`'s attacks: the to-hit roll with `roll`, then
    /// `known_hitum` with `weapon`. Only the first exercises Dex. Whether
    /// `mon` lives, and whether the blow hit: a swallowed hero always hits.
    // C: uhitm.c hitum
    fn hitum_one(
        &mut self,
        mon: ActorId,
        (roll, weapon): (Option<ItemId>, Option<ItemId>),
        twohits: u8,
        bloodthirsty: bool,
        events: &mut Vec<GameEvent>,
    ) -> (bool, bool) {
        let Some(attacker) = self.arena.actors.get(self.player_id).cloned() else {
            return (false, false);
        };
        let Some(defender) = self.arena.actors.get(mon).cloned() else {
            return (false, false);
        };
        let at = self.attack.bhitpos.unwrap_or(defender.coord);
        let off = twohits == 2;
        events.push(GameEvent::BlowSwung { at, off });
        let roll = roll.and_then(|id| self.weapon_obj(id));
        let weapon = weapon.and_then(|id| self.weapon_obj(id));
        let target = self.weapon_target(mon);
        let target_ac = self.find_mac(mon);
        // knight's chivalry or samurai's giri: once during multiple attacks
        if twohits < 2 {
            self.check_caitiff(mon, events);
        }
        let tmp = self.find_roll_to_hit((mon, attacker.level), target_ac, roll.as_ref(), &target);
        let dieroll = self.rnd(20);
        let mut mhit = attack_hits(dieroll, tmp) || self.plight.uswallow;
        if attack_hits(dieroll, tmp) && twohits < 2 {
            self.exercise(Attr::Dex, true, events);
        }
        let hit = (&attacker, mon, &defender);
        let blow = Blow {
            thrown: Hmon::Melee,
            twohits,
            dieroll: dieroll as i32,
            shot: None,
        };
        if bloodthirsty {
            say(events, Messages::bloodthirsty_blade_attacks(self.locale)); // C known_hitum
        }
        // C missum's `wouldhavehit`: a monk is missing due to the penalty for wearing a suit
        if !mhit && attack_hits(dieroll, tmp + self.role_roll_penalty()) {
            say(events, Messages::armor_is_cumbersome(self.locale));
        }
        let malive = self.known_hitum(hit, weapon.as_ref(), blow, &mut mhit, events);
        (malive, mhit)
    }

    /// The outcome of a rolled attack: a miss, or the hit's damage on the
    /// square the hero aims at (`bhitpos`). Returns whether the target lives.
    // not modelled: the conduct's `weaphit` (conducts, M7)
    // C: uhitm.c known_hitum
    fn known_hitum(
        &mut self,
        (attacker, mon, defender): (&ActorRecord, ActorId, &ActorRecord),
        weapon: Option<&WeaponObj>,
        blow: Blow<'_>,
        mhit: &mut bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        if !*mhit {
            self.push_miss(self.player_id, attacker, mon, defender, events);
            return true;
        }
        let chop = weapon.is_some_and(slice_or_chop); // C remembers it: hmon may destroy the weapon
        let oldhp = self.arena.actors[mon].hp;
        // we hit the monster; be careful: it might die or be knocked into a
        // different location
        let at = self.attack.bhitpos.unwrap_or(defender.coord);
        self.attack.notonhead = self.arena.actors[mon].coord != at;
        let malive = self.hmon(mon, weapon, blow, events);
        if malive {
            self.blow_survived(mon, (at, oldhp), chop, mhit, events);
        }
        malive
    }

    /// The hero's to-hit value against `mon` with `weapon` (`None`: bare
    /// hands): C's base terms the core has (`to_hit_value`, `abon`), the
    /// rings of increase accuracy (`u.uhitinc`), then `hitval` and
    /// `weapon_hit_bonus` for the weapon attack. The other terms are
    /// listed at `to_hit_value`.
    // C: uhitm.c find_roll_to_hit
    fn find_roll_to_hit(
        &mut self,
        (mdef, level): (ActorId, u32),
        target_ac: i32,
        weapon: Option<&WeaponObj>,
        mon: &Target,
    ) -> i32 {
        let mut tmp = to_hit_value(level as i32, self.luck(), 0, 0, target_ac)
            .saturating_add(self.hero_attribute_hit_bonus(level))
            .saturating_add(self.progress.uhitinc)
            .saturating_add(self.roll_to_hit_state(mdef));
        if let Some(w) = weapon {
            tmp += self.hitval(w, mon);
        }
        tmp + self.weapon_hit_bonus(weapon)
    }

    /// C `abon()` for an ordinary hero. C's form branch needs adj_lev and a
    /// separate form-level term; leave that partial path unchanged rather
    /// than applying human bonuses.
    pub(crate) fn hero_attribute_hit_bonus(&self, level: u32) -> i32 {
        if self.hero.upolyd() {
            return 0;
        }
        ordinary_hero_attribute_hit_bonus(self.acurr(Attr::Str), self.acurr(Attr::Dex), level)
    }

    /// C `dbon()`, which returns zero while polymorphed.
    pub(crate) fn hero_strength_damage_bonus(&self) -> i32 {
        if self.hero.upolyd() {
            return 0;
        }
        ordinary_hero_strength_damage_bonus(self.acurr(Attr::Str))
    }
}
