//! The hero's own record (the fields of C `struct you` kept here).

use serde::{Deserialize, Serialize};

use crate::{ActorId, AfflictionState, MonsterId, SkillTree};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MountState {
    /// C `u.usteed`; her saddle is the steed's own worn object (`W_SADDLE`).
    pub steed_id: ActorId,
}

/// C `u.uhandedness`: `RIGHT_HANDED` or `LEFT_HANDED`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Handedness {
    #[default]
    Right,
    Left,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hero {
    /// C `u.uhandedness`: `URIGHTY` or `ULEFTY`.
    // not modelled: u_init_misc's `rn2(10)` (R1), so every hero is right-handed
    pub uhandedness: Handedness,
    /// C `u.uedibility`: her next meals warn her of what is wrong with them.
    pub uedibility: bool,
    /// C `u.umconf`: how many of the hero's next hits confuse, 0 with hands that do not glow.
    pub umconf: u32,
    /// C `u.uhp` while polymorphed (else a copy of the player actor's HP).
    pub base_hp: i32,
    /// C `u.uhpmax`, likewise.
    pub base_max_hp: i32,
    /// C `u.umonster`: the hero's own monster number (the role's).
    // C: you.h:418
    pub umonster: MonsterId,
    /// C `u.umonnum`: the monster number of the current form.
    // C: you.h:419
    pub umonnum: MonsterId,
    /// C `u.mh`: hit points of the form while polymorphed.
    // C: you.h:421
    pub mh: i32,
    /// C `u.mhmax`.
    pub mhmax: i32,
    /// C `u.mtimedone`: turns until the polymorph times out.
    // C: you.h:422
    pub mtimedone: i32,
    /// C `u.macurr`: the hero's own `u.acurr`, saved while polymorphed.
    // C: you.h:423
    pub macurr: [i32; 6],
    /// C `u.mamax`: her own `u.amax`, saved while polymorphed.
    // C: you.h:424
    pub mamax: [i32; 6],
    /// C `u.mfemale`: her own `flags.female`, saved while polymorphed.
    // C: you.h:434
    pub mfemale: bool,
    /// C `u.mcham` (`youmonst.cham`): the vampire she is while shifted to a
    /// bat or a cloud; `None` is C's `NON_PM`.
    // C: you.h:504
    pub mcham: Option<MonsterId>,
    /// C `gs.sex_change_ok`: above 0 while a new form may change her sex.
    // C: decl.h:899
    pub sex_change_ok: i32,
    pub afflictions: AfflictionState,
    pub skills: SkillTree,
    pub mount: Option<MountState>,
    /// C `u.ugallop`: the turns the steed gallops on.
    // C: you.h:495
    pub ugallop: i64,
    /// C `u.urideturns`: the turns ridden, for the riding skill.
    // C: you.h:496
    pub urideturns: i32,
}

impl Hero {
    /// C `Upolyd`.
    // C: you.h:554
    pub fn upolyd(&self) -> bool {
        self.umonnum != self.umonster
    }

    /// The form's own fields, as `polymon` of C sets them: `u.umonnum`, `u.mh = u.mhmax`
    /// and `u.mtimedone`.
    // C: part of polymon (polyself.c)
    pub fn set_form(&mut self, umonnum: MonsterId, mhmax: i32, mtimedone: i32) {
        self.umonnum = umonnum;
        (self.mh, self.mhmax) = (mhmax, mhmax);
        self.mtimedone = mtimedone;
    }

    /// The form's own fields of C `polyman`.
    // C: polyself.c polyman
    pub fn end_form(&mut self) {
        self.umonnum = self.umonster;
        (self.mh, self.mhmax) = (0, 0);
        self.mtimedone = 0;
    }
}
