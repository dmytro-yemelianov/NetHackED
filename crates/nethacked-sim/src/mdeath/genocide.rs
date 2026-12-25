//! What a genocide does to the level (C mon.c `kill_genocided_monsters`), and
//! the list of the species that are gone (insight.c `list_genocided`).

use nethacked_arena::ItemLocation;
use nethacked_data::ItemKindId as K;
use nethacked_i18n::Messages;

use super::NC_SHOW_MSG;
use crate::events::GameEvent;
use crate::mkobj::species::Mndx;
use crate::mvitals::{G_EXTINCT, G_GENOD};
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// The genocided monsters of the level die, a shapechanger of a kind that
    /// is gone whatever its form; one that only looks like a dead kind takes
    /// another form. The eggs of a dead kind do not hatch.
    // C: mon.c kill_genocided_monsters
    pub(crate) fn kill_genocided_monsters(&mut self, events: &mut Vec<GameEvent>) {
        for mtmp in self.fmon() {
            if self.deadmonster(mtmp) {
                continue;
            }
            let cham = self.cham_of(mtmp);
            let kill_cham = cham.is_some_and(|c| self.is_genod(c));
            let dead_kind = self.monsndx(mtmp).is_some_and(|m| self.is_genod(m));
            if !dead_kind && !kill_cham {
                continue;
            }
            if cham.is_some() && !kill_cham {
                self.newcham(mtmp, None, NC_SHOW_MSG, false, events);
            } else {
                self.mondead(mtmp, events);
            }
        }
        self.kill_eggs();
    }

    /// The eggs of the hero, the level, its monsters and what migrates, in
    /// their containers too.
    // C: mon.c kill_eggs
    fn kill_eggs(&mut self) {
        let eggs = self.arena.items.iter().filter(|(id, item)| {
            item.location != ItemLocation::Limbo && self.otyp(*id) == Some(K::EGG)
        });
        let dead = eggs.filter(|(id, _)| {
            let of = self.corpsenm(*id);
            of.is_some_and(|m| self.dead_species(m, true))
        });
        let dead: Vec<_> = dead.map(|(id, _)| id).collect();
        for egg in dead {
            self.kill_egg(egg);
        }
    }

    /// C `num_extinct()`: the species that died out, the unique ones aside.
    // C: insight.c num_extinct
    pub fn num_extinct(&self) -> usize {
        let extinct = |m: &Mndx| self.mv_has(*m, G_EXTINCT) && !self.is_genod(*m);
        self.num_gone(G_EXTINCT)
            .iter()
            .filter(|m| extinct(m))
            .count()
    }

    /// C `num_gone(mvflags, mindx)`: the species with one of `mvflags`, in the
    /// order of `mons[]`, the unique ones aside.
    // C: insight.c num_gone
    fn num_gone(&self, mvflags: u8) -> Vec<Mndx> {
        let kinds = self.ruleset.monsters.iter().enumerate();
        let kinds = kinds.filter(|(_, d)| !d.gen_flags.iter().any(|f| f == "uniq"));
        let gone = kinds.filter(|(m, _)| self.mv_has(*m, mvflags));
        gone.map(|(m, _)| m).collect()
    }

    /// The page of C `list_genocided`, nothing when no species is gone.
    /// `both`: the extinct ones too, as at the end of a game.
    // not modelled: iflags.vanq_sortmode and its menu (set_vanq_order): the
    // default, by level (M8)
    // C: insight.c list_genocided
    pub fn genocided_page(&self, both: bool) -> Vec<String> {
        let loc = self.locale;
        let ngenocided = self.num_genocides();
        let nextinct = if both { self.num_extinct() } else { 0 };
        let mut gone = self.num_gone(G_GENOD | if both { G_EXTINCT } else { 0 });
        if gone.is_empty() {
            return Vec::new();
        }
        gone.sort_by_key(|m| std::cmp::Reverse(self.ruleset.monsters[*m].level));
        let title = Messages::genocided_title(ngenocided > 0, nextinct > 0, loc);
        let mut page = vec![title.to_string(), String::new()];
        page.extend(gone.iter().map(|m| {
            let name = self.neutral_name(*m);
            Messages::genocided_row(name, !self.is_genod(*m), loc)
        }));
        page.push(String::new());
        if ngenocided > 0 {
            page.push(Messages::genocided_total(ngenocided, false, loc));
        }
        if nextinct > 0 {
            page.push(Messages::genocided_total(nextinct, true, loc));
        }
        page
    }

    /// C `list_genocided(defquery, FALSE)` while the game goes on: `'g'` is from
    /// a question of genocide. The end of the game shows
    /// [`Self::genocided_page`] itself.
    // not modelled: the extinct species that wizard and explore modes show (M8)
    // C: insight.c list_genocided
    pub(crate) fn list_genocided(&self, defquery: char, events: &mut Vec<GameEvent>) {
        let page = self.genocided_page(false);
        if page.is_empty() {
            let genoing = defquery == 'g';
            say(events, Messages::none_genocided(genoing, self.locale));
        }
        for text in page {
            events.push(GameEvent::LogMessage { text });
        }
    }
}
