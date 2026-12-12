//! `#enhance`: C's menu of skills (weapon.c `enhance_weapon_skill`,
//! `add_skills_to_menu`), and the same list for the dumplog (`show_skills`).

use nethacked_core::skills::{can_advance, could_advance, peaked_skill};
use nethacked_data::RoleId;
use nethacked_i18n::Messages;
use nethacked_sim::{ActionAst, SimulationWorld};
use nethacked_types::{Skill, SkillTree};

use super::Arm;
use crate::command::{MenuMode, Plan, Prompt, PromptKind, Reply};
use crate::getobj::Answers;
use crate::menus::{auto_line, heading, line, MenuAsk};
use crate::session::AgentSession;

/// C `MAXULEV`.
const MAXULEV: u32 = 30;

/// One line of C's skill list: a heading, a legend or a skill's row; the
/// skill is set on a row a pick advances.
pub(crate) struct SkillLine {
    pub(crate) text: String,
    pub(crate) skill: Option<Skill>,
    /// C `add_menu_heading`: a range's name, nothing else.
    pub(crate) heading: bool,
}

impl AgentSession {
    /// The menu, `PICK_ONE` when a skill can advance (its rows lettered in
    /// order, as tty letters them), else shown with nothing to pick. A pick
    /// is the engine's `Enhance`: `skill_advance`, C's "You feel you could
    /// be more dangerous!" and the tip. Not modelled: wizard mode's
    /// practice column and "Advance skills without practice?".
    // C: weapon.c enhance_weapon_skill
    pub(super) fn enhance(&self, answers: &mut Answers) -> Arm {
        let w = self.world();
        let loc = w.locale;
        let tree = &w.hero.skills;
        let shown = || Skill::ALL.into_iter().filter(|s| !tree.restricted(*s));
        let to_advance = shown().filter(|s| can_advance(tree, *s)).count();
        let lines = enhance_lines(w);
        let title = Messages::enhance_menu_title(to_advance > 0, loc).to_string();
        if to_advance == 0 {
            return match answers.take() {
                Some(_) => Ok(Plan::Show(Vec::new())),
                None => Err(ask(title, page(lines))),
            };
        }
        let rows = lines.into_iter().map(|l| match l.skill {
            Some(_) => (l.skill, auto_line(l.text, None)),
            None if l.heading => (None, heading(l.text)),
            None => (None, line(l.text, "")),
        });
        let ask = MenuAsk {
            id: "enhance",
            title,
            how: MenuMode::One,
        };
        let picked = ask.select(rows.collect(), answers)?.unwrap_or_default();
        Ok(match picked.first() {
            Some((skill, _)) => Plan::Act(ActionAst::Enhance(*skill)),
            None => Plan::Show(Vec::new()),
        })
    }
}

fn ask(text: String, kind: PromptKind) -> Reply {
    Reply::Ask(Prompt {
        id: "select_menu:enhance".into(),
        text,
        kind,
    })
}

fn page(lines: Vec<SkillLine>) -> PromptKind {
    PromptKind::Page {
        lines: lines.into_iter().map(|l| l.text).collect(),
    }
}

/// The menu's lines: the legend when a row is flagged "*" or "#", a blank
/// line after it, then C `add_skills_to_menu`, selectable when any skill
/// can, could or did peak.
// C: weapon.c enhance_weapon_skill
fn enhance_lines(w: &SimulationWorld) -> Vec<SkillLine> {
    let loc = w.locale;
    let tree = &w.hero.skills;
    let shown = || Skill::ALL.into_iter().filter(|s| !tree.restricted(*s));
    let to_advance = shown().filter(|s| can_advance(tree, *s)).count();
    let eventually = shown().filter(|s| !can_advance(tree, *s) && could_advance(tree, *s));
    let eventually = eventually.count();
    let flagged = |s: &Skill| !can_advance(tree, *s) && !could_advance(tree, *s);
    let maxxed = shown()
        .filter(|s| flagged(s) && peaked_skill(tree, *s))
        .count();
    let text = |text: String| SkillLine {
        text,
        skill: None,
        heading: false,
    };
    let mut lines = Vec::new();
    if eventually > 0 {
        let level = w.arena.actors.get(w.player_id).map_or(1, |p| p.level);
        lines.push(text(Messages::enhance_may(
            eventually,
            level < MAXULEV,
            loc,
        )));
    }
    if maxxed > 0 {
        lines.push(text(Messages::enhance_peaked(maxxed, loc)));
    }
    if eventually > 0 || maxxed > 0 {
        lines.push(text(String::new()));
    }
    lines.extend(skill_lines(w, to_advance + eventually + maxxed > 0));
    lines
}

/// C `add_skills_to_menu(win, selectable, FALSE)`: each range's heading,
/// then its unrestricted skills, names padded to the longest. A skill that
/// can advance has its letter in front; when `selectable`, the others keep
/// the letter's room, "*" for one that could and "#" for one that peaked.
// C: weapon.c add_skills_to_menu
pub(crate) fn skill_lines(w: &SimulationWorld, selectable: bool) -> Vec<SkillLine> {
    let loc = w.locale;
    let tree = &w.hero.skills;
    // C martial_bonus(): Samurai or Monk; there is no Samurai role yet
    let martial = w.role_id == Some(RoleId::Monk);
    let name = |s: Skill| Messages::skill_name(s, martial, loc);
    let shown = Skill::ALL.into_iter().filter(|s| !tree.restricted(*s));
    let longest = shown.map(|s| name(s).chars().count()).max().unwrap_or(0);
    let mut lines = Vec::new();
    for (pass, range) in ranges().into_iter().enumerate() {
        lines.push(SkillLine {
            text: Messages::skill_range(pass, loc).into(),
            skill: None,
            heading: true,
        });
        for skill in range.iter().copied().filter(|s| !tree.restricted(*s)) {
            let advance = selectable && can_advance(tree, skill);
            let prefix = prefix(tree, skill, selectable);
            let level = Messages::skill_level_name(tree.level(skill), loc);
            lines.push(SkillLine {
                text: Messages::skill_row(prefix, name(skill), longest, level),
                skill: advance.then_some(skill),
                heading: false,
            });
        }
    }
    lines
}

fn prefix(tree: &SkillTree, skill: Skill, selectable: bool) -> &'static str {
    match () {
        _ if !selectable || can_advance(tree, skill) => "",
        _ if could_advance(tree, skill) => "  * ",
        _ if peaked_skill(tree, skill) => "  # ",
        _ => "    ",
    }
}

/// C `skill_ranges[]`: fighting, weapon, then spellcasting skills.
// C: weapon.c skill_ranges
fn ranges() -> [&'static [Skill]; 3] {
    let at = |s: Skill| Skill::ALL.iter().position(|x| *x == s).unwrap_or(0);
    let all: &'static [Skill] = &Skill::ALL;
    let span = |first, last| &all[at(first)..=at(last)];
    [
        span(Skill::FIRST_H_TO_H, Skill::LAST_H_TO_H),
        span(Skill::FIRST_WEAPON, Skill::LAST_WEAPON),
        span(Skill::FIRST_SPELL, Skill::LAST_SPELL),
    ]
}
