//! What the hero's role changes in the species of her quest (C `role.c` `role_init`).

use std::sync::Arc;

use nethacked_data::{MonsterDef, MonsterSound};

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
}
