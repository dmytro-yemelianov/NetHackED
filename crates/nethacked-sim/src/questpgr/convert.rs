//! The codes of a quest text (C questpgr.c `convert_line`, `convert_arg`, `qtext_pronoun`).

use nethacked_core::QUEST_MIN_LEVEL;
use nethacked_data::align_gtitle;
use nethacked_data::mondata::type_is_pname;
use nethacked_data::role_tables::{rank_of, role_stats, RoleStats};
use nethacked_i18n::grammar::{an, cap_an, makeplural, makesingular, s_suffix, the};
use nethacked_i18n::monnam::Sex;
use nethacked_types::{Alignment, Locale};

use crate::peace::alignment_type;
use crate::wizard::highc;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `convert_line(in_line, out_line)`: `%` and a code become its text,
    /// which a following letter may change (article, capital, plural,
    /// possessive, no "the").
    // C: questpgr.c convert_line
    pub(super) fn convert_line(&self, line: &str) -> String {
        let c: Vec<char> = line.chars().collect();
        let mut out = String::new();
        let mut i = 0;
        while i < c.len() {
            match c[i] {
                '\r' | '\n' => return out,
                '%' if i + 1 < c.len() => {
                    let code = c[i + 1];
                    let buf = self.convert_arg(code);
                    i += 2;
                    let modifier = c.get(i).copied();
                    let (text, used) = self.cvt_modifier(code, buf, modifier);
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
    // C: questpgr.c convert_arg
    fn convert_arg(&self, c: char) -> String {
        let female = self.flags_female();
        let quest = nethacked_core::get_role_quest_config_or_default(self.role_name());
        let role = role_stats(self.role_name());
        let rank = |level: u32| role.map_or("Player", |r| rank_of(r, level, female));
        let named = |r: &RoleStats| r.name_female.filter(|_| female).unwrap_or(r.name);
        match c {
            'p' => self.arena.actors[self.player_id].name.clone(),
            'c' => role.map_or("", named).into(),
            'r' => rank(self.hero_level()).into(),
            'R' => rank(QUEST_MIN_LEVEL).into(),
            's' => (if female { "sister" } else { "brother" }).into(),
            'S' => (if female { "daughter" } else { "son" }).into(),
            'l' => self.quest_person(quest.leader_name),
            'i' => quest.goal_desc.into(),
            'o' => the(quest.artifact_name),
            'O' => {
                // shorten "the Foo of Bar" to "the Foo"
                let name = the(quest.artifact_name);
                name.split(" of ").next().unwrap_or(&name).to_owned()
            }
            'n' => self.quest_person(quest.nemesis_name),
            'g' => quest.guardian_name.into(),
            'G' => self.gtitle().into(),
            'H' => quest.home_desc.into(),
            'a' => align_str(self.ualignbase_original()).into(),
            'A' => align_str(alignment_type(self.hero_alignment())).into(),
            'd' => self.align_gname(alignment_of(self.ualignbase_original())),
            'D' => self.align_gname(Some(Alignment::Lawful)),
            'C' => "chaotic".into(),
            'N' => "neutral".into(),
            'L' => "lawful".into(),
            'x' => (if self.blind() { "sense" } else { "see" }).into(),
            'Z' => self.dungeon.dungeons[0].dname.clone(),
            '%' => "%".into(),
            _ => String::new(),
        }
    }

    /// C `ldrname()` and `neminame()`: her leader's or her nemesis's name, with "the" unless it
    /// is a person's.
    // C: questpgr.c ldrname
    // C: questpgr.c neminame
    fn quest_person(&self, name: &str) -> String {
        let bare = name.strip_prefix("The ").unwrap_or(name);
        let mnum = self.quest_species(name);
        let pname = mnum.is_some_and(|m| type_is_pname(&self.ruleset.monsters[m]));
        match pname {
            true => bare.into(),
            false => format!("the {bare}"),
        }
    }

    /// C `convert_line`'s switch on the letter after a code: the text, and
    /// whether the letter was used (C's `--c` when not).
    fn cvt_modifier(&self, code: char, buf: String, modifier: Option<char>) -> (String, bool) {
        match modifier {
            // insert "a"/"an" prefix
            Some('A') => (cap_an(&buf), true),
            Some('a') => (an(&buf), true),
            // capitalize
            Some('C') => (highc(&buf), true),
            // replace name with pronoun; valid for %d, %l, %n, and %o
            Some(which @ ('h' | 'H' | 'i' | 'I' | 'j' | 'J'))
                if "dlno".contains(code.to_ascii_lowercase()) =>
            {
                (self.qtext_pronoun(code, &buf, which), true)
            }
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

    /// C `align_gtitle` of the god she began with, whose gender is `quest_status.godgend`.
    // not modelled: the gods a Priest borrows, one of whom may be a goddess (R1)
    // C: questpgr.c convert_arg
    fn gtitle(&self) -> &'static str {
        let align = alignment_of(self.ualignbase_original());
        self.role_id.map_or("god", |role| align_gtitle(role, align))
    }

    /// C `qtext_pronoun(who, which)`: the pronoun of the god, the leader, the nemesis, or of the
    /// artifact, plural when its name is.
    // C: questpgr.c qtext_pronoun
    fn qtext_pronoun(&self, who: char, buf: &str, which: char) -> String {
        let plural =
            who == 'o' && (buf.contains("Eyes ") || !buf.eq_ignore_ascii_case(&makesingular(buf)));
        let of = |gend: u8| [Sex::Male, Sex::Female, Sex::Neuter][usize::from(gend.min(2))];
        let gend = match who {
            'd' if self.gtitle() == "goddess" => Sex::Female, // typed: C's strcmpi in role_init
            'd' => Sex::Male,
            'l' => of(self.quest_state.ldrgend),
            'n' => of(self.quest_state.nemgend),
            _ => Sex::Neuter, // default to neuter
        };
        let pnoun = match (which.to_ascii_lowercase(), plural) {
            ('h', true) => "they",
            ('i', true) => "them",
            ('j', true) => "their",
            ('h', false) => gend.he(Locale::En),
            ('i', false) => gend.him(Locale::En),
            ('j', false) => gend.his(Locale::En),
            _ => "?",
        };
        match which.is_ascii_uppercase() {
            true => highc(pnoun),
            false => pnoun.into(),
        }
    }
}

/// C `align_str(alignment)`.
// C: insight.c align_str
fn align_str(alignment: i32) -> &'static str {
    match alignment {
        -1 => "chaotic",
        0 => "neutral",
        1 => "lawful",
        _ => "unaligned",
    }
}

/// The alignment of C's number.
fn alignment_of(alignment: i32) -> Option<Alignment> {
    match alignment {
        -1 => Some(Alignment::Chaotic),
        0 => Some(Alignment::Neutral),
        1 => Some(Alignment::Lawful),
        _ => None,
    }
}
