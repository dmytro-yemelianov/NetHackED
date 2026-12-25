//! What the hero's role changes in the species of her quest (C `role.c` `role_init`).

use std::sync::Arc;

use nethacked_data::{MonsterDef, MonsterSound, MonsterSpeciesId as M};
use nethacked_types::{Attack, AttackType, DamageType};

use crate::world::SimulationWorld;

/// C's `mflags2` and `mflags3` of `def`, without the flags `off` and with `on`.
fn change_flags(def: &mut MonsterDef, off: &[&str], on: &[&str]) {
    let mut flags = std::mem::take(&mut def.flags);
    flags.retain(|f| !off.contains(&f.as_str()) && !on.contains(&f.as_str()));
    flags.extend(on.iter().map(|f| f.to_string()));
    def.set_flags(flags);
}

impl SimulationWorld {
    /// The leader, the guardians and the nemesis of her role's quest, in the world's own copy of
    /// the rules, which no save holds: a new game calls it, and a load again.
    // not modelled: the roles that the engine has no quest for, and the gender of the leader and
    // of the nemesis, `quest_status.ldrgend` and `nemgend` (M7)
    // C: part of role.c role_init, "Fix up the quest"
    pub fn role_init(&mut self) {
        let mut roles = self.ruleset.roles.iter();
        let role = roles.find(|r| r.name.eq_ignore_ascii_case(&self.role_name));
        let Some(quest) = role.and_then(|r| r.quest.clone()) else {
            return;
        };
        let alignmnt = self.ualignbase_original() as i8;
        let rules = Arc::make_mut(&mut self.ruleset);
        let mut fix_up = |name: &str, change: &dyn Fn(&mut MonsterDef)| {
            let mut all = rules.monsters.iter_mut();
            if let Some(pm) = all.find(|m| m.name.eq_ignore_ascii_case(name)) {
                change(pm);
            }
        };
        fix_up(&quest.leader, &|pm| {
            pm.msound = MonsterSound::Leader;
            pm.peaceful_by_default = true;
            change_flags(pm, &[], &["peaceful", "close"]);
            pm.maligntyp = alignmnt * 3;
        });
        fix_up(&quest.guardian, &|pm| {
            pm.peaceful_by_default = true;
            change_flags(pm, &[], &["peaceful"]);
            pm.maligntyp = alignmnt * 3;
        });
        fix_up(&quest.nemesis, &|pm| {
            pm.msound = MonsterSound::Nemesis;
            (pm.peaceful_by_default, pm.always_hostile) = (false, true);
            let on = ["nasty", "stalk", "hostile", "wantsarti", "waitforu"];
            change_flags(pm, &["peaceful", "close"], &on);
        });
    }

    /// C `adj_erinys(u.ualign.abuse)`: the erinyes grow with the hero's abuse
    /// of her alignment. The rules are the world's own copy, as for
    /// [`Self::role_init`].
    // C: mon.c adj_erinys
    pub(crate) fn adj_erinys(&mut self) {
        let abuse = self.gods.ualign_abuse;
        let Some(m) = self.species_index(M::ERINYS) else {
            return;
        };
        let pm = &mut Arc::make_mut(&mut self.ruleset).monsters[m];
        const FLAGS: [(u32, &str); 6] = [
            (5, "see_invis"),
            (10, "amphibious"),
            (15, "fly"),
            (25, "regen"),
            (30, "tport_cntrl"),
            (40, "tport"),
        ];
        let on: Vec<&str> = (FLAGS.iter())
            .filter_map(|&(above, flag)| (abuse > above).then_some(flag))
            .collect();
        change_flags(pm, &[], &on);
        if abuse > 20 {
            pm.attacks[0].n = 3; // more powerful attack
        }
        let more = [
            (35, AttackType::Weapon, DamageType::DrainStr),
            (50, AttackType::Magic, DamageType::Spell),
        ];
        pm.attacks.truncate(1);
        for (_, at, ad) in more.into_iter().filter(|a| abuse > a.0) {
            pm.attacks.push(Attack { at, ad, n: 3, d: 4 });
        }
        pm.level = abuse.saturating_add(7).min(50);
        pm.difficulty = (10 + abuse / 3).min(25);
    }
}
