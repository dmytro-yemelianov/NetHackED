//! Which spell a monster casts (C mcastu.c `choose_monster_spell`,
//! `is_undirected_spell`, `spell_would_be_useless`), and its curse when it
//! cannot (`cursetxt`).

use nethacked_arena::{ActorId, MSpeed};
use nethacked_data::attack_tables::{
    MCAST_AGGRAVATION, MCAST_BLIND_YOU, MCAST_CLONE_WIZ, MCAST_CURE_SELF, MCAST_DATA,
    MCAST_DEATH_TOUCH, MCAST_DISAPPEAR, MCAST_GEYSER, MCAST_HASTE_SELF, MCAST_PSI_BOLT,
    MCF_HOSTILE, MCF_INDIRECT, MCF_SIGHT, MON_CLERIC_SPELLS, MON_WIZARD_SPELLS,
};
use nethacked_data::Prop;
use nethacked_i18n::{CastLine, Messages, SpellAim};
use nethacked_types::DamageType;

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

/// C `is_undirected_spell(spellnum)` (mcastu.c:898): the spell does not aim
/// at the hero.
// C: mcastu.c is_undirected_spell
pub(crate) fn is_undirected_spell(spellnum: usize) -> bool {
    MCAST_DATA[spellnum].flags & MCF_INDIRECT != 0
}

impl SimulationWorld {
    /// C `Blinded` (youprop.h): `HBlinded`, whose `TIMEOUT` part is the
    /// affliction timer `blinded`.
    pub(crate) fn hblinded(&self) -> bool {
        self.uprop(Prop::Blinded).intrinsic != 0 || self.hero.afflictions.transient.blinded > 0
    }

    /// C `cursetxt(mtmp, undirected)` (mcastu.c:62): the frustrated caster
    /// points and curses, or is heard to.
    // C: mcastu.c cursetxt
    pub(crate) fn cursetxt(
        &mut self,
        mtmp: ActorId,
        undirected: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let at = self.arena.actors[mtmp].coord;
        if self.canseemon(&self.arena.actors[mtmp]) && self.couldsee(at) {
            // spellcasting monsters are impolite
            let aim = if undirected {
                SpellAim::Undirected
            } else {
                // not modelled: a hero who mimics an object,
                // is_obj_mappear(&youmonst, STRANGE_OBJECT) (polymorph, M7)
                match self.spell_aim(mtmp) {
                    _ if self.plight.uundetected => SpellAim::NearYou,
                    aim => aim,
                }
            };
            let who = self.caster_monnam(mtmp);
            say(events, &Messages::caster_points(&who, aim, self.locale));
        } else if (self.scheduler.turn % 4 == 0 || self.rn2(4) == 0) && !self.deaf() {
            self.norep(
                events,
                Messages::cast_line(CastLine::MumbledCurse, self.locale),
            );
        }
    }

    /// C `choose_monster_spell(mtmp, adtyp)` (mcastu.c:86): the highest
    /// spell of the list within a random level that is of use, else the
    /// list's first.
    // C: mcastu.c choose_monster_spell
    pub(crate) fn choose_monster_spell(&mut self, mtmp: ActorId, adtyp: DamageType) -> usize {
        let list = match adtyp {
            DamageType::Spell => MON_WIZARD_SPELLS,
            DamageType::Clerical => MON_CLERIC_SPELLS,
            _ => return MCAST_PSI_BOLT,
        };
        let Some(&last) = list.last() else {
            return MCAST_PSI_BOLT;
        };
        // max spell level in this monster spell list
        let maxlev = MCAST_DATA[last].level as u32;
        // which level spell to cast?
        let mut spellval = self.rn2(self.arena.actors[mtmp].level);
        if spellval > maxlev && self.rn2(maxlev) != 0 {
            spellval = self.rn2(maxlev);
        }
        // find the highest spell in the list we could cast
        for &spell in list.iter().rev() {
            if MCAST_DATA[spell].level as u32 <= spellval
                && !self.spell_would_be_useless(mtmp, spell)
            {
                return spell;
            }
        }
        // or return the first spell in the list
        list[0]
    }

    /// C `spell_would_be_useless(mtmp, spellnum)` (mcastu.c:909).
    // C: mcastu.c spell_would_be_useless
    pub(crate) fn spell_would_be_useless(&mut self, mtmp: ActorId, spellnum: usize) -> bool {
        let m = &self.arena.actors[mtmp];
        let flags = MCAST_DATA[spellnum].flags;
        // spell is only cast by hostile monsters
        if flags & MCF_HOSTILE != 0 && m.is_peaceful {
            return true;
        }
        // spell needs the monster to see hero
        if flags & MCF_SIGHT != 0 && !self.couldsee(m.coord) {
            return true;
        }
        match spellnum {
            MCAST_DEATH_TOUCH => (self.antimagic() || self.hallucination()) && self.rn2(2) == 0,
            MCAST_GEYSER => self.rn2(5) == 0,
            // only the Wizard is allowed to clone himself
            MCAST_CLONE_WIZ => !m.mon.iswiz || self.attack.no_of_wizards > 1,
            // aggravation when everyone is already active: the caster might
            // not realize that
            MCAST_AGGRAVATION => !self.has_aggravatables(mtmp) && self.rn2(100) != 0,
            // haste self when already fast
            MCAST_HASTE_SELF => m.mon.permspeed == MSpeed::Fast,
            // invisibility when already invisible; a peaceful monster won't
            // when you can't see invisible
            MCAST_DISAPPEAR => {
                m.mon.minvis || m.mon.invis_blkd || (m.is_peaceful && !self.see_invisible())
            }
            // healing when already healed
            MCAST_CURE_SELF => m.hp == m.max_hp,
            MCAST_BLIND_YOU => self.hblinded(),
            _ => false,
        }
    }
}
