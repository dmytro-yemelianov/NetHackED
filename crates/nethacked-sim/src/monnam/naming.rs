//! Naming a monster (do_name.c). It takes no time. A frontend asks with the
//! question of [`SimulationWorld::mgivenname_prompt`] and sends the line to
//! [`SimulationWorld::do_mgivenname`], which also says why C refuses.

use nethacked_arena::{ActorId, MApType};
use nethacked_data::{mondata, MonsterDef, MonsterSpeciesId};
use nethacked_i18n::monnam::{distant_monnam, pronoun_gender, Article, Sex};
use nethacked_i18n::Messages;
use nethacked_types::{Coord, Locale};

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::naming::name_from_player;
use crate::props::effects::dist2;
use crate::wish::text::{fuzzymatch, strstri};
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// The question about the monster at `at`; `None` when C does not ask:
    /// [`Self::do_mgivenname`] then says why.
    // C: part of `do_mgivenname` (do_name.c)
    pub fn mgivenname_prompt(&self, at: Coord) -> Option<String> {
        let mon = self.monster_to_name(at).ok()?;
        let who = distant_monnam(&self.monster_view(mon), Article::The, self.locale);
        Some(Messages::name_monster(&who, self.locale))
    }

    /// The hero calls the monster at `at` by the name in `line`. One with a
    /// name of its own keeps that, and C says so.
    // C: do_name.c do_mgivenname
    pub fn do_mgivenname(&mut self, at: Coord, line: &str, events: &mut Vec<GameEvent>) {
        let mon = match self.monster_to_name(at) {
            Ok(mon) => mon,
            Err(refusal) => return say(events, &refusal),
        };
        if line.is_empty() {
            return; // the question was cancelled
        }
        let name = name_from_player(line);
        match self.refuses_name(mon, &name) {
            Some(refusal) => say(events, &refusal),
            None => self.christen_monst(mon, &name),
        }
    }

    /// The monster at `at`, or what C says instead.
    // C: part of `do_mgivenname` (do_name.c)
    fn monster_to_name(&self, at: Coord) -> Result<ActorId, String> {
        let loc = self.locale;
        if self.hallucination() {
            return Err(Messages::never_recognize_it(loc).into());
        }
        let hero = self.hero_coord();
        if at == hero {
            let steed = self.hero.mount.as_ref().map(|mount| mount.steed_id);
            let spots = |id: &ActorId| {
                let steed = self.arena.actors.get(*id);
                steed.is_some_and(|steed| self.canspotmon(steed))
            };
            return steed.filter(spots).ok_or_else(|| {
                let name = &self.arena.actors[self.player_id].name;
                Messages::creature_cannot_be_renamed(self.beautiful(), name, loc)
            });
        }
        let nobody = || Messages::no_monster_there(loc).to_string();
        let Some(id) = self.actor_at(at) else {
            // the engulfer is drawn around the hero
            let around = self.plight.uswallow && dist2(at, hero) <= 2;
            return self.plight.ustuck.filter(|_| around).ok_or_else(nobody);
        };
        let mon = &self.arena.actors[id];
        let poses = matches!(mon.mon.m_ap_type, MApType::Furniture | MApType::Object);
        match self.sensemon(mon) || (self.canseemon(mon) && !poses) {
            true => Ok(id),
            false => Err(nobody()),
        }
    }

    /// Unique monsters have names or titles of their own; priests, minions,
    /// shopkeepers and ghosts take no other.
    // C: part of `do_mgivenname` (do_name.c)
    fn refuses_name(&self, id: ActorId, name: &str) -> Option<String> {
        let mon = &self.arena.actors[id];
        let def = self.ruleset.monster_for_actor(mon);
        let unique = def.is_some_and(|def| def.is_unique) && !mon.mon.ispriest;
        let ghost = def.is_some_and(|def| def.id == Some(MonsterSpeciesId::GHOST));
        let takes_none = mon.mon.ispriest || mon.mon.isminion || mon.mon.isshk || ghost;
        if !unique && !takes_none {
            return None;
        }
        let who = distant_monnam(&self.monster_view(id), Article::The, self.locale);
        let refusal = || match unique {
            true => Messages::dislikes_being_called_names(&who, self.locale),
            false if self.keeper_can_answer(id) => {
                Messages::shk_im_not(&self.shkname(id), name, self.locale)
            }
            false => Messages::will_not_accept_the_name(&who, name, self.locale),
        };
        Some(self.alreadynamed(id, &who, name).unwrap_or_else(refusal))
    }

    /// Whether `id` is a shopkeeper who can tell the hero his name.
    // C: do_name.c do_mgivenname
    fn keeper_can_answer(&self, id: ActorId) -> bool {
        let m = &self.arena.actors[id].mon;
        let helpless = m.msleeping || !m.mcanmove;
        let speaks = |d: &MonsterDef| !d.msound.is_animal_noise();
        m.isshk && !(self.deaf() || helpless) && self.mdat(id).is_some_and(speaks)
    }

    /// What C says to a `name` that takes away the one the monster has, or is
    /// much like it, or like a name it does not take. `who` is how the
    /// question called it; C compares with its English name.
    // C: do_name.c alreadynamed
    fn alreadynamed(&self, id: ActorId, who: &str, name: &str) -> Option<String> {
        let loc = self.locale;
        let mon = &self.arena.actors[id];
        let view = self.monster_view(id);
        let def = self.ruleset.monster_for_actor(mon);
        let rider = def.is_some_and(mondata::is_rider);
        let sex = pronoun_gender(&view, false);
        if name.is_empty() {
            let has_name = view.given_name.is_some() || view.proper_name || mon.mon.isshk;
            let its = if rider { Sex::Neuter } else { sex };
            return Some(Messages::would_rather_keep(who, its, !has_name, loc));
        }
        let en = distant_monnam(&view, Article::The, Locale::En);
        let is_like = |part: &str| fuzzymatch(name.as_bytes(), part.as_bytes(), b" -_");
        // "the Oracle" as "Oracle", "invisible Orcus" as "Orcus", "the
        // priest of Crom" as "Crom"
        let the = en.get(..4).filter(|the| the.eq_ignore_ascii_case("the "));
        let after = |word: &str| strstri(en.as_bytes(), word).map(|p| &en[p + word.len()..]);
        let parts = [the.map(|_| &en[4..]), after("invisible "), after(" of ")];
        if is_like(&en) || is_like(who) || parts.into_iter().flatten().any(is_like) {
            let it = (!rider).then_some(sex);
            return Some(Messages::is_already_called(who, it, loc));
        }
        let juiblex = def.is_some_and(|def| def.id == Some(MonsterSpeciesId::JUIBLEX));
        // typed: the player's misspelling, C `!strcmpi(usrbuf, "Jubilex")`
        let misspelt = name.eq_ignore_ascii_case("Jubilex");
        (juiblex && misspelt && after("Juiblex").is_some())
            .then(|| Messages::dislikes_being_called(who, name, loc))
    }

    /// C `beautiful()`: how the hero looks, by her charisma.
    // C: apply.c beautiful
    fn beautiful(&self) -> &'static str {
        // not modelled: poly_gender's neuter and non-humanoid forms (M7)
        let female = self.flags_female();
        match self.acurr(Attr::Cha) {
            25.. => "sublime",
            19.. => "splendorous",
            16.. if female => "beautiful",
            16.. => "handsome",
            14.. if female => "winsome",
            14.. => "amiable",
            11.. => "cute",
            9.. => "plain",
            6.. => "homely",
            4.. => "ugly",
            _ => "hideous",
        }
    }
}
