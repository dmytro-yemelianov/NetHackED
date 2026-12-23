//! A monster's name (C do_name.c): the facts of it, which
//! [`nethacked_i18n::monnam`] puts into words, and the naming of monsters
//! ([`naming`]).

use nethacked_arena::{ActorId, ActorRecord, ActorSex, MApType};
use nethacked_data::role_tables::{rank_of, role_stats};
use nethacked_data::{mondata, pmname, MonGender, MonsterDef, MonsterSpeciesId, Ruleset, WornMask};
use nethacked_i18n::monnam::{Keeper, MonsterView, Sex};

use crate::world::SimulationWorld;

mod naming;

/// C `Mgender(mtmp)`: which of a species' names a monster takes.
// C: do_name.c Mgender
pub(crate) fn mgender(mon: &ActorRecord) -> MonGender {
    match mon.sex {
        Some(ActorSex::Female) => MonGender::Female,
        _ => MonGender::Male,
    }
}

/// C `mon_pmname(mon)`: the species' name by the monster's sex. A species of a
/// custom ruleset has one name; a record without a species keeps its own.
// C: do_name.c mon_pmname
pub(crate) fn mon_pmname(def: Option<&MonsterDef>, mon: &ActorRecord) -> String {
    match def {
        Some(MonsterDef { id: Some(id), .. }) => pmname(*id, mgender(mon)).into(),
        Some(def) => def.name.clone(),
        None => mon.name.clone(),
    }
}

/// x_monnam's shopkeeper (do_name.c:919-936): his name, shkname's without its mark
/// (shknam.c), and whether he has a shopkeeper's shape (`usual`).
// C: part of `x_monnam` (do_name.c)
fn keeper_of(mon: &ActorRecord, usual: bool) -> Option<Keeper> {
    let eshk = mon.mon.eshk.as_deref().filter(|_| mon.mon.isshk)?;
    let name = crate::shk::without_prefix(&eshk.shknam).to_string();
    Some(Keeper { name, usual })
}

/// What C's naming functions read of `mon` itself, without the world around
/// it; `spotted` is C's `canspotmon`, `sees` C's `!Blind && !Hallucination`,
/// without which no saddle is told (do_name.c:943). A priest or a minion is
/// one by `SimulationWorld::holy_of`, which knows the gods.
// C: part of `x_monnam` (do_name.c)
pub(crate) fn view_of(
    ruleset: &Ruleset,
    mon: &ActorRecord,
    spotted: bool,
    sees: bool,
) -> MonsterView {
    let def = ruleset.monster_for_actor(mon);
    let is = |rule: fn(&MonsterDef) -> bool| def.is_some_and(rule);
    let pm = |id: MonsterSpeciesId| def.is_some_and(|def| def.id == Some(id));
    let poses = mon.mon.m_ap_type == MApType::Monster;
    let female = mon.sex == Some(ActorSex::Female);
    let unique = def.is_some_and(|def| def.is_unique);
    let player_monster = is(mondata::is_mplayer);
    let rank = def.filter(|_| player_monster).and_then(|def| {
        // the male name is the role's: "caveman", "priest"
        let role = role_stats(pmname(def.id?, MonGender::Male))?;
        Some(rank_of(role, mon.level, female).to_string())
    });
    MonsterView {
        hero: mon.is_player,
        name: mon_pmname(def, mon),
        disguise: poses.then(|| {
            let look = MonsterSpeciesId(mon.mon.mappearance as u16);
            pmname(look, mgender(mon)).into()
        }),
        given_name: mon.mon.mgivenname.clone(),
        keeper: keeper_of(mon, pm(MonsterSpeciesId::SHOPKEEPER)),
        hallucinating: false,
        rank,
        spotted,
        tame: mon.is_tame,
        invisible: mon.mon.minvis,
        saddled: sees && mon.mon.misc_worn_check & WornMask::W_SADDLE.bits() != 0,
        steed: false,
        engulfer: false,
        game_over: false,
        holy: None,
        player_monster,
        proper_name: is(mondata::type_is_pname),
        unique,
        wizard_of_yendor: pm(MonsterSpeciesId::WIZARD_OF_YENDOR),
        ghost: pm(MonsterSpeciesId::GHOST),
        someone: def.is_some_and(|def| {
            mondata::humanoid(def) && !mondata::is_animal(def) && !mondata::mindless(def)
        }),
        sex: match (is(mondata::is_neuter), female) {
            (true, _) => Sex::Neuter,
            (false, true) => Sex::Female,
            (false, false) => Sex::Male,
        },
        gendered: !is(mondata::is_neuter)
            && (is(mondata::humanoid) || unique || is(mondata::type_is_pname)),
        concealed: false,
    }
}

impl SimulationWorld {
    /// The facts the renderers of [`nethacked_i18n::monnam`] need to name `id`.
    // C: part of `x_monnam` (do_name.c)
    pub fn monster_view(&self, id: ActorId) -> MonsterView {
        self.view_of_record(&self.arena.actors[id])
    }

    /// [`Self::monster_view`] for C's `AUGMENT_IT` names (`some_mon_nam`,
    /// `Some_Monnam`): a hallucinating hero's "someone" or "something" for an
    /// unseen monster is `!rn2(2)` (do_name.c:879-881).
    // C: part of `x_monnam` (do_name.c)
    pub(crate) fn augmented_view(&mut self, id: ActorId) -> MonsterView {
        let mut view = self.monster_view(id);
        let known = view.spotted || view.steed || view.engulfer || view.game_over;
        if !known && self.hallucination() {
            view.someone = self.rn2(2) == 0;
        }
        view
    }

    /// [`Self::monster_view`] of a monster whose record the caller holds: one
    /// that is dead or not in the arena.
    // C: part of `x_monnam` (do_name.c)
    pub(crate) fn view_of_record(&self, mon: &ActorRecord) -> MonsterView {
        let sees = !self.blind() && !self.hallucination();
        let mut view = view_of(&self.ruleset, mon, self.canspotmon(mon), sees);
        let steed = self.hero.mount.as_ref().map(|mount| mount.steed_id);
        let steed = steed.and_then(|id| self.arena.actors.get(id));
        view.steed = steed.is_some_and(|steed| steed.mon.birth == mon.mon.birth);
        view.engulfer = self.plight.uswallow && self.is_stuck_to(mon);
        view.game_over = self.game_end().is_some();
        view.hallucinating = self.hallucination();
        view.holy = self.holy_of(mon);
        let astral = self.current_branch == nethacked_types::BranchId::ElementalPlanes;
        if astral {
            // In_endgame: a player monster goes by its role
            view.rank = None;
        }
        let def = self.ruleset.monster_for_actor(mon);
        let high_cleric = def.is_some_and(|def| def.id == Some(MonsterSpeciesId::HIGH_CLERIC));
        let near = crate::props::effects::dist2(mon.coord, self.hero_coord()) <= 2;
        view.concealed = high_cleric && astral && !near && !self.hallucination();
        view
    }

    /// C `mon_nam(mon)` for the texts of the engine: "the newt", "it", "Fido",
    /// and `x_monnam`'s branch of priests and minions, "the priest of Odin".
    // C: do_name.c mon_nam
    pub(crate) fn mon_nam(&self, mon: &ActorRecord) -> String {
        nethacked_i18n::monnam::mon_nam(&self.view_of_record(mon), self.locale)
    }

    /// C `minimal_monnam(mon, ckloc)`: "tame kitten <5,7>", for a debugging
    /// line, whatever the hero knows. `ckloc`: a worm that is not on its
    /// square in the level is named by its tail.
    // C: do_name.c minimal_monnam
    pub fn minimal_monnam(&self, id: ActorId, ckloc: bool) -> String {
        let Some(mon) = self.arena.actors.get(id) else {
            return "[Null monster]".into();
        };
        // not modelled: the texts for a `data` pointer outside `mons[]`
        let (x, y) = (mon.coord.x, mon.coord.y);
        let def = self.ruleset.monster_for_actor(mon);
        let worm = def.is_some_and(|def| def.id == Some(MonsterSpeciesId::LONG_WORM));
        if ckloc && worm && x != 0 && self.m_at(mon.coord) != Some(id) {
            let tail = pmname(MonsterSpeciesId::LONG_WORM_TAIL, mgender(mon));
            return format!("{tail} <{x},{y}>");
        }
        let state = match (mon.is_tame, mon.is_peaceful) {
            (true, _) => "tame ",
            (_, true) => "peaceful ",
            _ => "",
        };
        let mut text = format!("{state}{} <{x},{y}>", mon_pmname(def, mon));
        let cham = mon.mon.cham.as_ref();
        if let Some(def) = cham.and_then(|cham| self.ruleset.monster_for_species(cham)) {
            text += &format!("{{{}}}", mon_pmname(Some(def), mon));
        }
        text
    }

    /// C `christen_monst(mtmp, name)`: gives `mon` a name, cut to what C's
    /// `PL_PSIZ` holds; an empty one takes its name away.
    // C: do_name.c christen_monst; do_name.c new_mgivenname; do_name.c free_mgivenname
    pub fn christen_monst(&mut self, mon: ActorId, name: &str) {
        let name: String = name.chars().take(crate::naming::PL_PSIZ - 1).collect();
        if let Some(m) = self.arena.actors.get_mut(mon) {
            m.mon.mgivenname = (!name.is_empty()).then_some(name);
        }
        // not modelled: update_inventory for a leash (the leash's, M7)
    }
}
