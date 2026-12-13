//! What the hero is told of a monster that dresses (the lines of C worn.c
//! `m_dowear_type`).

use nethacked_arena::{ActorId, ItemId};
use nethacked_i18n::monnam::{y_monnam, MonsterView};
use nethacked_i18n::{objnam, Messages, Shines};

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

/// What the hero knew of the monster before its visibility changed.
pub(super) struct SeenBefore {
    /// C `nambuf`: its name.
    pub(super) mon: MonsterView,
    /// C `sawmon`: she saw it with her eyes.
    pub(super) sawmon: bool,
    /// C `sawloc`: she saw its square.
    sawloc: bool,
}

impl SimulationWorld {
    // C: part of m_dowear_type (worn.c)
    pub(super) fn seen_before_wearing(&self, mon: ActorId) -> SeenBefore {
        let m = &self.arena.actors[mon];
        SeenBefore {
            mon: self.monster_view(mon),
            sawmon: self.canseemon(m),
            sawloc: self.cansee(m.coord),
        }
    }

    /// "The orc removes an orcish helm and puts on a dwarvish iron helm."
    /// `old`, `best` are no longer marked as worn.
    // C: part of m_dowear_type (worn.c)
    pub(super) fn mon_puts_on(
        &mut self,
        mon: &MonsterView,
        old: Option<ItemId>,
        best: ItemId,
        autocurse: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let oldarm = old.map(|old| self.distant_name(old, objnam::doname));
        let newarm = self.distant_name(best, objnam::doname);
        let line = Messages::mon_puts_on(mon, oldarm.as_deref(), &newarm, self.locale);
        say(events, &line);
        if autocurse {
            let item = self.simpleonames(best);
            let plural = self.is_plural(best);
            say(
                events,
                &Messages::mon_armor_glows_black(mon, &item, plural, self.locale),
            );
        }
    }

    /// The new light of `best`, which `mon` has just put on.
    // C: part of m_dowear_type (worn.c)
    pub(super) fn mon_armor_shines(
        &mut self,
        mon: ActorId,
        best: ItemId,
        before: &SeenBefore,
        events: &mut Vec<GameEvent>,
    ) {
        let at = self.arena.actors[mon].coord;
        if !self.arena.items[best].obj.lamplit || !self.cansee(at) {
            return;
        }
        let light = self.arti_light_description(best);
        let seen = if before.sawmon {
            Shines::Begins // could already see monster
        } else if self.canseemon(&self.arena.actors[mon]) {
            Shines::Revealed // didn't see it until new light
        } else if before.sawloc {
            Shines::SomethingBegins // saw location but not invisible monster
        } else {
            Shines::Something // didn't see location until new light
        };
        // C's Something names no object, and does not observe it
        let named = matches!(seen, Shines::Begins | Shines::Revealed);
        let item = if named {
            self.mon_yname2(mon, best)
        } else {
            String::new()
        };
        let plural = self.is_plural(best);
        say(
            events,
            &Messages::mon_armor_shines(seen, &item, plural, light, self.locale),
        );
    }

    /// C `Yname2(obj)` of what `mon` carries: "The orc's orcish helm".
    // C: objnam.c Yname2, shk.c mon_owns
    pub(super) fn mon_yname2(&mut self, mon: ActorId, obj: ItemId) -> String {
        let owner = y_monnam(&self.monster_view(mon), self.locale);
        let item = self.cxname_observe(obj);
        Messages::mon_yname2(&owner, &item, self.locale)
    }

    /// If she could see the monster but now cannot, it put on a cloak of
    /// invisibility, whose kind she now knows.
    // C: part of m_dowear_type (worn.c)
    pub(super) fn mon_vanished(
        &mut self,
        mon: ActorId,
        best: ItemId,
        before: &SeenBefore,
        events: &mut Vec<GameEvent>,
    ) {
        let m = &self.arena.actors[mon];
        let changed = before.sawmon != self.canseemon(m);
        if !changed || !m.mon.minvis || self.see_invisible() {
            return;
        }
        say(
            events,
            &Messages::suddenly_cannot_see(&before.mon, self.locale),
        );
        if let Some(otyp) = self.otyp(best) {
            self.makeknown(otyp);
        }
    }
}
