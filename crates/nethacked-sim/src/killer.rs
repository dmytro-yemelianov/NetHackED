//! C end.c `done_in_by`'s killer: how a monster that killed the hero is
//! named. The forms the engine can mark are the unique monster, the
//! temple priest and the minion (C `ispriest`, `isminion`, by
//! `priestname`), the ghost of a bones file (its name "ghost of
//! `<hero>`"), an invisible, a hallucinogen-distorted and a named monster.
//! Not modelled: the shopkeeper (his name, which the makers do not give
//! yet, L3), the imitators ("imitating",
//! "disguised as", "in bat form", text, M8) and the bones file's "of"
//! (`has_ebones`, M8).

use nethacked_arena::{ActorRecord, ActorSex};
use nethacked_core::peace::A_NONE;
use nethacked_data::mondata::type_is_pname;
use nethacked_data::{get_pantheon_for_role, MonsterDef, MonsterSpeciesId as M};
use nethacked_i18n::grammar::just_an;
use nethacked_i18n::monnam::Article;
use nethacked_types::{Alignment, BranchId};

use crate::end::Killer;
use crate::monnam::mon_pmname;
use crate::priest::bogon_is_pname;
use crate::props::effects::dist2;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `done_in_by`'s `svk.killer`: "the X" (`KILLED_BY`) for a unique
    /// monster unless its name is a proper name, "the ghost of <name>"
    /// (`KILLED_BY`) for a named ghost, "priest of <god>" for a temple
    /// priest, else the species name and "called <name>" (`KILLED_BY_AN`);
    /// "invisible " and "hallucinogen-distorted " before the name.
    // C: end.c done_in_by
    pub(crate) fn done_in_by_killer(&self, mon: &ActorRecord) -> Killer {
        let def = self.ruleset.monster_for_actor(mon);
        let ghost = def.is_some_and(|d| d.id == Some(M::GHOST));
        // the bones file's ghost keeps its hero's name in its own
        let bones = mon.name.strip_prefix("ghost of ").filter(|_| ghost);
        let given = mon.mon.mgivenname.as_deref().or(bones);
        let priest = mon.mon.ispriest || mon.mon.isminion;
        let mut buf = String::new();
        // "killed by the high priest" alone isn't
        let lone_high_priest = |d: &&MonsterDef| d.id == Some(M::HIGH_CLERIC) && !mon.mon.ispriest;
        let unique = def.filter(|d| d.is_unique && !lone_high_priest(d));
        if unique.is_some_and(|d| !type_is_pname(d)) || (ghost && given.is_some()) {
            buf.push_str("the ");
        }
        let by = unique.is_some() || (ghost && given.is_some());
        if mon.mon.minvis {
            buf.push_str("invisible ");
        }
        if self.hallucination() && self.canspotmon(mon) {
            buf.push_str("hallucinogen-distorted ");
        }
        if ghost {
            buf.push_str("ghost");
            given.inspect(|n| buf.push_str(&format!(" of {n}")));
        // not modelled: "Mr. Izchak, the shopkeeper" of an `isshk`: the
        // makers do not give the keeper his name yet (L3)
        } else if priest {
            // m_monnam suppresses "the" plus "invisible", and it overrides
            // the effect of Hallucination on priestname
            let mut seen = mon.clone();
            seen.mon.minvis = false;
            let name = self.priestname(&seen, Article::None, true, false);
            buf.push_str(name.strip_prefix("the ").unwrap_or(&name));
        } else {
            buf.push_str(&def.map_or_else(|| mon.name.clone(), |d| d.name.clone()));
            given.inspect(|n| buf.push_str(&format!(" called {n}")));
        }
        if by {
            Killer::by(buf)
        } else {
            Killer::an(buf)
        }
    }

    /// C `priestname(mon, article, reveal_high_priest, pname)`: "the priest
    /// of Tyr", "a high priestess of Moloch", "an invisible renegade Angel
    /// of Crom". `do_hallu` is C's `Hallucination`, which `x_monnam` blocks
    /// for the true name; `mon.mon.minvis`, which it may clear, its `minvis`.
    // C: priest.c priestname
    pub(crate) fn priestname(
        &self,
        mon: &ActorRecord,
        article: Article,
        reveal_high_priest: bool,
        do_hallu: bool,
    ) -> String {
        let def = self.ruleset.monster_for_actor(mon);
        let id = def.and_then(|d| d.id);
        let (aligned_priest, high_priest) =
            (id == Some(M::ALIGNED_CLERIC), id == Some(M::HIGH_CLERIC));
        // not modelled: rndmonnam, the random name of a hallucination and its
        // code (M8)
        let (mut what, whatcode) = (mon_pmname(def, mon), '\0');
        if !mon.mon.ispriest && !mon.mon.isminion {
            return what; // should never happen... caller must be confused
        }
        if mon.mon.ispriest || aligned_priest || high_priest {
            let female = mon.sex == Some(ActorSex::Female);
            what = (if do_hallu {
                "poohbah"
            } else if female {
                "priestess"
            } else {
                "priest"
            })
            .into();
        }
        let mut pname = String::new();
        if article != Article::None && (!do_hallu || !bogon_is_pname(whatcode)) {
            pname = priest_article(article, high_priest, &what).into();
        }
        // pname[] contains "" or {"a ","an ","the "}
        invisible_renegade(&mut pname, mon);
        if mon.mon.ispriest || aligned_priest {
            if high_priest {
                pname.push_str(if do_hallu { "grand " } else { "high " });
            }
        } else if mon.tameness > 0 && what.eq_ignore_ascii_case("Angel") {
            pname.push_str("guardian ");
        }
        pname.push_str(&what);
        // same as distant_monnam(), more or less...
        let astral = self.current_branch == BranchId::AstralPlane;
        let next2u = dist2(mon.coord, self.hero_coord()) <= 2; // C m_next2u
        let gameover = self.game_end().is_some();
        if do_hallu || !high_priest || reveal_high_priest || !astral || next2u || gameover {
            pname.push_str(&format!(" of {}", self.priest_gname(mon)));
        }
        pname
    }

    /// C `halu_gname(mon_aligntyp(mon))` of `priestname`: the god of the
    /// priest's shrine or the minion's.
    // C: priest.c priestname
    fn priest_gname(&self, mon: &ActorRecord) -> String {
        // not modelled: halu_gname's random god of a hallucination (M7)
        let god = match self.mon_aligntyp(mon) {
            A_NONE => None,
            a if a > 0 => Some(Alignment::Lawful),
            0 => Some(Alignment::Neutral),
            _ => Some(Alignment::Chaotic),
        };
        self.align_gname(god)
    }

    /// C `align_gname`: the hero's pantheon's god of `align`; Moloch for
    /// none (C `A_NONE`).
    // C: pray.c align_gname
    pub(crate) fn align_gname(&self, align: Option<Alignment>) -> String {
        let (Some(role), Some(align)) = (self.role_id, align) else {
            return "Moloch".into();
        };
        let p = get_pantheon_for_role(role);
        match align {
            Alignment::Lawful => p.lawful.name,
            Alignment::Neutral => p.neutral.name,
            Alignment::Chaotic => p.chaotic.name,
            Alignment::Unaligned => "Moloch".into(),
        }
    }
}

/// C `priestname`'s "invisible " and "renegade " after the article in
/// `pname`, which they may change.
// C: priest.c priestname
fn invisible_renegade(pname: &mut String, mon: &ActorRecord) {
    if mon.mon.minvis {
        if pname == "a " {
            *pname = "an ".into(); // avoid "a invisible priest"
        }
        pname.push_str("invisible ");
    }
    if mon.mon.isminion && mon.mon.emin.as_ref().is_some_and(|e| e.renegade) {
        if pname == "an " && !mon.mon.minvis {
            *pname = "a ".into(); // avoid "an renegade Angel"
        }
        pname.push_str("renegade ");
    }
}

/// The article of C `priestname`: "the " for `ARTICLE_THE` and `ARTICLE_YOUR`
/// and a high priest's `ARTICLE_A`, "an " before "Angel", else `just_an`.
// C: priest.c priestname
fn priest_article(article: Article, high_priest: bool, what: &str) -> &'static str {
    if article == Article::The || article == Article::Your || (article == Article::A && high_priest)
    {
        "the "
    } else if what == "Angel" {
        // bypass just_an(); it would yield "" due to treating capital A as
        // indicating a personal name
        "an "
    } else {
        just_an(what)
    }
}
