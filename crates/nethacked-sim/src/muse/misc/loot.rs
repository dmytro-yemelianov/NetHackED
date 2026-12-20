//! A monster takes things out of a container it carries (C muse.c
//! `mloot_container`, `MUSE_BAG`).

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_data::ItemKindId as K;
use nethacked_i18n::monnam::MonsterView;
use nethacked_i18n::{objnam, Messages};
use nethacked_types::Buc;

use crate::events::GameEvent;
use crate::props::effects::dist2;
use crate::seduce::sex_of;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `mloot_container(mon, container, vismon)`: `mon` takes up to four
    /// things out of `container`, fewer as it empties. 2 when it took one,
    /// else 0.
    // C: muse.c mloot_container
    pub(super) fn mloot_container(
        &mut self,
        mon: ActorId,
        container: ItemId,
        vismon: bool,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let otyp = self.otyp(container);
        if self.mloot_refuses(container) {
            return 0;
        }
        let takeout_count = self.takeout_count();
        let howfar = dist2(self.arena.actors[mon].coord, self.hero_coord());
        let view = self.monster_view(mon);
        // mhe once, so that a hallucinating hero's pronoun stays the same
        let he = vismon.then(|| sex_of(self.mon_gender(mon)).he(self.locale));
        let pronoun = he.unwrap_or_default();
        let (mut contnr_nam, mut res) = (None::<String>, 0);
        for takeout_indx in 0..takeout_count {
            // it might have taken everything
            let contents = self.arena.items_in_container(container);
            if contents.is_empty() {
                break;
            }
            // fewer as the container empties
            let nitems = contents.len() as u32;
            if self.rn2(nitems + 1) == 0 {
                break;
            }
            let xobj = contents[self.rn2(nitems) as usize];
            // the hero no longer knows what is in it
            self.arena.items[container].obj.cknown = false;
            if contnr_nam.is_none() {
                // xname sets dknown, distant_name might depending on its
                // own idea about nearness
                contnr_nam = Some(match howfar <= 7 * 7 {
                    true => self.xname_observe(container),
                    false => self.distant_name(container, objnam::xname),
                });
            }
            let cname = contnr_nam.as_deref().unwrap_or_default();
            let frozen = self.corpse_freeze_snapshot(xobj);
            // out, so that can_carry weighs the container without it
            self.arena.set_location(xobj, ItemLocation::Limbo); // obj_extract_self
            if self.can_carry(mon, xobj) != 0 {
                if vismon {
                    let said = (&view, cname, pronoun);
                    self.mloot_line(said, howfar, takeout_indx, xobj, events);
                }
                if otyp == Some(K::ICE_BOX) {
                    self.apply_corpse_freeze_transitions(frozen);
                }
                self.mpickobj(mon, xobj, events);
                res = 2;
            } else if self.mloot_put_back(container, xobj) {
                break;
            }
        }
        res
    }

    /// `mloot_container`'s number of things to take out: 1 to 4 by `rn2(10)`.
    // C: muse.c mloot_container
    fn takeout_count(&mut self) -> i32 {
        match self.rn2(10) {
            4..=6 => 2,
            7 | 8 => 3,
            9 => 4,
            _ => 1,
        }
    }

    /// `mloot_container`'s refusals: an empty or locked container, a cursed
    /// bag of holding or of tricks, Schroedinger's box.
    // C: muse.c mloot_container
    fn mloot_refuses(&self, container: ItemId) -> bool {
        let c = &self.arena.items[container];
        let otyp = self.otyp(container);
        if self.arena.items_in_container(container).is_empty() || c.locked {
            return true;
        }
        // FIXME of C: a cursed bag of holding
        let mbag = matches!(otyp, Some(K::BAG_OF_HOLDING | K::BAG_OF_TRICKS));
        (mbag && c.buc == Buc::Cursed) || (otyp == Some(K::LARGE_BOX) && c.enchantment == 1)
    }

    /// `mloot_container`'s line for `xobj`: the monster rummages (`Norep`)
    /// when not next to the hero, else it removes the first thing and its
    /// pronoun the rest.
    // C: muse.c mloot_container
    fn mloot_line(
        &mut self,
        said: (&MonsterView, &str, &str),
        howfar: i64,
        takeout_indx: i32,
        xobj: ItemId,
        events: &mut Vec<GameEvent>,
    ) {
        let (view, cname, pronoun) = said;
        if howfar > 2 {
            let line = Messages::rummages_through(view, cname, self.locale);
            self.norep(events, &line);
            return;
        }
        let name = self.doname_observe(xobj); // C doname: xname sets dknown
        let line = if takeout_indx == 0 {
            Messages::removes_from(view, &name, cname, self.locale)
        } else {
            Messages::pronoun_removes(pronoun, &name, self.locale)
        };
        say(events, &line);
    }

    /// `mloot_container`'s thing `mon` cannot carry, back in the container
    /// (the order of what is in it is not kept); true when it was the only
    /// one.
    // C: muse.c mloot_container
    fn mloot_put_back(&mut self, container: ItemId, xobj: ItemId) -> bool {
        // an achievement prize might be marked nomerge already
        let already_nomerge = self.arena.items[xobj].obj.nomerge;
        let just_xobj = self.arena.items_in_container(container).is_empty();
        self.arena.items[xobj].obj.nomerge = true;
        let xobj = self.add_to_container(container, xobj);
        if !already_nomerge {
            self.arena.items[xobj].obj.nomerge = false;
        }
        self.container_weight(container);
        just_xobj
    }
}
