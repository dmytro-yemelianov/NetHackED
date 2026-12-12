//! The end window (C `end.c really_done`): the tombstone (C `rip.c
//! genl_outrip`) for the ends C draws one for, then the farewell and the
//! summary of the game.

use nethacked_arena::ActorSex;
use nethacked_i18n::Messages;
use nethacked_sim::{EndHow, GameEnd, SimulationWorld};
use nethacked_types::{BranchId, Locale};

use crate::save::Greeting;
use crate::valuables::valuables_lines;

/// C `rip_txt[]` (`rip.c`, not `NH320_DEDICATION`) with the three carved
/// words left out: they go in by [`center`] in the locale.
const RIP_TXT: [&str; 15] = [
    "                       ----------",
    "                      /          \\",
    "                     /            \\",
    "                    /              \\",
    "                   /                \\",
    "                  /                  \\",
    "                  |                  |",
    "                  |                  |",
    "                  |                  |",
    "                  |                  |",
    "                  |                  |",
    "                  |                  |",
    "                  |                  |",
    "                 *|     *  *  *      | *",
    "        _________)/\\\\_//(\\/(/\\)/\\//\\/|_)_______",
];
const STONE_LINE_CENT: usize = 28;
const STONE_LINE_LEN: usize = 16;
const NAME_LINE: usize = 6;
const GOLD_LINE: usize = 7;
const DEATH_LINE: usize = 8;
const YEAR_LINE: usize = 12;

// C: rip.c center
fn center(stone: &mut [Vec<char>], line: usize, text: &[char]) {
    let row = &mut stone[line];
    let start = STONE_LINE_CENT.saturating_sub((text.len() + 1) >> 1);
    for (i, c) in text.iter().enumerate() {
        match row.get_mut(start + i) {
            Some(slot) => *slot = *c,
            None => row.push(*c),
        }
    }
}

// C: rip.c genl_outrip (the stone's 15 lines)
pub(crate) fn tombstone(name: &str, gold: i64, death: &str, year: i32, loc: Locale) -> Vec<String> {
    let mut stone: Vec<Vec<char>> = RIP_TXT.iter().map(|l| l.chars().collect()).collect();
    for (i, word) in Messages::rip_words(loc).iter().enumerate() {
        center(&mut stone, 2 + i, &word.chars().collect::<Vec<_>>());
    }
    let name: Vec<char> = name.chars().take(STONE_LINE_LEN).collect();
    center(&mut stone, NAME_LINE, &name);
    let cash = gold.clamp(0, 999_999_999);
    center(
        &mut stone,
        GOLD_LINE,
        &format!("{cash} Au").chars().collect::<Vec<_>>(),
    );
    let mut dpx: Vec<char> = death.chars().collect();
    for line in DEATH_LINE..YEAR_LINE {
        let i0 = death_break(&dpx);
        center(&mut stone, line, &dpx[..i0]);
        let skip = usize::from(dpx.get(i0) == Some(&' '));
        dpx.drain(..(i0 + skip).min(dpx.len()));
    }
    center(
        &mut stone,
        YEAR_LINE,
        &format!("{year:4}").chars().collect::<Vec<_>>(),
    );
    stone.into_iter().map(|l| l.into_iter().collect()).collect()
}

/// Where C cuts a death description for one line of the stone.
fn death_break(dpx: &[char]) -> usize {
    let mut i0 = dpx.len();
    if i0 <= STONE_LINE_LEN {
        return i0;
    }
    let mut i = STONE_LINE_LEN;
    while i > 0 && i0 > STONE_LINE_LEN {
        if dpx[i] == ' ' {
            i0 = i;
        }
        i -= 1;
    }
    if i == 0 {
        i0 = STONE_LINE_LEN;
    }
    i0
}

/// C `really_done`'s dungeon number of a branch (`dungeon.lua` order).
pub(crate) fn dnum(branch: BranchId) -> i32 {
    match branch {
        BranchId::DungeonsOfDoom | BranchId::RogueLevel => 0,
        BranchId::Gehennom | BranchId::WizardsTower => 1,
        BranchId::GnomishMines => 2,
        BranchId::Quest => 3,
        BranchId::Sokoban => 4,
        BranchId::FortLudios => 5,
        BranchId::VladsTower => 6,
        BranchId::AstralPlane => 7,
    }
}

pub(crate) fn is_female(w: &SimulationWorld) -> bool {
    let hero = w.arena.actors.get(w.player_id);
    hero.and_then(|p| p.sex) == Some(ActorSex::Female)
}

/// The hero's name, as C's `svp.plname`.
pub(crate) fn hero_name(w: &SimulationWorld) -> String {
    Greeting::of(w).name.to_string()
}

// C: end.c really_done (the farewell and the summary)
pub(crate) fn summary(w: &SimulationWorld, end: &GameEnd) -> Vec<String> {
    let loc = w.locale;
    let g = Greeting::of(w);
    let role = if end.how == EndHow::Ascended {
        Messages::demigod(is_female(w), loc).to_string()
    } else {
        g.role.clone()
    };
    let bye = Messages::goodbye(&w.role_name, loc);
    let how = end.how as usize;
    let first = if matches!(end.how, EndHow::Escaped | EndHow::Ascended) {
        Messages::escaped_with(end.how == EndHow::Ascended, end.score, loc)
    } else {
        let dungeon = Messages::dungeon_name(dnum(w.current_branch), loc);
        let single = matches!(
            w.current_branch,
            BranchId::FortLudios | BranchId::AstralPlane
        );
        let level = (!single).then(|| w.shown_level());
        Messages::ended_in(how, dungeon, level, end.score, loc)
    };
    let hero = w.arena.actors.get(w.player_id);
    let (level, maxhp) = hero.map_or((1, 0), |p| (p.level, p.max_hp));
    let moves = i64::try_from(end.turn).unwrap_or(i64::MAX);
    let mut lines = vec![
        Messages::farewell(bye, g.name, &role, loc),
        String::new(),
        first,
    ];
    lines.extend(valuables_lines(w, end));
    lines.extend([
        Messages::gold_and_moves(i64::from(w.player_gold), moves, loc),
        Messages::level_and_hp(level, maxhp, how, loc),
        String::new(),
    ]);
    lines
}

/// The killer as the stone and the summary tell it.
pub(crate) fn death_text(w: &SimulationWorld) -> String {
    w.killer_text().unwrap_or_default()
}

/// C `really_done`'s end window: the tombstone for an end before
/// `GENOCIDED`, then the summary.
pub(crate) fn end_window(w: &SimulationWorld, end: &GameEnd, year: i32) -> Vec<String> {
    let mut lines = Vec::new();
    if end.how < EndHow::Genocided {
        let gold = i64::from(w.player_gold);
        lines.push(String::new());
        lines.extend(tombstone(
            &hero_name(w),
            gold,
            &death_text(w),
            year,
            w.locale,
        ));
        lines.extend([String::new(), String::new()]);
    }
    lines.extend(summary(w, end));
    lines
}
