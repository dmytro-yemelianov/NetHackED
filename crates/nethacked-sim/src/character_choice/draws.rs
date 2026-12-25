//! What the choice draws: the open picks, in C's order and with C's numbers (role.c).

use nethacked_data::choice::Pick;
use nethacked_data::choice_ok::{
    validalign, validgend, validrace, Parts, ALIGNS, GENDERS, RACE_IDS,
};
use nethacked_data::{Gender, RaceId, RoleId};
use nethacked_types::Alignment;
use rand::Rng;

use crate::CharacterChoice;

/// C `PICK_RANDOM`, `PICK_RIGID`: any that fits, or only one that alone fits.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum How {
    Random,
    Rigid,
}

impl CharacterChoice {
    /// C `rn2` on the choice's stream; with an oracle tape attached, C's next draw.
    // C: rnd.c rn2
    #[cfg_attr(feature = "oracle", track_caller)]
    fn rn2(&mut self, x: usize) -> usize {
        #[cfg(feature = "oracle")]
        if let Some(r) = self.tape.take("rn2", &[x as i64]) {
            return r as usize;
        }
        self.rng.random_range(0..x as u32) as usize
    }

    /// One of `ok`: C's count and its `rn2`, which it draws for a single one too.
    #[cfg_attr(feature = "oracle", track_caller)]
    fn pick<T: Copy>(&mut self, ok: &[T], how: How) -> Option<T> {
        if ok.is_empty() || (ok.len() > 1 && how == How::Rigid) {
            return None;
        }
        Some(ok[self.rn2(ok.len())])
    }

    // C: role.c randrole
    // not modelled: `for_display`, the role of a hallucinated rank, which `rndmonnam`'s
    // callers draw themselves on the display's stream (M8)
    pub(super) fn randrole(&mut self) -> RoleId {
        RoleId::ALL[self.rn2(RoleId::ALL.len())]
    }

    /// A role that the filter leaves whole, whatever else is picked.
    // C: role.c randrole_filtered
    fn randrole_filtered(&mut self) -> RoleId {
        let ok = self.roles_ok(Parts::default());
        self.pick(&ok, How::Random)
            .unwrap_or_else(|| self.randrole())
    }

    /// C draws of a hundred times as many: "in case of bad random number generators".
    // C: role.c randrace
    pub(super) fn randrace(&mut self, role: RoleId) -> RaceId {
        let ok: Vec<RaceId> = RACE_IDS
            .into_iter()
            .filter(|r| validrace(role, *r))
            .collect();
        ok[self.rn2(ok.len() * 100) / 100]
    }

    // C: role.c randgend
    pub(super) fn randgend(&mut self, role: RoleId, race: RaceId) -> Gender {
        let ok = GENDERS.into_iter().filter(|g| validgend(role, race, *g));
        let ok: Vec<Gender> = ok.collect();
        self.pick(&ok, How::Random)
            .unwrap_or_else(|| GENDERS[self.rn2(GENDERS.len())])
    }

    // C: role.c randalign
    pub(super) fn randalign(&mut self, role: RoleId, race: RaceId) -> Alignment {
        let ok = ALIGNS.into_iter().filter(|a| validalign(role, race, *a));
        let ok: Vec<Alignment> = ok.collect();
        self.pick(&ok, How::Random)
            .unwrap_or_else(|| ALIGNS[self.rn2(ALIGNS.len())])
    }

    /// The roles that go with the other three parts of `p`.
    pub(super) fn roles_ok(&self, p: Parts) -> Vec<RoleId> {
        let with = |r: &RoleId| Parts {
            role: Some(*r),
            ..p
        };
        let filter = &self.picks.filter;
        let all = RoleId::ALL.into_iter();
        all.filter(|r| filter.ok(with(r))).collect()
    }

    // C: role.c pick_role
    pub(super) fn pick_role(&mut self) -> Option<RoleId> {
        let ok = self.roles_ok(self.picks.parts());
        self.pick(&ok, How::Random)
    }

    // C: role.c pick_race
    pub(super) fn pick_race(&mut self, how: How) -> Option<RaceId> {
        let (p, filter) = (self.picks.parts(), &self.picks.filter);
        let with = |r: &RaceId| Parts {
            race: Some(*r),
            ..p
        };
        let ok = RACE_IDS.into_iter().filter(|r| filter.ok_race(with(r)));
        let ok: Vec<RaceId> = ok.collect();
        self.pick(&ok, how)
    }

    // C: role.c pick_gend
    pub(super) fn pick_gend(&mut self, how: How) -> Option<Gender> {
        let (p, filter) = (self.picks.parts(), &self.picks.filter);
        let with = |g: &Gender| Parts {
            gend: Some(*g),
            ..p
        };
        let ok = GENDERS.into_iter().filter(|g| filter.ok_gend(with(g)));
        let ok: Vec<Gender> = ok.collect();
        self.pick(&ok, how)
    }

    // C: role.c pick_align
    pub(super) fn pick_align(&mut self, how: How) -> Option<Alignment> {
        let (p, filter) = (self.picks.parts(), &self.picks.filter);
        let with = |a: &Alignment| Parts {
            align: Some(*a),
            ..p
        };
        let ok = ALIGNS.into_iter().filter(|a| filter.ok_align(with(a)));
        let ok: Vec<Alignment> = ok.collect();
        self.pick(&ok, how)
    }

    /// Draws the picks that are `Random` and fills in those that the others leave no choice of.
    // C: role.c rigid_role_checks
    pub(super) fn rigid_role_checks(&mut self) {
        if self.picks.initrole == Pick::Random {
            let role = self.pick_role();
            let role = role.unwrap_or_else(|| self.randrole_filtered());
            self.picks.initrole = Pick::Is(role);
        }
        if self.picks.initrace == Pick::Random {
            let race = self.pick_race(How::Random);
            self.picks.initrace = race.map_or(Pick::Random, Pick::Is);
        }
        if self.picks.initalign == Pick::Random {
            let align = self.pick_align(How::Random);
            self.picks.initalign = align.map_or(Pick::Random, Pick::Is);
        }
        if self.picks.initgend == Pick::Random {
            let gend = self.pick_gend(How::Random);
            self.picks.initgend = gend.map_or(Pick::Random, Pick::Is);
        }
        if self.picks.initrole == Pick::None {
            return;
        }
        if self.picks.initrace == Pick::None {
            let race = self.pick_race(How::Rigid);
            self.picks.initrace = race.map_or(Pick::None, Pick::Is);
        }
        if self.picks.initalign == Pick::None {
            let align = self.pick_align(How::Rigid);
            self.picks.initalign = align.map_or(Pick::None, Pick::Is);
        }
        if self.picks.initgend == Pick::None {
            let gend = self.pick_gend(How::Rigid);
            self.picks.initgend = gend.map_or(Pick::None, Pick::Is);
        }
    }

    /// The beginning of C's `role_init`: a new game nobody was asked about draws what is open
    /// or does not go together. A gender is not drawn: male, unless the role has
    /// no men.
    // the engine draws this before `init_objects`, which C has run by then: it needs the role
    // to make the world
    // C: role.c role_init
    pub fn role_init(&mut self) {
        let role = match self.picks.initrole {
            Pick::Is(role) => role,
            _ => self.randrole_filtered(),
        };
        let race = match self.picks.initrace {
            Pick::Is(race) if validrace(role, race) => race,
            _ => self.randrace(role),
        };
        let gend = match self.picks.initgend {
            Pick::Is(gend) if validgend(role, race, gend) => gend,
            // C keeps the -2 of `gender:random` in the boolean `flags.female` too (options.c),
            // and its `!` is 0: a man, be it a Valkyrie
            Pick::Random => Gender::Male,
            _ if validgend(role, race, Gender::Male) => Gender::Male,
            _ => Gender::Female,
        };
        let align = match self.picks.initalign {
            Pick::Is(align) if validalign(role, race, align) => align,
            _ => self.randalign(role, race),
        };
        self.picks.initrole = Pick::Is(role);
        self.picks.initrace = Pick::Is(race);
        self.picks.initgend = Pick::Is(gend);
        self.picks.initalign = Pick::Is(align);
    }
}
