//! Insults (C wizard.c `cuss`) and the common texts of the quest pager a
//! minion says (questpgr.c `com_pager`, `com_pager_core`, `deliver_by_pline`,
//! `convert_line`, `convert_arg`).

use nethacked_arena::ActorId;
use nethacked_data::attack_tables::{RANDOM_INSULT, RANDOM_MALEDICTION};
use nethacked_data::mondata;
use nethacked_data::quest_texts::{ANGEL_CUSS, DEMON_CUSS};
use nethacked_i18n::grammar::{an, cap_an, makeplural, s_suffix};
use nethacked_i18n::Messages;
use nethacked_types::Alignment;

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `cuss(mtmp)`: insult or intimidate the player; the Wizard by his
    /// lines, a lawful minion and the others by the quest pager's.
    // not modelled: the Hallucination line of a minion (C's own TODO)
    // C: wizard.c cuss
    pub fn cuss(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        if self.deaf() {
            return;
        }
        let m = &self.arena.actors[mon];
        let renegade = m.mon.isminion && m.mon.emin.as_ref().is_some_and(|e| e.renegade);
        if m.mon.iswiz {
            self.wizard_cuss(mon, events);
        } else if self.is_lminion(mon) && !renegade {
            self.com_pager("angel_cuss", events);
        } else {
            let minion = self.mdat(mon).is_some_and(mondata::is_minion);
            if self.rn2(if minion { 100 } else { 5 }) == 0 {
                let view = self.monster_view(mon);
                say(events, &Messages::casts_aspersions(&view, self.locale));
            } else {
                self.com_pager("demon_cuss", events);
            }
        }
        let at = self.arena.actors[mon].coord;
        self.wake_nearto(at, 5 * 5, events);
    }

    /// C `cuss` for the Wizard: he laughs, wants the Amulet, sees her near
    /// death or his own, or curses.
    // C: wizard.c cuss
    fn wizard_cuss(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        let line = if self.rn2(5) == 0 {
            // typical bad guy action
            Messages::laughs_fiendishly(&self.monster_view(mon), loc)
        } else if self.hero_has_amulet() && self.rn2(RANDOM_INSULT.len() as u32) == 0 {
            Messages::relinquish_amulet(self.random_insult(), loc)
        } else if self.u_uhp() < 5 && self.rn2(2) == 0 {
            // Panic
            let ebbs = self.rn2(2) != 0;
            Messages::life_ebbs(ebbs, self.random_insult(), loc)
        } else if self.arena.actors[mon].hp < 5 && self.rn2(2) == 0 {
            // Parthian shot
            Messages::wizard_returns(self.rn2(2) != 0, loc).to_string()
        } else {
            let n = self.rn2(RANDOM_MALEDICTION.len() as u32) as usize;
            Messages::malediction(RANDOM_MALEDICTION[n], self.random_insult(), loc)
        };
        say(events, &line);
    }

    /// C `ROLL_FROM(random_insult)`.
    fn random_insult(&mut self) -> &'static str {
        RANDOM_INSULT[self.rn2(RANDOM_INSULT.len() as u32) as usize]
    }

    /// C `u.uhp`: the hero's own form's hit points.
    fn u_uhp(&self) -> i32 {
        if self.hero.polymorph.is_some() {
            return self.hero.base_hp;
        }
        self.arena
            .actors
            .get(self.player_id)
            .map_or(0, |p| p.hp as i32)
    }

    /// C `com_pager(msgid)`: `com_pager_core("common", msgid, TRUE, NULL)`;
    /// of the texts of an array, one by `rn2(nelems) + 1`.
    // not modelled: the other common texts, which no caller asks yet, and the
    // window a text of several lines or a long one goes to (M7)
    // C: questpgr.c com_pager
    // C: questpgr.c com_pager_core
    pub(crate) fn com_pager(&mut self, msgid: &str, events: &mut Vec<GameEvent>) {
        // not modelled: a text's synopsis, convert_line and putmsghistory
        // (questpgr.c:597-608): only the ^P history gets it, and the common
        // texts asked so far have none (M7, the quest texts)
        let texts = match msgid {
            "angel_cuss" => ANGEL_CUSS,
            "demon_cuss" => DEMON_CUSS,
            _ => return,
        };
        // com_pager_core's Lua state runs nhlib.lua, which shuffles `align`
        self.rn2(3);
        self.rn2(2);
        let text = texts[self.rn2(texts.len() as u32) as usize];
        self.deliver_by_pline(text, events);
    }

    /// C `deliver_by_pline(str)`: each line of `text`, converted.
    // C: questpgr.c deliver_by_pline
    fn deliver_by_pline(&self, text: &str, events: &mut Vec<GameEvent>) {
        let mut rest = text;
        while !rest.is_empty() {
            let (line, next) = rest.split_once('\n').unwrap_or((rest, ""));
            say(events, &self.convert_line(line));
            rest = next;
        }
    }

    /// C `convert_line(in_line, out_line)`: `%` and a code become its text,
    /// which a following letter may change (article, capital, plural,
    /// possessive, no "the").
    // not modelled: the pronouns `%h` to `%J` of a god, a leader, a nemesis
    // or an artifact (qtext_pronoun, M7)
    // C: questpgr.c convert_line
    fn convert_line(&self, line: &str) -> String {
        let c: Vec<char> = line.chars().collect();
        let mut out = String::new();
        let mut i = 0;
        while i < c.len() {
            match c[i] {
                '\r' | '\n' => return out,
                '%' if i + 1 < c.len() => {
                    let buf = self.convert_arg(c[i + 1]);
                    i += 2;
                    let modifier = c.get(i).copied();
                    let (text, used) = cvt_modifier(buf, modifier);
                    out.push_str(&text);
                    if !used {
                        i -= 1; // undo switch increment
                    }
                }
                ch => out.push(ch),
            }
            i += 1;
        }
        out
    }

    /// C `convert_arg(c)`: the text of a code.
    // not modelled: the quest's codes, of the role, its ranks, leader,
    // nemesis, guardians, home, artifact and alignments, and the dungeon's
    // name (`c r R l i o O n g G H a A d Z`, M7)
    // C: questpgr.c convert_arg
    fn convert_arg(&self, c: char) -> String {
        let female = self.flags_female();
        match c {
            'p' => self.arena.actors[self.player_id].name.clone(),
            's' => (if female { "sister" } else { "brother" }).into(),
            'S' => (if female { "daughter" } else { "son" }).into(),
            'D' => self.align_gname(Some(Alignment::Lawful)),
            'C' => "chaotic".into(),
            'N' => "neutral".into(),
            'L' => "lawful".into(),
            'x' => (if self.blind() { "sense" } else { "see" }).into(),
            '%' => "%".into(),
            _ => String::new(),
        }
    }
}

/// C `convert_line`'s switch on the letter after a code: the text, and
/// whether the letter was used (C's `--c` when not).
fn cvt_modifier(buf: String, modifier: Option<char>) -> (String, bool) {
    match modifier {
        // insert "a"/"an" prefix
        Some('A') => (cap_an(&buf), true),
        Some('a') => (an(&buf), true),
        // capitalize
        Some('C') => (highc(&buf), true),
        // pluralize
        Some('P') => (makeplural(&highc(&buf)), true),
        Some('p') => (makeplural(&buf), true),
        // append possessive suffix
        Some('S') => (s_suffix(&highc(&buf)), true),
        Some('s') => (s_suffix(&buf), true),
        // strip any "the" prefix
        Some('t') => {
            let strip = buf.get(..4).is_some_and(|s| s.eq_ignore_ascii_case("the "));
            (if strip { buf[4..].to_string() } else { buf }, true)
        }
        _ => (buf, false),
    }
}

/// C `buf[0] = highc(buf[0])`.
pub(crate) fn highc(buf: &str) -> String {
    let mut rest = buf.chars();
    rest.next().map_or_else(String::new, |c| {
        c.to_ascii_uppercase().to_string() + rest.as_str()
    })
}
