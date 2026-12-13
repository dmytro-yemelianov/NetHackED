//! A monster's name (C do_name.c). Lane `sight` (N1) fills it; X1 wrote the seams.

use nethacked_arena::ActorId;
use nethacked_i18n::monnam::MonsterView;

use crate::world::SimulationWorld;

impl SimulationWorld {
    /// The facts the renderers of [`nethacked_i18n::monnam`] need to name `id`:
    /// its name, the article and whether the hero spots it. Stub (N1): what
    /// today's `mon_nam` reads.
    // C: do_name.c x_monnam (the facts it reads)
    pub fn monster_view(&self, id: ActorId) -> MonsterView {
        self.entered_stub("monster_view");
        let mon = &self.arena.actors[id];
        MonsterView {
            name: mon.name.clone(),
            article: crate::peace::monnam_article(&self.ruleset, &mon.name),
            spotted: self.canspotmon(mon),
            tame: mon.is_tame,
            given_name: mon.mon.mgivenname.clone(),
        }
    }

    /// C `christen_monst(mtmp, name)` (do_name.c): the hero names `mon`. Stub
    /// (N1): sets `mgivenname`; an empty name takes it away.
    // C: do_name.c christen_monst
    pub fn christen_monst(&mut self, mon: ActorId, name: &str) {
        self.entered_stub("christen_monst");
        if let Some(m) = self.arena.actors.get_mut(mon) {
            m.mon.mgivenname = (!name.is_empty()).then(|| name.to_owned());
        }
    }
}
