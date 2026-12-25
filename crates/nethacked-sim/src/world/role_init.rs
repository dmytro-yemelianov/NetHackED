//! What the hero's role changes in the species of her quest (C `role.c` `role_init`).

use std::sync::Arc;

use nethacked_data::mondata::{is_female, is_male, is_neuter};
use nethacked_data::{MonsterDef, MonsterSound, MonsterSpeciesId as M, RoleId};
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
    /// What C draws in it is [`Self::role_init_draws`]'s.
    // C: part of role.c role_init, "Fix up the quest"
    pub fn role_init(&mut self) {
        let mut roles = self.ruleset.roles.iter();
        let role = roles.find(|r| self.role_is(r.id));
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

    /// The draws of `role_init`, which a new game makes after `init_objects`: the genders of the
    /// leader and of the nemesis whose species may be either, and the gods of a role without any.
    /// C draws at a load too, from a stream it does not save, and restores `quest_status` over it
    /// (restore.c:706); the engine's stream is the saved one, so a load draws nothing.
    // C: part of role.c role_init
    pub fn role_init_draws(&mut self) {
        let quest = nethacked_core::get_role_quest_config_or_default(self.role_name());
        self.quest_state.ldrgend = self.quest_gender(quest.leader_name);
        self.quest_state.nemgend = self.quest_gender(quest.nemesis_name);
        if self.role_is(RoleId::Priest) {
            self.borrow_gods();
        }
    }

    /// C's gender of the leader or nemesis `name`: 0 male, 1 female, 2 neuter.
    // C: part of role.c role_init
    fn quest_gender(&mut self, name: &str) -> u8 {
        let Some(mnum) = self.quest_species(name) else {
            return 0;
        };
        let pm = &self.ruleset.monsters[mnum];
        match () {
            () if is_neuter(pm) => 2,
            () if is_female(pm) => 1,
            () if is_male(pm) => 0,
            () => u8::from(self.rn2(100) < 50),
        }
    }

    /// The species of a leader or nemesis, whose name in the quest's table may begin with "The".
    pub(crate) fn quest_species(&self, name: &str) -> Option<usize> {
        self.species_named(name.strip_prefix("The ").unwrap_or(name))
    }

    /// The role whose gods the hero has: her own, but the one a Priest drew for hers.
    pub fn pantheon_role(&self) -> Option<RoleId> {
        self.pantheon.or(self.role_id)
    }

    /// The gods of a role that has none are another role's: `randrole` until one has gods.
    // C: part of role.c role_init
    fn borrow_gods(&mut self) {
        for _ in 1..100 {
            let role = RoleId::ALL[self.rn2(RoleId::ALL.len() as u32) as usize]; // randrole(FALSE)
            if role != RoleId::Priest {
                self.pantheon = Some(role);
                return;
            }
        }
        self.pantheon = Some(RoleId::ALL[0]); // the first role with gods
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
