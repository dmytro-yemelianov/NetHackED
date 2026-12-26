//! `#monster`: what the hero's form does (C cmd.c, polyself.c). Her gaze is
//! in `gaze.rs`, hiding in `hide.rs`, the web in `web.rs`.

mod gaze;
mod hide;
mod web;

use nethacked_arena::{ActorId, ItemId};
use nethacked_core::Reply;
use nethacked_data::mondata::{
    can_breathe, hides_under, is_hider, is_mind_flayer, is_unicorn, is_vampire, is_were, mindless,
    telepathic, webmaker,
};
use nethacked_data::{ItemKindId as K, MonsterSound, MonsterSpeciesId as M, WornMask};
use nethacked_i18n::{Messages, PowerLine};
use nethacked_types::{AttackType, DamageType, Direction, Tile, BOLT_LIM};

use crate::attributes::Attr;
use crate::engulf::attacktype_fordmg;
use crate::events::GameEvent;
use crate::mgear::species::attacktype;
use crate::polyself::POLY_MONSTER;
use crate::props::effects::dist2;
use crate::question::Aim;
use crate::question::ItemsAsk;
use crate::ray::bz_ofs_ad;
use crate::sight::UTrapType;
use crate::throw::Shot;
use crate::world::{say, SimulationWorld};

/// What her form does, in C's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Power {
    Breathe,
    Spit,
    Remove,
    Gaze,
    Summon,
    Hide,
    SpinWeb,
    MindBlast,
    /// Any of the powers which `domonability` works itself.
    Other,
}

impl SimulationWorld {
    /// C `domonability()`: the hero uses what her form can do. The command
    /// spends its time here, or in the answer to what it asks.
    // C: cmd.c domonability
    pub(crate) fn domonability(&mut self, events: &mut Vec<GameEvent>) {
        let asks = self
            .youmonst_data()
            .is_some_and(|d| (is_hider(d) || hides_under(d)) && webmaker(d));
        if asks {
            let prompt = PowerLine::HideOrWeb.text(self.locale).to_string();
            self.ask_items(ItemsAsk::HideOrWeb, prompt, Vec::new());
            return;
        }
        let took = self.use_power(None, events);
        self.command_time(took);
    }

    /// The key at "Hide [h] or spin a web [s]?"; false when C's
    /// `yn_function` waits for another.
    // C: part of cmd.c domonability
    pub(crate) fn hide_or_web(&mut self, reply: &Reply, events: &mut Vec<GameEvent>) -> bool {
        let key = match reply {
            Reply::Text(text) => text.chars().next().unwrap_or('q').to_ascii_lowercase(),
            _ => 'q',
        };
        match key {
            'h' | 's' => {
                let took = self.use_power(Some(key), events);
                self.command_time(took);
                true
            }
            'q' | '\x1b' | ' ' | '\n' | '\r' => true,
            _ => false,
        }
    }

    /// Which power it is; `c` is the key of the question, if any.
    // C: part of cmd.c domonability
    fn which_power(&self, c: Option<char>) -> Power {
        let Some(uptr) = self.youmonst_data() else {
            return Power::Other;
        };
        let might_hide = is_hider(uptr) || hides_under(uptr);
        if can_breathe(uptr) {
            Power::Breathe
        } else if attacktype(uptr, AttackType::Spit) {
            Power::Spit
        } else if uptr.glyph == 'n' {
            Power::Remove // S_NYMPH
        } else if attacktype(uptr, AttackType::Gaze) {
            Power::Gaze
        } else if is_were(uptr) {
            Power::Summon
        } else if c.map_or(might_hide, |c| c == 'h') {
            Power::Hide
        } else if c.map_or(webmaker(uptr), |c| c == 's') {
            Power::SpinWeb
        } else if is_mind_flayer(uptr) {
            Power::MindBlast
        } else {
            Power::Other
        }
    }

    /// Whether it takes time.
    // C: part of cmd.c domonability
    fn use_power(&mut self, c: Option<char>, events: &mut Vec<GameEvent>) -> bool {
        match self.which_power(c) {
            Power::Breathe => self.dobreathe(events),
            Power::Spit => {
                let prompt = Messages::in_what_direction(self.locale).to_string();
                self.ask_aim(prompt, None, Aim::Spit);
                false
            }
            Power::Remove => self.doremove(events),
            Power::Gaze => self.dogaze(events),
            Power::Summon => self.dosummon(events),
            Power::Hide => self.dohide(events),
            Power::SpinWeb => self.dospinweb(events),
            Power::MindBlast => self.domindblast(events),
            Power::Other => self.lesser_power(events),
        }
    }

    // C: part of cmd.c domonability
    fn lesser_power(&mut self, events: &mut Vec<GameEvent>) -> bool {
        let (mut unicorn, mut gremlin, mut shrieks) = (false, false, false);
        let mut vampire = self.is_vampshifter(self.player_id);
        if let Some(uptr) = self.youmonst_data() {
            gremlin = uptr.id == Some(M::GREMLIN);
            unicorn = is_unicorn(uptr);
            shrieks = uptr.msound == MonsterSound::Shriek;
            vampire |= is_vampire(uptr);
        }
        if gremlin {
            self.gremlin_multiplies(events);
        } else if unicorn {
            self.use_unicorn_horn(None, events);
            return true;
        } else if shrieks {
            self.power_line(PowerLine::YouShriek, events);
            // not modelled: u.uburied, "Unfortunately sound does not carry
            // well through rock." (M8: nothing buries the hero alive)
            self.aggravate(events);
        } else if vampire {
            return self.dopoly(events);
        } else if let Some(steed) = self
            .usteed()
            .filter(|s| self.mdat(*s).is_some_and(can_breathe))
        {
            self.pet_ranged_attk(steed, true, events);
            return true;
        } else if self.hero.upolyd() {
            self.power_line(PowerLine::PurelyReflexive, events);
        } else {
            self.power_line(PowerLine::NoAbility, events);
        }
        false
    }

    /// A gremlin divides in a fountain, which may dry up, or in water.
    // C: part of cmd.c domonability
    fn gremlin_multiplies(&mut self, events: &mut Vec<GameEvent>) {
        let here = self.hero_coord();
        if matches!(self.level.get_tile(here), Tile::Fountain { .. }) {
            if self.split_hero(None, events).is_some() {
                self.dryup(here, true, events);
            }
        } else if self.is_pool(here) {
            // is_pool: might be wearing water walking boots or amulet of
            // magical breathing
            self.split_hero(None, events);
        } else {
            self.power_line(PowerLine::NoFountainHere, events);
        }
    }

    fn power_line(&self, line: PowerLine, events: &mut Vec<GameEvent>) {
        say(events, line.text(self.locale));
    }

    /// `u.uen` pays `cost`; when she lacks it, `line` and no power.
    fn pays_power(&mut self, cost: u32, line: PowerLine, events: &mut Vec<GameEvent>) -> bool {
        if self.player_pw < cost {
            self.power_line(line, events);
            return false;
        }
        self.player_pw -= cost;
        true
    }

    /// C `dobreathe()` up to its direction, which it asks once the energy is
    /// spent.
    // C: polyself.c dobreathe
    fn dobreathe(&mut self, events: &mut Vec<GameEvent>) -> bool {
        if self.strangled() {
            self.power_line(PowerLine::CantBreathe, events);
            return false;
        }
        if self.pays_power(15, PowerLine::NoEnergyToBreathe, events) {
            let prompt = Messages::in_what_direction(self.locale).to_string();
            self.ask_aim(prompt, None, Aim::Breath);
        }
        false
    }

    /// `dobreathe` with its direction; whether it takes time.
    // C: part of polyself.c dobreathe
    pub(crate) fn dobreathe_aimed(
        &mut self,
        _obj: Option<ItemId>,
        dir: Option<(i32, i32, i32)>,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let Some((dx, dy, dz)) = dir else {
            return false;
        };
        let breath = self
            .youmonst_data()
            .and_then(|d| attacktype_fordmg(d, AttackType::Breath, None));
        if let Some(mattk) = breath {
            if (dx, dy, dz) == (0, 0, 0) {
                self.ubreatheu(&mattk, events);
            } else if let Some(kind) = bz_ofs_ad(mattk.ad) {
                // BZ_U_BREATH
                self.ubuzz(20 + kind, i32::from(mattk.n), (dx, dy), events);
            }
        }
        true
    }

    /// `dospit` with its direction; whether it takes time.
    // C: polyself.c dospit
    pub(crate) fn dospit_aimed(
        &mut self,
        _obj: Option<ItemId>,
        dir: Option<(i32, i32, i32)>,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let Some((dx, dy, dz)) = dir else {
            return false;
        };
        let spit = self
            .youmonst_data()
            .and_then(|d| attacktype_fordmg(d, AttackType::Spit, None));
        let Some(mattk) = spit else {
            return true;
        };
        let venom = match mattk.ad {
            DamageType::Blind | DamageType::DrainStr => K::BLINDING_VENOM,
            _ => K::ACID_VENOM,
        };
        let otmp = self.mksobj(venom, true, false);
        self.arena.items[otmp].enchantment = 1; // to indicate it's yours
        let mut shot = Shot::new(Direction::None, self.hero_coord());
        (shot.dx, shot.dy, shot.dz) = (dx as isize, dy as isize, dz);
        self.throwit(otmp, WornMask(0), false, &mut shot, events);
        true
    }

    /// C `doremove()`: a nymph takes off her ball and chain.
    // C: polyself.c doremove
    fn doremove(&mut self, events: &mut Vec<GameEvent>) -> bool {
        if self.punished() {
            self.unpunish(events);
            return true;
        }
        if self.plight.utrap != 0 && self.plight.utraptype == UTrapType::BuriedBall {
            let surface = self.surface(self.hero_coord());
            say(events, &Messages::ball_buried_firmly(surface, self.locale));
        } else {
            self.power_line(PowerLine::NotChained, events);
        }
        false
    }

    /// C `dosummon()`: a were creature calls its kind.
    // C: polyself.c dosummon
    fn dosummon(&mut self, events: &mut Vec<GameEvent>) -> bool {
        if !self.pays_power(10, PowerLine::NoEnergyToCall, events) {
            return false;
        }
        self.power_line(PowerLine::CallBrethren, events);
        self.exercise(Attr::Wis, true, events);
        let form = self.hero.umonnum;
        if self.were_summon(form, true, events).0 == 0 {
            self.power_line(PowerLine::NoneArrive, events);
        }
        true
    }

    /// C `dopoly()`: a vampire changes shape.
    // C: polyself.c dopoly
    fn dopoly(&mut self, events: &mut Vec<GameEvent>) -> bool {
        let savedat = self.hero.umonnum;
        self.polyself(POLY_MONSTER, events);
        self.transformed_from(savedat, events);
        true
    }

    /// The end of `dopoly`, also after the answer to `polyself`'s question.
    // C: part of polyself.c dopoly
    pub(crate) fn transformed_from(&mut self, savedat: usize, events: &mut Vec<GameEvent>) {
        if self.hero.umonnum == savedat {
            return;
        }
        let form = self.youmonst_data().map(|d| self.form_name(d));
        if let Some(form) = form {
            say(events, &Messages::you_transform_into(form, self.locale));
        }
    }

    /// C `domindblast()`: a mind flayer's wave of psychic energy, at every
    /// hostile mind near her.
    // C: polyself.c domindblast
    fn domindblast(&mut self, events: &mut Vec<GameEvent>) -> bool {
        if !self.pays_power(10, PowerLine::NoEnergyToConcentrate, events) {
            return false;
        }
        self.power_line(PowerLine::Concentrate, events);
        self.power_line(PowerLine::PsychicWave, events);
        for mtmp in self.fmon() {
            let Some(m) = self.arena.actors.get(mtmp).filter(|m| m.hp > 0) else {
                continue;
            };
            if dist2(m.coord, self.hero_coord()) > i64::from(BOLT_LIM * BOLT_LIM) || m.is_peaceful {
                continue;
            }
            let Some(ptr) = self.mdat(mtmp).filter(|d| !mindless(d)) else {
                continue;
            };
            let telepath = telepathic(ptr);
            let u_sen = telepath && !m.mon.mcansee;
            if !(u_sen || (telepath && self.rn2(2) != 0) || self.rn2(10) == 0) {
                continue;
            }
            let dmg = self.rnd(15);
            // wake it up first, to bring hidden monster out of hiding; but in
            // case it is currently peaceful, don't make it hostile unless it
            // will survive the psychic blast
            self.wakeup(mtmp, dmg > self.arena.actors[mtmp].hp, events);
            // asked again: wakeup may have shown another form
            let latent = self.mdat(mtmp).is_some_and(telepathic);
            let view = self.monster_view(mtmp);
            say(
                events,
                &Messages::you_lock_in(&view, u_sen, latent, self.locale),
            );
            self.power_hurts(mtmp, dmg, events);
        }
        true
    }

    /// `mtmp->mhp -= dmg`, and `killed` when it dies.
    pub(crate) fn power_hurts(&mut self, mtmp: ActorId, dmg: u32, events: &mut Vec<GameEvent>) {
        let m = &mut self.arena.actors[mtmp];
        m.hp = m.hp.saturating_sub(dmg);
        if m.hp == 0 {
            m.is_dead = true;
            self.killed(mtmp, events);
        }
    }
}
