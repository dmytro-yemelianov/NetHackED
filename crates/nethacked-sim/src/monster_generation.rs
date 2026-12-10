//! Ordinary fixed-coordinate random generation delegates to the shared wand slice.
//! Room callers suppress groups; explicit-species APIs remain separate.
use crate::world::SimulationWorld;
use nethacked_arena::ActorId;
use nethacked_types::{BranchId, Coord, COLNO, ROWNO};

impl SimulationWorld {
    /// Generate one owned ordinary random monster at this exact nonhero location.
    pub fn spawn_random_monster_at(&mut self, coord: Coord) -> Option<ActorId> {
        self.spawn_random_monster_at_on_level(coord, self.current_branch, self.depth)
    }

    /// Level construction supplies its explicit destination geography.
    pub(crate) fn spawn_random_monster_at_on_level(
        &mut self,
        coord: Coord,
        branch: BranchId,
        depth: usize,
    ) -> Option<ActorId> {
        crate::actions::wand_legacy::spawn_random_at(self, coord, branch, depth)
    }
}

impl SimulationWorld {
    /// C `maybe_generate_rnd_mon`: one chance in 70 (50 below the Castle)
    /// of a random monster at a random spot out of the hero's sight. C reads
    /// `debug_mongen` in `makemon`, after the draw. A demigod's 25 is not
    /// modelled (no `u.uevent.udemigod` yet); species by difficulty is M5.
    // C: allmain.c maybe_generate_rnd_mon
    pub(crate) fn maybe_generate_rnd_mon(&mut self) {
        let deep = matches!(
            self.current_branch,
            BranchId::Gehennom | BranchId::VladsTower | BranchId::WizardsTower
        );
        if self.rn2(if deep { 50 } else { 70 }) != 0 || self.moveloop.debug_mongen {
            return;
        }
        if let Some(spot) = self.makemon_rnd_spot() {
            self.spawn_random_monster_at(spot);
        }
    }

    /// C `makemon_rnd_goodpos` for a random monster: up to 50 spots
    /// `(rn1(COLNO - 3, 2), rn2(ROWNO))`, the first free one out of the
    /// hero's sight; else C's scan from the last spot tried, first out of
    /// sight, then anywhere. (C's last resort, the stairs, is not modelled.)
    // C: makemon.c makemon_rnd_goodpos
    fn makemon_rnd_spot(&mut self) -> Option<Coord> {
        let (seen, _) = self.compute_perception();
        let free = |w: &Self, c: Coord| {
            w.level.is_passable(c) && !w.arena.actors.values().any(|a| a.coord == c && !a.is_dead)
        };
        let (mut nx, mut ny) = (0, 0);
        for _ in 0..50 {
            nx = self.rn1(COLNO as u32 - 3, 2) as usize;
            ny = self.rn2(ROWNO as u32) as usize;
            let c = Coord::new_unchecked(nx, ny);
            if !seen.contains(&c) && free(self, c) {
                return Some(c);
            }
        }
        let blind = self
            .arena
            .actors
            .get(self.player_id)
            .is_some_and(|p| p.intrinsics.blind);
        for pass in usize::from(blind)..2 {
            for (dx, dy) in (0..COLNO).flat_map(|dx| (0..ROWNO).map(move |dy| (dx, dy))) {
                let x = (dx + nx) % (COLNO - 1) + 1;
                let c = Coord::new_unchecked(x, (dy + ny) % (ROWNO - 1) + 1);
                if (pass == 1 || !seen.contains(&c)) && free(self, c) {
                    return Some(c);
                }
            }
        }
        None
    }
}
