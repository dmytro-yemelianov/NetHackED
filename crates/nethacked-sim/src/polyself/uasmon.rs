//! What a form gives the hero (C polyself.c `set_uasmon`, `polysense`).

use nethacked_arena::ActorRecord;
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_data::mondata::*;
use nethacked_data::props::intrinsic::{FROMFORM, FROMRACE};
use nethacked_data::roles::race_stats;
use nethacked_data::ruleset::MonsterDef;
use nethacked_data::{MonsterSpeciesId as M, Prop};
use nethacked_types::{AttackType, DamageType as D, MResist};

use crate::engulf::attacktype_fordmg;
use crate::events::GameEvent;
use crate::monmove::resist::dmgtype;
use crate::world::SimulationWorld;

/// C's `PROPSET(prop, on)` rows that ask only the form's species.
// C: part of polyself.c set_uasmon
fn form_props(mdat: &MonsterDef) -> [(Prop, bool); 19] {
    let is = |id| mdat.id == Some(id);
    let blinds = |at| attacktype_fordmg(mdat, at, Some(D::Blind)).is_some();
    [
        // resists_magm() counts what is worn and carried too: this is its
        // monster part
        (
            Prop::Antimagic,
            dmgtype(mdat, D::MagicMissile)
                || is(M::BABY_GRAY_DRAGON)
                || dmgtype(mdat, D::RandomBreath),
        ),
        (Prop::SickRes, mdat.glyph == 'F' || is(M::GHOUL)),
        (Prop::Stunned, is(M::STALKER) || is_bat(mdat)),
        (Prop::HallucRes, dmgtype(mdat, D::Hallucinate)),
        (Prop::SeeInvis, perceives(mdat)),
        (Prop::Telepat, telepathic(mdat)),
        (Prop::Invis, pm_invisible(mdat)),
        (Prop::Teleport, can_teleport(mdat)),
        (Prop::TeleportControl, control_teleport(mdat)),
        (Prop::Levitation, is_floater(mdat)),
        // the floating eye is flagged a flyer too: levitation overrides it
        (Prop::Flying, is_flyer(mdat) && !is_floater(mdat)),
        (Prop::Swimming, is_swimmer(mdat)),
        (Prop::PassesWalls, passes_walls(mdat)),
        (Prop::Regeneration, regenerates(mdat)),
        (Prop::Reflecting, is(M::SILVER_DRAGON)),
        (Prop::Blinded, !haseyes(mdat)),
        (
            Prop::BlndRes,
            blinds(AttackType::Explode) || blinds(AttackType::Gaze),
        ),
        (Prop::StoneRes, mdat.resists.intersects(MResist::STONE)),
        (Prop::AcidRes, mdat.resists.intersects(MResist::ACID)),
    ]
}

/// C `resist_from_form(MRtyp)` of the other elements.
// C: part of polyself.c set_uasmon
const FORM_RESISTS: [(Prop, MResist); 6] = [
    (Prop::FireRes, MResist::FIRE),
    (Prop::ColdRes, MResist::COLD),
    (Prop::SleepRes, MResist::SLEEP),
    (Prop::DisintRes, MResist::DISINT),
    (Prop::ShockRes, MResist::ELEC),
    (Prop::PoisonRes, MResist::POISON),
];

#[allow(clippy::ptr_arg)] // the hero's changes of form all take the lines
impl SimulationWorld {
    /// C `set_uasmon`: the hero's form gives its powers and takes back the
    /// last form's (`FROMFORM`), and she stays the vampire she shifted from
    /// while the form is one it takes.
    // status_initialize(REASSESS_ONLY) has no part here: the status is drawn
    // every step
    // C: polyself.c set_uasmon
    pub(crate) fn set_uasmon(&mut self, _events: &mut Vec<GameEvent>) {
        let Some(mdat) = self.youmonst_data().cloned() else {
            return; // a test's hero of no role has no species
        };
        let mdat = &mdat;
        self.set_mcham(mdat);
        self.scheduler.hero_speed = mdat.speed; // `prorate_movement` follows
        for (p, mr) in FORM_RESISTS {
            self.propset(p, mdat.resists.intersects(mr));
        }
        // resists_drli() counts the wielded weapon too: `defended` here does
        // not, as C puts uwep aside
        let drain = self.resists_drli(self.player_id);
        self.propset(Prop::DrainRes, drain);
        for (p, on) in form_props(mdat) {
            self.propset(p, on);
        }
        // Infravision is the race's, not the role's
        let race = self.ruleset.monster(race_stats(self.hero_race).noun);
        let eyes = if self.hero.upolyd() { Some(mdat) } else { race };
        let sees_heat = eyes.is_some_and(infravision);
        self.propset(Prop::Infravision, sees_heat);
        self.float_vs_flight(); // maybe toggle (BFlying & I_SPECIAL)
        self.polysense();
        // having just done what it is meant to trigger
        self.attack.were_changes = 0;
    }

    /// `set_mon_data(&gy.youmonst, ptr)`: a slower form gets no extra moves
    /// of the last one, whose speed `was` is until now. The engine tells the
    /// time a command took by her energy, so this waits for its end, or for
    /// that of the monsters' or the turn's part that changed her form.
    // C: mondata.c set_mon_data
    pub(crate) fn prorate_movement(&mut self, was: &mut u32) {
        let sched = &mut self.scheduler;
        if sched.hero_energy != 0 && sched.hero_speed < *was {
            sched.hero_energy = sched.hero_energy * sched.hero_speed / *was;
        }
        *was = sched.hero_speed;
    }

    /// `u.umovement -= NORMAL_SPEED` after a command that began with `before`
    /// and the speed `was`: what a hero who had less owes the next turn.
    // C: part of allmain.c moveloop_core
    pub(crate) fn pay_for_command(&mut self, before: u32, mut was: u32, spent_time: bool) -> u32 {
        let cost = match spent_time {
            true => NORMAL_SPEED.max(before.saturating_sub(self.scheduler.hero_energy)),
            false => 0,
        };
        self.scheduler.hero_energy += before.min(cost);
        self.prorate_movement(&mut was);
        let left = self.scheduler.hero_energy;
        self.scheduler.hero_energy = left.saturating_sub(cost);
        cost.saturating_sub(left)
    }

    /// C's `PROPSET(prop, on)`.
    fn propset(&mut self, p: Prop, on: bool) {
        if on {
            self.set_intrinsic(p, FROMFORM);
        } else {
            self.clear_intrinsic(p, FROMFORM);
        }
    }

    /// C `set_uasmon`'s `youmonst.cham`: the vampire she is, also as the bat
    /// or the cloud it shifts to; any other shape is no shifter's.
    // C: part of polyself.c set_uasmon
    pub(crate) fn set_mcham(&mut self, mdat: &MonsterDef) {
        let form = self.hero.umonnum;
        let was_vampshifter = self
            .hero
            .mcham
            .is_some_and(|cham| self.valid_vampshiftform(cham, form));
        if self.protection_from_shape_changers() {
            self.hero.mcham = None;
        } else if is_vampire(mdat) {
            self.hero.mcham = Some(form);
        } else if !was_vampshifter {
            self.hero.mcham = None;
        }
    }

    /// C `polysense`: a purple worm senses shriekers, a vampire humans and
    /// elves. C keeps what in `context.warntype`; here `match_warn_of_mon`
    /// reads it off the form.
    // C: polyself.c polysense
    fn polysense(&mut self) {
        self.clear_intrinsic(Prop::WarnOfMon, FROMRACE);
        if self.warned_species().is_some() || self.warned_polyd() {
            self.set_intrinsic(Prop::WarnOfMon, FROMRACE);
        }
    }

    /// C `context.warntype.speciesidx`.
    // C: part of polyself.c polysense
    fn warned_species(&self) -> Option<M> {
        [M::PURPLE_WORM, M::BABY_PURPLE_WORM]
            .contains(&self.form_id()?)
            .then_some(M::SHRIEKER)
    }

    /// Whether C `context.warntype.polyd` is `M2_HUMAN | M2_ELF`.
    // C: part of polyself.c polysense
    fn warned_polyd(&self) -> bool {
        matches!(self.form_id(), Some(M::VAMPIRE | M::VAMPIRE_LEADER))
    }

    /// C `context.warntype.obj | context.warntype.polyd`.
    pub(crate) fn warned_kinds(&self) -> u32 {
        let polyd = match self.warned_polyd() {
            true => nethacked_data::mflags::M2_HUMAN | nethacked_data::mflags::M2_ELF,
            false => 0,
        };
        self.moveloop.glow.warntype_obj as u32 | polyd
    }

    /// C `u.umonnum` as a species.
    fn form_id(&self) -> Option<M> {
        self.youmonst_data()?.id
    }

    /// C `MATCH_WARN_OF_MON(mon)`: `mon` is of a kind the hero is warned of.
    // C: display.h MATCH_WARN_OF_MON
    pub(crate) fn match_warn_of_mon(&self, mon: &ActorRecord) -> bool {
        if !self.h_or_e(Prop::WarnOfMon) {
            return false;
        }
        let Some(ptr) = self.ruleset.monster_for_actor(mon) else {
            return false;
        };
        let by_artifact = ptr.flags2 & self.moveloop.glow.warntype_obj as u32 != 0;
        by_artifact
            || (self.warned_polyd() && (is_human(ptr) || is_elf(ptr)))
            || self.warned_species().is_some_and(|s| ptr.id == Some(s))
    }
}
