//! Naming one object (do_name.c `do_oname`, `oname`).

use nethacked_arena::ItemId;
use nethacked_core::conducts::record_read;
use nethacked_data::artifacts::{artifact_marks, ArtifactDef, SPFX_RESTR};
use nethacked_data::{ItemKindId as K, ObjIdx};
use nethacked_i18n::Messages;
use nethacked_types::{ItemClass, ONAME_KNOW_ARTI, ONAME_VIA_NAMING};
use rand::Rng;

use super::{name_from_player, PL_PSIZ};
use crate::events::GameEvent;
use crate::o_init::obj_shuffle_range;
use crate::trap::parts::Part;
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
        } else {
            let name = self.engraved_name(id, name, events);
            self.oname_as(id, &name, ONAME_VIA_NAMING | ONAME_KNOW_ARTI, events);
        }
    }

    /// What `do_oname` engraves for `name`: an artifact's name in its own
    /// spelling where the object may become it, and a slip of the hand where
    /// it may not.
    // C: do_name.c do_oname
    fn engraved_name(&mut self, id: ItemId, name: String, events: &mut Vec<GameEvent>) -> String {
        let Some(a) = self.artifact_name(&name) else {
            return name;
        };
        let same = self.otyp(id) == Some(a.base);
        if !(self.restrict_name(id, &a) || same && self.exist_artifact(&a.id)) {
            // the right type: naming will change it into an artifact, so use
            // canonical capitalization (Sting or Orcrist)
            return if same { self.artiname(&a) } else { name };
        }
        // the hand slip scuffs one or two letters as if the text had been
        // trodden upon, of "Foo of Bar" only in "the Foo of Bar"
        let aname = self.artiname(&a);
        let (the, rest) = aname.split_at(if aname.starts_with("The ") { 4 } else { 0 });
        // C rnd_on_display_rng: the engine has no second stream, so a copy of
        // the first gives the numbers and the game's draws stay C's
        let mut display = self.rng.clone();
        let mut worn = rest.to_owned();
        while worn == rest {
            worn = self.wipeout_text(&worn, display.random_range(0..2) + 1, 0);
        }
        let hand = self.body_part(self.player_id, Part::Hand);
        say(events, &Messages::hand_slips_engraving(hand, self.locale));
        let name = format!("{the}{worn}");
        say(events, &Messages::you_engrave_name(&name, self.locale));
        // violate illiteracy conduct since hero attempted to write a valid
        // artifact name
        record_read(&mut self.conducts);
        name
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
    /// takes the name away. An artifact keeps its own. No artifact's name
    /// comes here ([`Self::oname_as`]).
    // C: do_name.c oname
    pub fn oname(&mut self, id: ItemId, name: &str) {
        if let Some(obj) = self.arena.items.get_mut(id) {
            if obj.artifact_id.is_none() {
                let name: String = name.chars().take(PL_PSIZ - 1).collect();
                obj.obj.oname = (!name.is_empty()).then_some(name);
            }
        }
    }

    /// C `oname(obj, name, flags)`: the name of an artifact makes an object of
    /// its type that artifact, unless it is in the game already: then the
    /// object keeps the name it has.
    // C: do_name.c oname
    pub(crate) fn oname_as(
        &mut self,
        id: ItemId,
        name: &str,
        flags: u32,
        events: &mut Vec<GameEvent>,
    ) {
        let otyp = self.otyp(id);
        let rules = std::sync::Arc::clone(&self.ruleset);
        let called = |a: &&ArtifactDef| Some(a.base) == otyp && self.artiname(a) == name;
        match rules.artifacts.iter().find(called) {
            Some(a) => self.oname_artifact(id, &a.id, flags, events),
            None => self.oname(id, name),
        }
    }

    /// C `artifact_name(name, &otyp, TRUE)`: the artifact that `name` means.
    // C: artifact.c artifact_name
    pub(crate) fn artifact_name(&self, name: &str) -> Option<ArtifactDef> {
        let name = fuzzy(name);
        let called = |a: &&ArtifactDef| fuzzy(&self.artiname(a)) == name;
        self.ruleset.artifacts.iter().find(called).cloned()
    }

    /// C `restrict_name(otmp, name)` for the name of the artifact `a`: the
    /// object could be that artifact as far as the hero knows, and she may not
    /// make it by naming.
    // C: artifact.c restrict_name
    fn restrict_name(&self, otmp: ItemId, a: &ArtifactDef) -> bool {
        let spfx = artifact_marks(&a.id).map_or(0, |(spfx, ..)| spfx);
        let same = (self.obj_idx(otmp))
            .is_some_and(|otyp| self.same_for_the_hero(otyp, a.base.obj_index()));
        same && (a.nogen || spfx & SPFX_RESTR != 0 || self.arena.items[otmp].quantity > 1)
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
