//! Naming one object (do_name.c `do_oname`, `oname`).

use nethacked_arena::ItemId;
use nethacked_data::{ItemKindId as K, ObjIdx};
use nethacked_i18n::Messages;
use nethacked_types::ItemClass;

use super::{name_from_player, PL_PSIZ};
use crate::events::GameEvent;
use crate::o_init::obj_shuffle_range;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// The question of `do_oname` about `id`: "What do you want to name this
    /// dagger?", or the line C refuses with.
    // C: part of `do_oname` (do_name.c); part of `name_ok` (do_name.c)
    pub fn do_oname_prompt(&mut self, id: ItemId) -> Result<String, String> {
        let locale = self.locale;
        if self.oclass(id) == Some(ItemClass::Coin) {
            return Err(Messages::cannot_verb_gold("name", locale));
        }
        // there's no point in even asking for a name
        if self.otyp(id) == Some(K::SPE_NOVEL) {
            let who = self.ysimple_name2(id);
            return Err(Messages::has_published_name(&who, locale));
        }
        let plural = self.is_plural(id);
        let view = self.observed_view(id);
        Ok(Messages::name_item(&view, plural, locale))
    }

    /// The hero names the object `id`; an empty name takes the old one away.
    // C: do_name.c do_oname
    pub fn do_oname(&mut self, id: ItemId, line: &str, events: &mut Vec<GameEvent>) {
        if let Err(refusal) = self.do_oname_prompt(id) {
            say(events, &refusal);
            return;
        }
        let name = name_from_player(line);
        let artifact = self.arena.items.get(id).map(|o| o.artifact_id.is_some());
        if artifact == Some(true) {
            let oname = self.obj_view_unobserved(id).oname;
            say(
                events,
                &Messages::resists_the_attempt(oname.as_deref(), self.locale),
            );
        } else if self.could_be_artifact(id, &name) {
            // not modelled: an artifact's name: the slip of the hand
            // ("While engraving, your hand slips.", wipeout_text), the
            // literacy conduct, and Sting or Orcrist made by naming (M7)
            say(events, Messages::not_yet(self.locale));
        } else {
            self.oname(id, &name);
        }
    }

    /// Copies `src`'s extra fields to `dst`: the name through `oname`, the
    /// saved monster, its id and the mail command.
    // C: mkobj.c copy_oextra
    pub fn copy_oextra(&mut self, dst: ItemId, src: ItemId) {
        let Some(from) = self.arena.items.get(src).map(|o| o.obj.clone()) else {
            return;
        };
        if let Some(name) = from.oname.as_deref() {
            self.oname(dst, name); // ONAME_SKIP_INVUPD: the engine has no inventory window to update
        }
        if let Some(obj) = self.arena.items.get_mut(dst) {
            obj.obj.omonst = from.omonst.clone();
            obj.obj.omid = from.omid;
            obj.obj.omailcmd = from.omailcmd.clone();
        }
    }

    /// Gives `id` a name of at most `PL_PSIZ - 1` characters; an empty one
    /// takes the name away. An artifact keeps its own.
    // C: do_name.c oname
    pub fn oname(&mut self, id: ItemId, name: &str) {
        // not modelled: `exist_artifact`, `artifact_exists` and what a new
        // artifact changes: `untwoweapon`, `set_artifact_intrinsic`, and the
        // `alter_cost` of an unpaid one (M7)
        if let Some(obj) = self.arena.items.get_mut(id) {
            if obj.artifact_id.is_none() {
                let name: String = name.chars().take(PL_PSIZ - 1).collect();
                obj.obj.oname = (!name.is_empty()).then_some(name);
            }
        }
    }

    /// Whether `name` is an artifact's and `id` could be that artifact as far
    /// as the hero knows. C refuses the name then, or makes the artifact; on
    /// another object it is a name like any other.
    // C: part of `artifact_name` (artifact.c); part of `restrict_name` (artifact.c)
    fn could_be_artifact(&self, id: ItemId, name: &str) -> bool {
        let Some(otyp) = self.obj_idx(id) else {
            return false;
        };
        let name = fuzzy(name);
        self.ruleset.artifacts.iter().any(|a| {
            let called = self.ruleset.item_by_id(a.item);
            called.is_some_and(|d| fuzzy(&d.name) == name)
                && self.same_for_the_hero(otyp, a.base.obj_index())
        })
    }

    /// C `sametype[]` (artifact.c:592): the same type, or two unknown ones of
    /// one look or of one pool of shuffled looks.
    fn same_for_the_hero(&self, otyp: ObjIdx, other: ObjIdx) -> bool {
        if otyp == other {
            return true;
        }
        let look = |idx| {
            self.oc_descr_at(idx)
                .filter(|_| !self.oc_name_known_at(idx))
        };
        let (Some(odesc), Some(odesc2)) = (look(otyp), look(other)) else {
            return false;
        };
        let class = |idx| self.objects.row(idx).class;
        let (lo, hi) = obj_shuffle_range(otyp);
        class(otyp) == class(other) && (odesc == odesc2 || (lo..=hi).contains(&other))
    }
}

/// `name` as C `artifact_name` compares it: without "the ", blanks and dashes,
/// in lower case.
fn fuzzy(name: &str) -> String {
    let name = name.to_lowercase();
    let name = name.strip_prefix("the ").unwrap_or(&name);
    name.replace([' ', '-'], "")
}
