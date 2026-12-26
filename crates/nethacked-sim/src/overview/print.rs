//! The overview's lines of one level (dungeon.c `print_mapseen`).

use nethacked_core::get_role_quest_config_or_default;
use nethacked_data::mondata::type_is_pname;
use nethacked_data::monster_tables::SHTYPES;
use nethacked_dungeon::room::rtype::SHOPBASE;
use nethacked_i18n::{HereMark, Messages, OverviewFeatures, OverviewNote, OverviewWay};
use nethacked_types::{Locale, BUFSZ};

use super::chain::of_interest;
use super::recalc::msa_of;
use super::OverviewRow;
use crate::dungeon::{Branch, BranchType, MapSeen};
use crate::end::EndHow;
use crate::world::SimulationWorld;

/// C `shop_string(rtype)`: the kind of a shop; 0 is several that differ.
// C: dungeon.c shop_string
fn shop_string(rtype: u8) -> &'static str {
    match i32::from(rtype) - i32::from(SHOPBASE) {
        shoptype if shoptype < 0 => "untended shop",
        shoptype => SHTYPES
            .get(shoptype as usize)
            .map_or("shop?", |sh| sh.annotation.unwrap_or(sh.name)),
    }
}

/// C `br_string2(br)`: what joins the level to the branch.
// not modelled: "Sealed portal" of a hero expelled from the quest
// (u.uevent.qexpelled) (M8)
// C: dungeon.c br_string2
fn br_string2(br: &Branch) -> OverviewWay {
    let up = br.end1_up;
    match br.typ {
        BranchType::Portal => OverviewWay::Portal { sealed: false },
        BranchType::NoEnd1 => OverviewWay::Connection,
        BranchType::NoEnd2 => OverviewWay::OneWay { up },
        BranchType::Stair => OverviewWay::Stairs { up },
    }
}

impl SimulationWorld {
    /// C `print_mapseen(win, mptr, final, how, printdun)`: the level's rows,
    /// after its dungeon's heading if `printdun`. `fin` is C's `final`: -1 for
    /// a menu, 0 in play, 1 for a hero who lived, 2 for one who died.
    // C: dungeon.c print_mapseen
    pub(super) fn print_mapseen(
        &self,
        mptr: &MapSeen,
        fin: i32,
        how: i32,
        printdun: bool,
        rows: &mut Vec<OverviewRow>,
    ) {
        if printdun {
            rows.push(OverviewRow::heading(self.overview_heading(mptr)));
        }
        rows.push(OverviewRow {
            level: Some(mptr.lev),
            ..OverviewRow::text(self.overview_level_line(mptr, fin, how))
        });
        if mptr.flags.forgot {
            return;
        }
        let loc = self.locale;
        let mut lines = Vec::new();
        if of_interest(&mptr.feat) {
            lines.push(self.overview_features(mptr));
        }
        let leader = self.ldrname();
        let note = self.overview_note(mptr, &leader);
        lines.extend(note.map(|note| Messages::overview_note(note, loc)));
        // the quest's entrance may be a big room or the Rogue level too
        if mptr.flags.quest_summons {
            lines.push(Messages::overview_note(
                OverviewNote::Summoned(&leader),
                loc,
            ));
        }
        lines.extend(self.overview_branch(mptr));
        self.overview_dead(mptr, fin, &mut lines);
        rows.extend(lines.into_iter().map(OverviewRow::text));
    }

    /// `print_mapseen`'s `depthstart`: the quest and Fort Ludios appear to
    /// start at level 1, to match other text.
    // C: dungeon.c print_mapseen
    fn overview_depthstart(&self, dnum: i16) -> i32 {
        let top = &self.dungeon.topology;
        if dnum == top.quest_dnum || dnum == top.knox_level.dnum {
            1
        } else {
            self.dungeon.dungeons[dnum as usize].depth_start
        }
    }

    /// `print_mapseen`'s heading: the dungeon and the levels she reached.
    // C: dungeon.c print_mapseen
    fn overview_heading(&self, mptr: &MapSeen) -> String {
        let def = self.dungeon.def(mptr.lev);
        let start = self.overview_depthstart(mptr.lev.dnum);
        let name = Messages::dungeon_name(i32::from(mptr.lev.dnum), self.locale);
        let up = self.dungeon.builds_up(mptr.lev);
        let reached = start + i32::from(def.dunlev_ureached) - 1;
        // no negative numbers in the endgame
        let span = if def.dunlev_ureached == def.entry_lev || self.lev_in_endgame(mptr.lev) {
            None
        } else if up {
            Some((start + i32::from(def.entry_lev) - 1, reached))
        } else {
            Some((start, reached))
        };
        Messages::overview_dungeon(name, span, up, self.locale)
    }

    /// `print_mapseen`'s line of the level: its number, name and whether the
    /// hero is there.
    // C: dungeon.c print_mapseen
    fn overview_level_line(&self, mptr: &MapSeen, fin: i32, how: i32) -> String {
        let loc = self.locale;
        let level = self.overview_depthstart(mptr.lev.dnum) + i32::from(mptr.lev.dlevel) - 1;
        let tab = if fin != -1 { "   " } else { "" };
        let endgame = self.lev_in_endgame(mptr.lev);
        let mut line = format!("{tab}{}", Messages::overview_level(level, endgame, loc));
        if self.wizard() {
            // wizmode prints out proto dungeon names for clarity
            if let Some(slev) = self.Is_special(mptr.lev) {
                line += &format!(" [{}]", slev.proto);
            }
        }
        if let Some(custom) = &mptr.custom {
            line += &format!(" \"{custom}\"");
        }
        if self.u_uz() == mptr.lev {
            let mark = if fin <= 0 || (fin == 1 && how == EndHow::Ascended as i32) {
                HereMark::Are
            } else if fin == 1 && how == EndHow::Escaped as i32 {
                HereMark::LeftFrom
            } else {
                HereMark::Were
            };
            line += Messages::overview_here(mark, loc);
        }
        line
    }

    /// `print_mapseen`'s line of shops, altars and furniture.
    // C: dungeon.c print_mapseen
    fn overview_features(&self, mptr: &MapSeen) -> String {
        let feat = &mptr.feat;
        let align = self.hero_alignment();
        // only print out altar's god if they are all to your god
        let mine = feat.msalign != 0 && feat.msalign == msa_of(align);
        let god = mine.then(|| self.align_gname(Some(align)));
        let features = OverviewFeatures {
            nshop: feat.nshop,
            shop: shop_string(feat.shoptype),
            ntemple: feat.ntemple,
            naltar: feat.naltar,
            god: god.as_deref(),
            nthrone: feat.nthrone,
            nfount: feat.nfount,
            nsink: feat.nsink,
            ngrave: feat.ngrave,
            ntree: feat.ntree,
        };
        Messages::overview_features(&features, self.locale)
    }

    /// `print_mapseen`'s note of a special level; they exclude each other.
    // C: dungeon.c print_mapseen
    fn overview_note<'a>(&'a self, mptr: &MapSeen, leader: &'a str) -> Option<OverviewNote<'a>> {
        use OverviewNote as N;
        let f = &mptr.flags;
        let top = &self.dungeon.topology;
        Some(if f.oracle {
            N::Oracle
        } else if mptr.lev.dnum == top.sokoban_dnum {
            N::Sokoban {
                solved: f.sokosolved,
            }
        } else if f.bigroom {
            N::BigRoom
        } else if f.roguelevel {
            N::Rogue
        } else if self.dungeon.is_level(mptr.lev, top.qstart_level) {
            if self.quest_state.qcompleted {
                N::QuestCompleted(leader)
            } else if f.questing {
                N::QuestGiven(leader)
            } else {
                N::QuestHome {
                    no_way_back: f.notreachable,
                }
            }
        } else if f.ludios {
            N::Ludios
        } else if f.castle {
            N::Castle(self.tunesuffix(f.castletune))
        } else if f.valley {
            N::Valley
        } else if f.vibrating_square {
            N::Gateway
        } else if f.msanctum {
            N::Sanctum
        } else {
            return None;
        })
    }

    /// C `tunesuffix`: the tune of the drawbridge, as far as she knows it.
    // C: dungeon.c tunesuffix
    fn tunesuffix(&self, castletune: bool) -> Option<Option<&str>> {
        match self.plight.uevent.uheard_tune {
            0 => None,
            2 if castletune => Some(Some(&self.dungeon.tune)),
            _ if castletune => Some(None),
            _ => None,
        }
    }

    /// C `ldrname()`: the quest's leader, "the" before a name that is not
    /// their own.
    // C: questpgr.c ldrname
    fn ldrname(&self) -> String {
        let name = get_role_quest_config_or_default(self.role_name()).leader_name;
        if self.locale != Locale::En {
            return nethacked_i18n::t_monster(name, self.locale);
        }
        let mut all = self.ruleset.monsters.iter();
        let pname = all.find(|m| m.name == name).is_none_or(type_is_pname);
        format!("{}{name}", if pname { "" } else { "the " })
    }

    /// `print_mapseen`'s line of the way to another dungeon.
    // C: dungeon.c print_mapseen
    fn overview_branch(&self, mptr: &MapSeen) -> Option<String> {
        let id = mptr.br?;
        let br = self.dungeon.branches.iter().find(|br| br.id == id)?;
        let to = Messages::dungeon_name(i32::from(br.end2.dnum), self.locale);
        // the levels are in the order of their numbers: tell which one a
        // branch that goes up leads to, unless it's the end game
        let up = br.end1_up && !self.lev_in_endgame(br.end2);
        let level = up.then(|| self.dungeon.depth(br.end2));
        let way = br_string2(br);
        Some(Messages::overview_branch(way, to, level, self.locale))
    }

    /// `print_mapseen`'s dead: the hero, if she died here, and those whose
    /// bones the level holds.
    // C: dungeon.c print_mapseen
    fn overview_dead(&self, mptr: &MapSeen, fin: i32, lines: &mut Vec<String>) {
        let loc = self.locale;
        let died_here = self.u_uz() == mptr.lev && fin == 2;
        let mut dead = Vec::new();
        if let Some(end) = self.game_end().filter(|_| died_here) {
            let mut text = self.formatkiller(&end.killer, end.how, BUFSZ, loc);
            // rephrase a few death reasons to work with "you"
            for (from, to) in [
                (" himself", " yourself"),
                (" herself", " yourself"),
                (" his ", " your "),
                (" her ", " your "),
            ] {
                text = text.replacen(from, to, 1);
            }
            dead.push((None, text));
        }
        let known = |bonesknown| bonesknown || self.wizard() || fin > 0;
        let places = mptr.final_resting_place.iter();
        dead.extend(
            places
                .filter(|bp| known(bp.bonesknown))
                .map(|bp| (Some(bp.who.as_str()), bp.how.clone())),
        );
        if dead.is_empty() {
            return;
        }
        lines.push(Messages::overview_resting_place(loc));
        let last = dead.len() - 1;
        for (i, (who, how)) in dead.iter().enumerate() {
            lines.push(Messages::overview_rests(*who, how, i < last, loc));
        }
    }
}
