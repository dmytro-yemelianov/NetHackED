//! How a poison attack names itself (C hacklib.c s_suffix, mhitu.c
//! mpoisons_subj).

/// C `s_suffix(s)`: the possessive of a name.
// C: hacklib.c s_suffix
pub(crate) fn s_suffix(s: &str) -> String {
    if s.eq_ignore_ascii_case("it") {
        format!("{s}s")
    } else if s.eq_ignore_ascii_case("you") {
        format!("{s}r")
    } else if s.ends_with('s') {
        format!("{s}'")
    } else {
        format!("{s}'s")
    }
}

/// C `mpoisons_subj(mtmp, mattk)`: how a poison attack was delivered;
/// `mwep` is the attacker's wielded weapon (C `uwep` or `MON_WEP(mtmp)`).
// C: mhitu.c mpoisons_subj
pub(crate) fn mpoisons_subj(
    at: nethacked_types::AttackType,
    mwep: Option<&nethacked_arena::ItemRecord>,
) -> &'static str {
    use nethacked_types::AttackType as A;
    match at {
        A::Weapon if mwep.is_some_and(|w| w.poisoned) => "weapon",
        A::Weapon => "attack",
        A::Touch => "contact",
        A::Gaze => "gaze",
        A::Bite => "bite",
        _ => "sting",
    }
}

impl crate::world::SimulationWorld {
    /// C `mpoisons_subj(magr, mattk)`: the subject with the attacker's own
    /// weapon, `uwep` for the hero and `MON_WEP(magr)` for a monster (F17).
    // C: mhitu.c mpoisons_subj
    pub(crate) fn mon_poisons_subj(
        &self,
        magr: nethacked_arena::ActorId,
        mattk: &nethacked_types::Attack,
    ) -> &'static str {
        let mwep = match magr == self.player_id {
            true => self.uwep(),
            false => self.arena.actors[magr].mon.mw,
        };
        mpoisons_subj(mattk.at, mwep.and_then(|w| self.arena.items.get(w)))
    }
}
