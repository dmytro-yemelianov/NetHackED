//! The high-score list (C `topten.c`): the record file's lines, the rank a
//! new entry takes under C's limits, and the list as C shows it.

use nethacked_i18n::Messages;
use nethacked_types::Locale;
use serde::{Deserialize, Serialize};

/// C `NAMSZ`, `DTHSZ`, `ROLESZ`.
const NAMSZ: usize = 10;
const DTHSZ: usize = 100;
const ROLESZ: usize = 3;
/// C `config.h` defaults of `sysopt`: `PERSMAX`, `POINTSMIN`, `ENTRYMAX`.
pub const PERSMAX: usize = 3;
pub const POINTSMIN: i64 = 1;
pub const ENTRYMAX: usize = 100;
/// C `flags.end_top`, `end_around`, `end_own` defaults (options.c).
const END_TOP: usize = 3;
const END_AROUND: usize = 2;
/// C `COLNO`.
const COLNO: usize = 80;
/// C dungeon numbers of the Elemental Planes and Fort Ludios.
const ASTRAL_DNUM: i32 = 7;
const KNOX_DNUM: i32 = 5;

/// One line of the record (C `struct toptenentry`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TopTenEntry {
    /// C `ver_major`, `ver_minor`, `patchlevel`.
    pub version: [i32; 3],
    pub points: i64,
    pub deathdnum: i32,
    pub deathlev: i32,
    pub maxlvl: i32,
    pub hp: i32,
    pub maxhp: i32,
    pub deaths: i32,
    /// yyyymmdd.
    pub deathdate: i64,
    pub birthdate: i64,
    pub uid: i32,
    pub plrole: String,
    pub plrace: String,
    pub plgend: String,
    pub plalign: String,
    pub name: String,
    pub death: String,
}

fn clip(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

// C: topten.c readentry (3.3 and later lines; older ones count as garbled)
fn read_line(line: &str) -> Option<TopTenEntry> {
    let mut rest = line.trim_start();
    let mut word = || {
        let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
        let (w, r) = rest.split_at(end);
        rest = r.trim_start();
        (!w.is_empty()).then_some(w)
    };
    let mut ver = word()?.split('.').map(|p| p.parse::<i32>().ok());
    let version = [ver.next()??, ver.next()??, ver.next()??];
    let mut n = [0i64; 10];
    for slot in &mut n {
        *slot = word()?.parse().ok()?;
    }
    let fields: Vec<String> = (0..4)
        .map(|_| word().map(|w| clip(w, ROLESZ)))
        .collect::<Option<_>>()?;
    if version[0] < 3 || (version[0] == 3 && version[1] < 3) {
        return None;
    }
    let (name, death) = rest.split_once(',')?;
    let death = death.trim_end_matches(['\n', '\r']);
    let int = |v: i64| i32::try_from(v).ok();
    let y2k = |d: i64| if d < 19_000_000 { d + 19_000_000 } else { d };
    let entry = TopTenEntry {
        version,
        points: n[0],
        deathdnum: int(n[1])?,
        deathlev: int(n[2])?,
        maxlvl: int(n[3])?,
        hp: int(n[4])?,
        maxhp: int(n[5])?,
        deaths: int(n[6])?,
        deathdate: y2k(n[7]),
        birthdate: y2k(n[8]),
        uid: int(n[9])?,
        plrole: fields[0].clone(),
        plrace: fields[1].clone(),
        plgend: fields[2].clone(),
        plalign: fields[3].clone(),
        name: clip(name, NAMSZ),
        death: clip(death, DTHSZ),
    };
    (entry.points >= POINTSMIN).then_some(entry)
}

/// The record's entries in file order (C `readentry`). A line that does not
/// parse, or has fewer than C's minimum points, is skipped.
pub fn parse_record(text: &str) -> Vec<TopTenEntry> {
    text.lines().filter_map(read_line).collect()
}

/// C `writeentry`: one record line, newline included.
pub fn record_line(e: &TopTenEntry) -> String {
    let [a, b, c] = e.version;
    let name = if e.name.trim().is_empty() {
        "_"
    } else {
        e.name.as_str()
    };
    format!(
        "{a}.{b}.{c} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {name},{}\n",
        e.points,
        e.deathdnum,
        e.deathlev,
        e.maxlvl,
        e.hp,
        e.maxhp,
        e.deaths,
        e.deathdate,
        e.birthdate,
        e.uid,
        e.plrole,
        e.plrace,
        e.plgend,
        e.plalign,
        e.death
    )
}

/// The whole record file (C `topten`'s rewrite).
pub fn record_text(list: &[TopTenEntry]) -> String {
    list.iter().map(record_line).collect()
}

/// The outcome of C `topten`'s pass over the record.
pub(crate) struct Ranking {
    /// The new record.
    pub list: Vec<TopTenEntry>,
    /// C `rank0` as `topten` leaves it for display.
    pub rank0: usize,
    /// C `rank1`: the place of the entry the new one did not beat.
    pub rank1: usize,
    /// Whether the new entry went in (C `t0_used`).
    pub placed: bool,
    /// C `flg`: the record is rewritten.
    pub rewrite: bool,
    /// The score the new entry did not beat.
    pub not_beaten: Option<i64>,
}

fn same_player(a: &TopTenEntry, b: &TopTenEntry) -> bool {
    a.uid == b.uid && a.plrole == b.plrole
}

// C: topten.c topten (the read loop, PERS_IS_UID)
pub(crate) fn rank(old: &[TopTenEntry], t0: &TopTenEntry) -> Ranking {
    let mut t0 = t0.clone();
    if t0.points < POINTSMIN {
        t0.points = 0;
    }
    let (mut list, mut occ) = (Vec::new(), PERSMAX as i64);
    let (mut rank, mut rank0, mut rank1) = (1usize, None::<usize>, 0usize);
    let (mut rewrite, mut placed, mut not_beaten) = (false, false, None);
    for t1 in old.iter().map(Some).chain(std::iter::once(None)) {
        let points = t1.map_or(0, |t| t.points);
        if rank0.is_none() && points < t0.points {
            rank0 = Some(rank);
            rank += 1;
            list.push(t0.clone());
            (occ, placed, rewrite) = (occ - 1, true, true);
        }
        let Some(t1) = t1 else { break };
        if same_player(t1, &t0) {
            occ -= 1;
            if occ <= 0 {
                if rank0.is_none() {
                    (rank0, rank1, not_beaten) = (Some(0), rank, Some(t1.points));
                }
                if occ < 0 {
                    rewrite = true;
                    continue;
                }
            }
        }
        if rank > ENTRYMAX {
            break;
        }
        list.push(t1.clone());
        rank += 1;
        if rank > ENTRYMAX {
            break;
        }
    }
    let rank0 = match rank0 {
        Some(0) => rank1,
        Some(r) => r,
        None => rank,
    };
    Ranking {
        list,
        rank0,
        rank1,
        placed,
        rewrite,
        not_beaten,
    }
}

/// Insert `e` into `list` by C `topten`'s rule (descending points, at most
/// [`PERSMAX`] entries per uid and role, at most [`ENTRYMAX`] in all).
/// Returns the new entry's place, or `None` when it did not make the list.
pub fn insert_entry(list: &mut Vec<TopTenEntry>, e: TopTenEntry) -> Option<usize> {
    let r = rank(list, &e);
    if r.rewrite {
        *list = r.list;
    }
    r.placed.then_some(r.rank0)
}

// C: topten.c topten (the display part)
pub(crate) fn score_page(r: &Ranking, t0: &TopTenEntry, urexp: i64, loc: Locale) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(points) = r.not_beaten {
        out.extend([Messages::topten_not_beaten(points, loc), String::new()]);
    }
    if r.rewrite && r.placed {
        out.extend([
            Messages::topten_place(r.rank0 as i64, ENTRYMAX as i64, loc),
            String::new(),
        ]);
    }
    out.push(outheader(loc));
    let mut rank = 1;
    for t1 in &r.list {
        let near = rank + END_AROUND >= r.rank0 && rank <= r.rank0 + END_AROUND;
        if rank <= END_TOP || near {
            if rank + END_AROUND == r.rank0 && r.rank0 > END_TOP + END_AROUND + 1 {
                out.push(String::new());
            }
            out.extend(outentry(rank, t1, urexp, loc));
            if rank == r.rank0 && r.rank1 != 0 {
                out.extend(outentry(0, t0, urexp, loc));
            }
        }
        rank += 1;
    }
    if r.rank0 >= rank {
        out.extend(outentry(0, t0, urexp, loc));
    }
    out
}

// C: topten.c outheader
fn outheader(loc: Locale) -> String {
    let (left, right) = Messages::topten_header(loc);
    format!("{left:<width$}{right}", width = COLNO - 9)
}

/// C `upstart`.
fn upstart(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|h| h.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

// C: topten.c outentry (the text before the wrap)
fn entry_text(t1: &TopTenEntry, loc: Locale) -> (String, bool) {
    let female = t1.plgend.starts_with('F');
    let fate = |k| Messages::topten_fate(k, female, loc);
    let d = t1.death.as_str();
    if let Some(after) = d.strip_prefix("escaped") {
        let with = after.strip_prefix(" (").unwrap_or("");
        let mut s = format!(
            "{} {with}{}",
            fate("escaped"),
            Messages::topten_max_level(t1.maxlvl, loc)
        );
        if let Some(i) = s.find(')') {
            if t1.deathdnum == ASTRAL_DNUM {
                s.truncate(i);
            } else {
                s.replace_range(i..=i, " ");
            }
        }
        return (s, false);
    }
    if d.starts_with("ascended") {
        return (fate("ascended"), false);
    }
    let kinds = [
        ("quit", "quit"),
        ("died of st", "starved"),
        ("choked", "choked"),
        ("poisoned", "poisoned"),
        ("crushed", "crushed"),
        ("petrified by ", "petrified"),
    ];
    let kind = kinds
        .iter()
        .find(|(p, _)| d.starts_with(p))
        .map_or("died", |k| k.1);
    let mut s = fate(kind);
    s.push_str(&entry_place(t1, loc));
    if let Some(rest) = d.strip_prefix("quit ") {
        s.push(' ');
        s.push_str(rest);
    }
    (s, !matches!(kind, "quit" | "starved"))
}

// C: topten.c outentry (where the hero died)
fn entry_place(t1: &TopTenEntry, loc: Locale) -> String {
    if t1.deathdnum == ASTRAL_DNUM {
        let plane = match t1.deathlev {
            -5 => "Astral",
            -4 => "Water",
            -3 => "Fire",
            -2 => "Air",
            -1 => "Earth",
            _ => "Void",
        };
        return match plane {
            "Astral" => " on the Astral Plane".into(),
            p => format!(" on the Plane of {p}"),
        };
    }
    let dungeon = Messages::dungeon_name(t1.deathdnum, loc);
    let level = (t1.deathdnum != KNOX_DNUM).then_some(t1.deathlev);
    let max = (t1.deathlev != t1.maxlvl).then_some(t1.maxlvl);
    Messages::topten_where(dungeon, level, max, loc)
}

// C: topten.c outentry
fn outentry(rank: usize, t1: &TopTenEntry, urexp: i64, loc: Locale) -> Vec<String> {
    let points = if t1.points != 0 { t1.points } else { urexp };
    let mut line = if rank > 0 {
        format!("{rank:3}")
    } else {
        "   ".into()
    };
    line.push_str(&format!(
        " {points:10}  {}-{}",
        clip(&t1.name, NAMSZ),
        t1.plrole
    ));
    if !t1.plrace.starts_with('?') {
        line.push_str(&format!("-{}", t1.plrace));
    }
    line.push_str(&format!("-{}", t1.plgend));
    if !t1.plalign.starts_with('?') {
        line.push_str(&format!("-{}", t1.plalign));
    }
    line.push(' ');
    let (text, second) = entry_text(t1, loc);
    line.push_str(&text);
    line.push('.');
    if second {
        line.push_str(&format!(
            "  {}.",
            upstart(&t1.death).replace("; the ", ", the ")
        ));
    }
    let hp = if t1.hp <= 0 {
        "-".to_string()
    } else {
        t1.hp.to_string()
    };
    wrap_entry(line, &hp, t1.maxhp)
}

// C: topten.c outentry (the wrap at the hit point column)
fn wrap_entry(mut line: String, hp: &str, maxhp: i32) -> Vec<String> {
    let mut out = Vec::new();
    let hppos = COLNO - "  Hp [max]".len();
    while line.chars().count() >= hppos {
        let chars: Vec<char> = line.chars().collect();
        let mut bp = (0..chars.len())
            .rev()
            .find(|&i| chars[i] == ' ' && i < hppos)
            .unwrap_or(0);
        if bp <= 15 {
            bp = hppos - 1;
        }
        if bp > 5 && chars[bp - 5..bp].iter().collect::<String>() == " [max" {
            bp -= 5;
        }
        let rest: String = chars[bp..].iter().collect();
        let rest = rest.strip_prefix(' ').unwrap_or(&rest).to_string();
        out.push(chars[..bp].iter().collect());
        line = format!("{:15} {rest}", "");
    }
    let hppos = COLNO - 7 - hp.len();
    let len = line.chars().count();
    if len <= hppos {
        let pad = if maxhp < 10 {
            "  "
        } else if maxhp < 100 {
            " "
        } else {
            ""
        };
        line.push_str(&" ".repeat(hppos - len));
        line.push_str(&format!("{hp} {pad}[{maxhp}]"));
    }
    out.push(line);
    out
}
