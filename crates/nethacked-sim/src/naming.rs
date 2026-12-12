//! Calling types and naming objects (do_name.c; D2). Neither takes time.
//!
//! A frontend asks first, with the question of [`SimulationWorld::docall_prompt`],
//! [`SimulationWorld::do_oname_prompt`], [`SimulationWorld::namefloorobj_prompt`]
//! or [`SimulationWorld::rename_disco_prompt`], and sends the line in the
//! action. `trycall` asks by itself, in the middle of a command: it leaves a
//! [`PendingQuestion::Call`].

mod floor;
mod oname;

use nethacked_arena::{ItemId, ItemRecord};
use nethacked_core::Reply;
use nethacked_data::object_tables::DEF_INV_ORDER;
use nethacked_data::{objclass, ItemKindId as K, ObjIdx};
use nethacked_i18n::objnam::ObjView;
use nethacked_i18n::Messages;
use nethacked_types::ItemClass;

use crate::discoveries::{disco_append_typename, DiscoLine};
use crate::events::GameEvent;
use crate::question::PendingQuestion;
use crate::world::{say, SimulationWorld};
use nethacked_types::BUFSZ;

/// C `PL_PSIZ` (global.h:404): a name of a type or an object is shorter. C
/// counts bytes; the engine counts characters.
const PL_PSIZ: usize = 63;

/// Runs of blanks become one, none at either end; a newline ends the line.
// C: hacklib.c mungspaces
fn mungspaces(line: &str) -> String {
    let line = line.split('\n').next().unwrap_or_default();
    let words = line.split([' ', '\t']).filter(|word| !word.is_empty());
    words.collect::<Vec<_>>().join(" ")
}

/// The name in the line the player typed.
// C: part of `name_from_player` (do_name.c)
fn name_from_player(line: &str) -> String {
    mungspaces(line).chars().take(PL_PSIZ - 1).collect()
}

impl SimulationWorld {
    /// Whether the player may call the type at `idx`.
    // C: do_name.c objtyp_is_callable
    pub fn objtyp_is_callable(&self, idx: ObjIdx) -> bool {
        use ItemClass as C;
        if self.oc_uname_at(idx).is_some() {
            return true;
        }
        // names would tell the Amulet of Yendor from its imitations
        let yendor = [K::AMULET_OF_YENDOR, K::FAKE_AMULET_OF_YENDOR].map(K::obj_index);
        if yendor.contains(&idx) {
            return false;
        }
        matches!(
            self.objects.row(idx).class,
            C::Amulet
                | C::Scroll
                | C::Potion
                | C::Wand
                | C::Ring
                | C::Gem
                | C::Spellbook
                | C::Armor
                | C::Tool
                | C::Venom
        ) && self.oc_descr_at(idx).is_some()
    }

    /// What `getobj` says of an object that the command cannot take. A fake
    /// Amulet known as one is an ordinary silly thing.
    // C: invent.c silly_thing
    pub fn silly_thing(&self, verb: &str, id: ItemId) -> String {
        let known = self.arena.items.get(id).is_some_and(|o| o.obj.known);
        let amulet = match self.otyp(id) {
            Some(K::AMULET_OF_YENDOR) => true,
            Some(K::FAKE_AMULET_OF_YENDOR) => !known,
            _ => false,
        };
        match amulet && verb == "call" {
            true => Messages::amulet_dislikes_names(self.locale).into(),
            false => Messages::silly_thing(verb, self.locale),
        }
    }

    /// The type of `id` for `#name`'s "the type of an object in inventory",
    /// or the line C refuses with.
    // C: part of `docallcmd` (do_name.c)
    fn type_to_call(&mut self, id: ItemId) -> Result<ObjIdx, String> {
        let locale = self.locale;
        let idx = self.obj_idx(id);
        let Some(idx) = idx.filter(|idx| self.objtyp_is_callable(*idx)) else {
            return Err(match self.oclass(id) {
                Some(ItemClass::Coin) => Messages::cannot_verb_gold("call", locale),
                _ => self.silly_thing("call", id),
            });
        };
        // behave as if examining it in inventory: it may have been picked up
        // while blind
        self.observe_for_name(id);
        match self.dknown(id) {
            true => Ok(idx),
            false => Err(Messages::never_recognize_another(locale).into()),
        }
    }

    /// The question of `docall` about `id`: "Call a brilliant blue potion:".
    /// `None` when C does not ask: [`Self::docall`] then says why.
    pub fn docall_prompt(&mut self, id: ItemId) -> Option<String> {
        let idx = self.type_to_call(id).ok()?;
        Some(self.call_question(idx, &self.obj_view_unobserved(id)))
    }

    /// The hero calls the type of `id` by `name`; an empty one clears the
    /// name it had. Or C's refusal.
    pub fn docall(&mut self, id: ItemId, name: &str, events: &mut Vec<GameEvent>) {
        match self.type_to_call(id) {
            Ok(idx) => self.docall_type(idx, name),
            Err(refusal) => say(events, &refusal),
        }
    }

    /// `docall`'s question about an object of type `idx` that looks like `o`.
    fn call_question(&mut self, idx: ObjIdx, o: &ObjView) -> String {
        self.meet_type(idx);
        Messages::call_type(o, self.locale)
    }

    /// `docall_xname` names a copy of the object, and `xname` observes the
    /// copy: every type C asks about is encountered, unless the hero is blind
    /// or hallucinates.
    fn meet_type(&mut self, idx: ObjIdx) {
        if self.observes() {
            self.discover_object_at(idx, false, true, false);
        }
    }

    /// The line the player gave for the type at `idx`.
    // C: do_name.c docall
    fn docall_type(&mut self, idx: ObjIdx, line: &str) {
        self.meet_type(idx); // the question
        let had_name = self.oc_uname_at(idx).is_some();
        // uncalls the type if all spaces
        let name = mungspaces(&name_from_player(line));
        if name.is_empty() {
            self.set_oc_uname_at(idx, None);
            if had_name {
                self.undiscover_object(idx); // possibly remove from disco[]
            }
        } else {
            self.set_oc_uname_at(idx, Some(name));
            self.discover_object_at(idx, false, true, true); // possibly add to disco[]
        }
    }

    /// If the type of `obj` is neither formally identified nor informally
    /// called something already, the hero is asked to call it.
    // C: do.c trycall
    pub(crate) fn trycall(&mut self, obj: ItemId) {
        if let Some(idx) = self.obj_idx(obj) {
            self.trycall_type(idx, self.obj_view_unobserved(obj));
        }
    }

    /// [`Self::trycall`] of an object the engine has used up already.
    pub(crate) fn trycall_used(&mut self, obj: &ItemRecord) {
        let def = crate::actions::equipment::resolve_item_def(obj, &self.ruleset);
        if let Some(idx) = def.and_then(|def| self.obj_index_of(def)) {
            self.trycall_type(idx, self.record_view(obj));
        }
    }

    /// Asks about a type of which the hero sees `o`. C would ask a second
    /// question after the first; the engine holds one.
    fn trycall_type(&mut self, idx: ObjIdx, o: ObjView) {
        let named = self.oc_name_known_at(idx) || self.oc_uname_at(idx).is_some();
        let waits = self.pending.is_some() || self.ending.game.is_some();
        if named || waits || !o.dknown {
            return;
        }
        let prompt = self.call_question(idx, &o);
        self.pending = Some(PendingQuestion::Call {
            otyp: idx,
            prompt,
            spent: 0,
            rest: None,
        });
    }

    /// The answer to `trycall`'s question. An empty line and Escape leave the
    /// type as it is; the command that asked ends now and takes its time.
    pub(crate) fn answer_call(&mut self, reply: Reply) -> Vec<GameEvent> {
        let mut events = Vec::new();
        if let Some(PendingQuestion::Call {
            otyp, spent, rest, ..
        }) = self.pending.take()
        {
            match reply {
                Reply::Text(line) if !line.is_empty() && !line.starts_with('\x1b') => {
                    self.docall_type(otyp, &line);
                }
                _ => {}
            }
            match rest {
                Some(rest) => self.menu_pickup(rest, &mut events),
                None => self.scheduler.hero_act(spent),
            }
        }
        events
    }

    /// The menu of `rename_disco`: the discoveries the player may call, under
    /// the headings of their classes. Empty when there is none:
    /// [`Self::rename_disco`] then says C's line.
    // C: part of `rename_disco` (o_init.c)
    pub fn callable_discoveries(&self) -> Vec<DiscoLine> {
        let mut lines = Vec::new();
        // the unique items are in their classes; venom takes no name
        for class in DEF_INV_ORDER.iter().copied() {
            let mut types = self.disco_types(class);
            types.retain(|idx| self.objtyp_is_callable(*idx));
            if types.is_empty() {
                continue;
            }
            let heading = Messages::class_name(class, self.locale);
            lines.push(DiscoLine::Heading(heading.into()));
            lines.extend(types.into_iter().map(|idx| DiscoLine::Row {
                text: disco_append_typename(&self.disco_typename(idx), BUFSZ - 1),
                idx,
                number: self.disco_number(idx),
            }));
        }
        lines
    }

    /// The question about the discovery at `idx` (a row of
    /// [`Self::callable_discoveries`]); `None` for another type.
    pub fn rename_disco_prompt(&mut self, idx: ObjIdx) -> Option<String> {
        let listed = self.is_callable_discovery(idx);
        listed.then(|| self.call_question(idx, &self.odummy(idx)))
    }

    /// The hero calls the discovery at `idx` by `name`, as [`Self::docall`].
    // C: o_init.c rename_disco
    pub fn rename_disco(&mut self, idx: ObjIdx, name: &str, events: &mut Vec<GameEvent>) {
        if self.is_callable_discovery(idx) {
            self.docall_type(idx, name);
            return;
        }
        self.rename_disco_refused(events);
    }

    /// `rename_disco` for a row `number` of a list ([`Self::disco_object`]):
    /// a number no list gave is refused as a type the menu does not offer.
    // C: o_init.c rename_disco
    pub fn rename_disco_number(&mut self, number: usize, name: &str, events: &mut Vec<GameEvent>) {
        match self.disco_object(number) {
            Some(idx) => self.rename_disco(idx, name, events),
            None => self.rename_disco_refused(events),
        }
    }

    /// What C says when nothing the menu offers is picked.
    fn rename_disco_refused(&mut self, events: &mut Vec<GameEvent>) {
        let locale = self.locale;
        let mut classes = DEF_INV_ORDER.iter();
        let line = if classes.all(|class| self.disco_types(*class).is_empty()) {
            Messages::havent_discovered_anything(locale).into()
        } else if self.callable_discoveries().is_empty() {
            Messages::no_nameable_discoveries(locale).into()
        } else {
            // C's menu does not offer it
            Messages::silly_thing("call", locale)
        };
        say(events, &line);
    }

    fn is_callable_discovery(&self, idx: ObjIdx) -> bool {
        let rows = self.callable_discoveries();
        rows.iter()
            .any(|line| matches!(line, DiscoLine::Row { idx: i, .. } if *i == idx))
    }

    /// `rename_disco`'s `odummy`: one object of type `idx`, seen.
    fn odummy(&self, idx: ObjIdx) -> ObjView {
        let uses_known = idx.index() < ObjIdx::COUNT && objclass(idx).uses_known;
        ObjView {
            typ: self.type_view(idx),
            known: !uses_known,
            armor_simple: match self.objects.row(idx).class {
                ItemClass::Armor => self.armor_type_name(idx, true),
                _ => "armor",
            },
            ..ObjView::default()
        }
    }
}

/// `#name`'s commands, as the actions give them.
impl SimulationWorld {
    /// The object at `item` of the pack, or C's line for a wrong letter.
    fn named_item(&self, item: usize, events: &mut Vec<GameEvent>) -> Option<ItemId> {
        let id = self.invent().get(item).copied();
        if id.is_none() {
            say(events, Messages::no_such_object(self.locale));
        }
        id
    }

    /// `ActionAst::CallType`.
    pub(crate) fn call_type(&mut self, item: usize, name: &str, events: &mut Vec<GameEvent>) {
        if let Some(id) = self.named_item(item, events) {
            self.docall(id, name, events);
        }
    }

    /// `ActionAst::NameItem`.
    pub(crate) fn name_item(&mut self, item: usize, name: &str, events: &mut Vec<GameEvent>) {
        if let Some(id) = self.named_item(item, events) {
            self.do_oname(id, name, events);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_trimmed_and_cut_by_characters() {
        assert_eq!(name_from_player("  a \t b  \nc"), "a b");
        let long = "ї".repeat(70);
        assert_eq!(name_from_player(&long), "ї".repeat(62));
        // the blank the cut leaves at the end of an object's name stays
        let line = format!("{} b", "a".repeat(61));
        assert_eq!(name_from_player(&line), format!("{} ", "a".repeat(61)));
    }
}
