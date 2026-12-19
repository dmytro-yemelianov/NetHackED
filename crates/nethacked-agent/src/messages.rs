//! The engine's message text: what a step says, the `^P` ring and top-line pages.
//!
//! [`messages_for`] turns a step's events into lines, [`MessageRing`] keeps the
//! last lines for `^P`, and [`pack_messages`] packs lines into the pages of the
//! tty top line (`win/tty/topl.c`). Which page a frontend shows, and when it
//! waits for a key at `--More--`, is frontend state and stays out of here.

use nethacked_arena::ActorId;
use nethacked_i18n::{
    objnam::{ObjView, Whose},
    t, BlowVerb, Messages,
};
use nethacked_sim::GameEvent;
use nethacked_types::{DoorState, Locale};
use std::collections::VecDeque;

/// Lines kept for `^P`: `iflags.msg_history = 20` (`options.c:7177`).
pub const RING_CAPACITY: usize = 20;

/// Columns the tty keeps free for `--More--` (`win/tty/topl.c:264`).
const MORE_ROOM: usize = 8;

/// The tty width the `^P` ring packs for (C `CO` of an 80-column terminal).
const RING_COLUMNS: usize = 80;

/// Lines shown for the events of one step, in order.
///
/// `LogMessage` is shown as is. `AttackLanded` / `AttackMissed` are skipped
/// when the engine said C's line for that exchange; otherwise they get the
/// generic hit / miss text. C's lines are melee's (the next line is the
/// hero's [`Messages::you_strike`], [`Messages::you_miss`] or
/// [`Messages::you_pretend_friendly`], or the engine's [`Messages::attack_hit`]
/// with the same damage or [`Messages::attack_miss`])
/// and a missile's (C `dothrow.c tmiss` before a miss: the line before is
/// [`Messages::missile_misses`] or, with the target unseen,
/// [`Messages::missile_misses_unseen`]; `thitmonst` after a hit: the next line is
/// [`Messages::missile_hits`], or [`Messages::you_kill`] after a lethal one),
/// and a blow that said its own line before (C `hittxt`: the line before is
/// [`Messages::boomerang_splinters`]).
/// `DoorToggled` Open / Closed prints "The door opens." / "The door closes."
/// (C: `lock.c:906`, `:1040`); a broken door prints nothing here (the kick
/// says its own line). Level changes and every other event print nothing.
pub fn messages_for(events: &[GameEvent], locale: Locale) -> Vec<String> {
    let text = |i: Option<usize>| match i.and_then(|i| events.get(i)) {
        Some(GameEvent::LogMessage { text }) => Some(text.as_str()),
        _ => None,
    };
    events
        .iter()
        .enumerate()
        .filter_map(|(i, ev)| {
            let around = Around {
                prev: text(i.checked_sub(1)),
                next: text(Some(i + 1)),
            };
            event_line(ev, around, locale)
        })
        .collect()
}

/// [`messages_for`] of a step of the game whose hero is `hero`. The generic
/// hit and miss lines are the hero's ("You hit the monster"); a monster's
/// blow says C's lines (mhitu.c `hitmsg`, `missmu`), so its event gets none.
pub fn step_messages(events: &[GameEvent], hero: ActorId, locale: Locale) -> Vec<String> {
    let theirs = |e: &&GameEvent| {
        matches!(e, GameEvent::AttackLanded { attacker, .. }
            | GameEvent::AttackMissed { attacker, .. } if *attacker != hero)
    };
    let kept: Vec<GameEvent> = events.iter().filter(|e| !theirs(e)).cloned().collect();
    messages_for(&kept, locale)
}

/// The engine lines just before and after an event.
#[derive(Clone, Copy)]
struct Around<'e> {
    prev: Option<&'e str>,
    next: Option<&'e str>,
}

fn event_line(ev: &GameEvent, around: Around<'_>, loc: Locale) -> Option<String> {
    let is =
        |line: Option<&str>, template: String| line.is_some_and(|l| matches_shape(l, &template));
    let missile = &ObjView::plain(SENT_A, 1);
    match ev {
        GameEvent::LogMessage { text } => Some(text.clone()),
        GameEvent::AttackLanded { damage, lethal, .. } => {
            let next = around.next;
            let paired = is(next, Messages::attack_hit(SENT_A, SENT_B, *damage, loc))
                || BlowVerb::ALL.iter().any(|v| {
                    [".", "!"]
                        .iter()
                        .any(|e| is(next, Messages::you_strike(*v, SENT_B, e, loc)))
                })
                || [".", "!"]
                    .iter()
                    .any(|f| is(next, Messages::missile_hits(missile, None, SENT_B, f, loc)))
                || (*lethal
                    && [false, true]
                        .iter()
                        .any(|d| is(next, Messages::you_kill(*d, SENT_B, loc))))
                // a line that set C's hittxt, which hmon_hitmon_msg_hit then
                // leaves alone (uhitm.c:913, :1642)
                || [false, true].iter().any(|m| {
                    is(
                        around.prev,
                        Messages::boomerang_splinters(SENT_B, *m, missile, loc),
                    )
                });
            (!paired).then(|| Messages::tui_hit(*damage, *lethal, loc))
        }
        GameEvent::AttackMissed { .. } => {
            let paired = is(around.next, Messages::attack_miss(SENT_A, SENT_B, loc))
                || is(around.next, Messages::you_miss(SENT_B, loc))
                || is(around.next, Messages::you_pretend_friendly(SENT_B, loc))
                || is(
                    around.prev,
                    Messages::missile_misses(missile, None, SENT_B, loc),
                )
                || is(
                    around.prev,
                    Messages::missile_misses_unseen(missile, Whose::default(), None, loc),
                );
            (!paired).then(|| t("tui.miss", loc).to_string())
        }
        GameEvent::DoorToggled { new_state, .. } => match new_state {
            DoorState::Open => Some(Messages::door_opens(loc).to_string()),
            DoorState::Closed => Some(Messages::door_closes(loc).to_string()),
            _ => None,
        },
        _ => None,
    }
}

/// Placeholders for the attacker and target names when a combat line is built
/// as a template (control characters never occur in a name, and the i18n name
/// lookup returns an unknown name unchanged).
const SENT_A: &str = "\u{1}";
const SENT_B: &str = "\u{2}";

/// [`matches_template`] for a template that starts with C's `The()`: that
/// article is left off a proper name ("Sting hits the jackal."), so a line
/// that starts with a capital instead of "The " is a proper name's.
fn matches_shape(text: &str, template: &str) -> bool {
    match template.strip_prefix("The ") {
        Some(bare) if !text.starts_with("The ") && text.starts_with(char::is_uppercase) => {
            matches_template(text, bare)
        }
        _ => matches_template(text, template),
    }
}

/// True when `text` is `template` with its name placeholders filled in: the
/// fixed parts before, between and after the names all match, in order.
fn matches_template(text: &str, template: &str) -> bool {
    let parts: Vec<&str> = template.split(['\u{1}', '\u{2}']).collect();
    let [head, middle @ .., tail] = parts.as_slice() else {
        return text == template;
    };
    let Some(rest) = text.strip_prefix(head).and_then(|r| r.strip_suffix(tail)) else {
        return false;
    };
    let mut rest = rest;
    for part in middle {
        match rest.find(part) {
            Some(at) => rest = &rest[at + part.len()..],
            None => return false,
        }
    }
    true
}

/// The last [`RING_CAPACITY`] top lines, oldest first (`win/tty/topl.c`
/// `remember_topl`).
#[derive(Debug, Clone, Default)]
pub struct MessageRing {
    lines: VecDeque<String>,
}

impl MessageRing {
    /// Keep one step's lines as the top lines C showed for them: packed as
    /// [`pack_messages`] packs them, without the `--More--`.
    pub fn push_step(&mut self, lines: &[String], locale: Locale) {
        let more = Messages::more_label(locale).chars().count() + 1;
        for page in pack_pages(lines, RING_COLUMNS, more) {
            self.push(page);
        }
    }

    /// Keep one top line as it is.
    pub fn push(&mut self, line: String) {
        self.lines.push_back(line);
        while self.lines.len() > RING_CAPACITY {
            self.lines.pop_front();
        }
    }

    pub fn lines(&self) -> Vec<String> {
        self.lines.iter().cloned().collect()
    }

    pub fn clear(&mut self) {
        self.lines.clear();
    }
}

/// Pack one step's lines into top-line pages of at most `width` characters.
///
/// C: `win/tty/topl.c update_topl`. A line joins the page with two spaces while
/// `len(page) + len(line) + 3 < width - 8` and it does not start with "You die";
/// otherwise the page ends with " --More--" (localized) and a new one starts. A
/// line too long for a page with its " --More--" wraps at a space into pages
/// of its own, and nothing joins its last piece (C: the top line has more than
/// one row, `topl.c:285-298`, so `cw->cury != 0`). A word longer than a page
/// stays whole. No text is dropped; lengths count characters.
pub fn pack_messages(lines: &[String], width: usize, locale: Locale) -> Vec<String> {
    let more = format!(" {}", Messages::more_label(locale));
    let mut pages = pack_pages(lines, width, more.chars().count());
    let last = pages.len().saturating_sub(1);
    for page in &mut pages[..last] {
        page.push_str(&more);
    }
    pages
}

/// [`pack_messages`] without the `--More--`; `more` is its width with the space.
fn pack_pages(lines: &[String], width: usize, more: usize) -> Vec<String> {
    let room = width.saturating_sub(MORE_ROOM);
    let wrap = width.saturating_sub(more).max(1);
    let mut pages: Vec<String> = Vec::new();
    // The page being built, and whether a line may still join it.
    let mut cur: Option<(String, bool)> = None;
    for line in lines.iter().filter(|l| !l.is_empty()) {
        if let Some((page, true)) = cur.as_mut() {
            if joins(page, line, room) {
                page.push_str("  ");
                page.push_str(line);
                continue;
            }
        }
        pages.extend(cur.take().map(|(page, _)| page));
        let mut pieces = wrap_line(line, wrap);
        let joinable = pieces.len() == 1;
        cur = pieces.pop().map(|last| (last, joinable));
        pages.extend(pieces);
    }
    pages.extend(cur.map(|(page, _)| page));
    pages
}

/// C `update_topl`: room for `line` on the current page.
fn joins(page: &str, line: &str, room: usize) -> bool {
    page.chars().count() + line.chars().count() + 3 < room && !line.starts_with("You die")
}

/// Split `line` into pieces of at most `limit` characters at spaces. With no
/// space within the limit the first space after it is used; a line without
/// any space stays whole (`topl.c:285-298`).
fn wrap_line(line: &str, limit: usize) -> Vec<String> {
    let mut pieces = Vec::new();
    let mut rest: Vec<char> = line.chars().collect();
    while rest.len() > limit {
        let cut = (1..=limit)
            .rev()
            .find(|&i| rest[i] == ' ')
            .or_else(|| (limit + 1..rest.len()).find(|&i| rest[i] == ' '));
        let Some(cut) = cut else { break };
        let piece: String = rest[..cut].iter().collect();
        let tail: String = rest[cut + 1..].iter().collect();
        if !piece.trim_end().is_empty() {
            pieces.push(piece.trim_end().to_string());
        }
        rest = tail.trim_start().chars().collect();
    }
    if !rest.is_empty() {
        pieces.push(rest.into_iter().collect());
    }
    pieces
}

#[cfg(test)]
mod tests {
    use super::*;
    use nethacked_i18n::monnam::{mon_nam, monnam_cap, victim_nam, MonsterView};

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    fn pack(lines: &[String]) -> Vec<String> {
        pack_messages(lines, 80, Locale::En)
    }

    /// A blow stays one line whatever the engine calls the monster: "It" for
    /// one the hero does not spot, "Fido", "the peaceful gnome lord".
    #[test]
    fn a_blow_is_one_line_whoever_it_names() {
        let jackal = MonsterView {
            name: "jackal".into(),
            ..MonsterView::default()
        };
        let mut spotted = jackal.clone();
        spotted.spotted = true;
        let mut pet = spotted.clone();
        (pet.tame, pet.given_name) = (true, Some("Hits Misses".into()));
        let (attacker, target) = Default::default();
        let hit = |lethal| GameEvent::AttackLanded {
            attacker,
            target,
            damage: 3,
            lethal,
        };
        let miss = GameEvent::AttackMissed { attacker, target };
        for loc in [Locale::En, Locale::Uk] {
            for view in [&jackal, &spotted, &pet] {
                let (who, whom) = (monnam_cap(view, loc), mon_nam(view, loc));
                let lines = [
                    (hit(false), Messages::attack_hit(&who, "Ann", 3, loc)),
                    (hit(false), Messages::attack_hit("Ann", &whom, 3, loc)),
                    (miss.clone(), Messages::attack_miss(&who, "Ann", loc)),
                    (miss.clone(), Messages::attack_miss("Ann", &whom, loc)),
                    // the hero's, C's missum and hmon_hitmon_msg_hit
                    (
                        hit(false),
                        Messages::you_strike(BlowVerb::Hit, &whom, "!", loc),
                    ),
                    (
                        hit(false),
                        Messages::you_strike(BlowVerb::Lash, &whom, ".", loc),
                    ),
                    (miss.clone(), Messages::you_miss(&whom, loc)),
                    (miss.clone(), Messages::you_pretend_friendly(&whom, loc)),
                    (
                        hit(true),
                        Messages::you_kill(false, &victim_nam(view, loc), loc),
                    ),
                ];
                for (event, text) in lines {
                    let said = GameEvent::LogMessage { text: text.clone() };
                    assert_eq!(messages_for(&[event, said], loc), [text]);
                }
                // C uhitm.c:913: the splinters set hittxt, and the blow is
                // that one line
                for more in [false, true] {
                    let boomerang = ObjView::plain("boomerang", 1);
                    let text = Messages::boomerang_splinters(&whom, more, &boomerang, loc);
                    let said = GameEvent::LogMessage { text: text.clone() };
                    assert_eq!(messages_for(&[said, hit(false)], loc), [text]);
                }
            }
        }
    }

    #[test]
    fn ring_keeps_the_last_20() {
        let mut ring = MessageRing::default();
        for i in 1..=25 {
            ring.push(format!("m{i}"));
        }
        let lines = ring.lines();
        assert_eq!(lines.len(), 20);
        assert_eq!(lines[0], "m6");
        assert_eq!(lines[19], "m25");
    }

    #[test]
    fn pack_joins_short_messages_with_two_spaces() {
        let joined = pack(&s(&["You hit it.", "It dies!"]));
        assert_eq!(joined, s(&["You hit it.  It dies!"]));
        assert_eq!(pack(&s(&["one"])), s(&["one"]));
        assert!(pack(&[]).is_empty());
        assert_eq!(pack(&s(&["", "one", ""])), s(&["one"]));
    }

    #[test]
    fn pack_boundary_matches_update_topl() {
        // topl.c:264: join while n0 + strlen(toplines) + 3 < CO - 8.
        let (a34, b34, a35) = ("a".repeat(34), "b".repeat(34), "a".repeat(35));
        let joined = pack(&[a34.clone(), b34.clone()]);
        assert_eq!(joined, vec![format!("{a34}  {b34}")]);
        let split = pack(&[a35.clone(), b34.clone()]);
        assert_eq!(split, vec![format!("{a35} --More--"), b34]);
    }

    #[test]
    fn pack_you_die_never_joins() {
        let pages = pack(&s(&["Ouch.", "You die..."]));
        assert_eq!(pages, s(&["Ouch. --More--", "You die..."]));
        // The rule is about the new line only.
        assert_eq!(pack(&s(&["You die...", "x"])), s(&["You die...  x"]));
    }

    #[test]
    fn pack_counts_chars_not_bytes() {
        let (a, b) = ("ж".repeat(30), "щ".repeat(30));
        assert_eq!(pack(&[a.clone(), b.clone()]), vec![format!("{a}  {b}")]);
        let (c, d) = ("ж".repeat(34), "щ".repeat(35));
        assert_eq!(pack(&[c.clone(), d.clone()]).len(), 2);
    }

    #[test]
    fn pack_wraps_an_overlong_line_and_joins_nothing_to_it() {
        let words: Vec<String> = (0..30).map(|i| format!("w{i:02}xx")).collect();
        let text = words.join(" "); // 179 characters
        let pages = pack(&[text.clone(), "next".into()]);
        assert!(pages.len() >= 4, "{pages:?}");
        assert_eq!(pages.last().unwrap(), "next");
        let body: Vec<&str> = pages[..pages.len() - 1]
            .iter()
            .map(|p| p.strip_suffix(" --More--").unwrap())
            .collect();
        assert_eq!(body.join(" "), text, "no word is lost or cut");
        assert!(pages.iter().all(|p| p.chars().count() <= 80));
        // No space at all: left whole.
        let huge = "x".repeat(100);
        assert_eq!(pack(std::slice::from_ref(&huge)), vec![huge]);
    }
}
