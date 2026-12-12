//! The trace `object-menus`: its hero and pile, and what it shows between two
//! keys, for the tests of the menus (A2) and of `I` (A1).

use nethacked_agent::{AgentSession, Answer, Command, Prompt, PromptKind, Reply};
use nethacked_arena::{CorpseSpecies, ItemId, ItemLocation};
use nethacked_data::{ItemKindId as K, ObjIdx, RoleId};
use nethacked_sim::oracle::{self, TraceEvent};
use nethacked_sim::{Buc, SimulationWorld};

#[path = "../../../nethacked-sim/tests/support/pack_hero.rs"]
#[allow(dead_code)]
mod pack_hero;
#[allow(unused_imports)] // not every test that has this stage needs them
pub use pack_hero::{hero, new_object};

/// Gives the type of `kind` the look `look`, which another type had.
pub fn show(w: &mut SimulationWorld, kind: K, look: &str) {
    let had = ObjIdx::all().find(|i| w.oc_descr_at(*i) == Some(look));
    let had = had.unwrap_or_else(|| panic!("no type looks {look}"));
    let (a, b) = (w.oc_descr_idx(kind), w.oc_descr_idx_at(had));
    w.set_oc_descr_idx(kind, b);
    w.set_oc_descr_idx_at(had, a);
}

/// `count` new objects on the hero's square that she has not looked at.
pub fn lay(w: &mut SimulationWorld, count: u32, kind: K, spe: i8) -> ItemId {
    let at = ItemLocation::Floor(w.hero_coord());
    let id = new_object(w, kind, at, Buc::Uncursed, spe);
    w.arena.items[id].quantity = count;
    let obj = &mut w.arena.items[id].obj;
    (obj.dknown, obj.cknown) = (false, false);
    id
}

/// The hero of the trace on her pile, in the order of `object-menus.lua`.
pub fn stage() -> SimulationWorld {
    let mut w = hero();
    w.knows_role(RoleId::Valkyrie);
    w.knows_race();
    w.makeknown(K::SMALL_SHIELD); // her own
    w.lastinvnr = 51; // the next letter is `a`
    for (kind, look) in [
        (K::POT_SLEEPING, "yellow"),
        (K::POT_BOOZE, "dark green"),
        (K::WAN_SLEEP, "iridium"),
        (K::RIN_PROTECTION, "twisted"),
        (K::FUMBLE_BOOTS, "combat boots"),
        (K::SCR_TELEPORTATION, "KO BATE"),
    ] {
        show(&mut w, kind, look);
    }
    for (count, kind, spe) in [
        (2, K::DAGGER, 0),
        (1, K::LONG_SWORD, 0),
        (1, K::POT_SLEEPING, 0),
        (1, K::WAN_SLEEP, 4),
        (3, K::FOOD_RATION, 0),
        (1, K::CORPSE, 0),
        (7, K::ARROW, 0),
        (1, K::SLING, 0),
        (1, K::FUMBLE_BOOTS, 0),
        (1, K::HELMET, 1),
        (1, K::RIN_PROTECTION, 0),
        (25, K::GOLD_PIECE, 0),
        (1, K::TOUCHSTONE, 0),
        (2, K::RUBY, 0),
        (1, K::SACK, 0),
        (1, K::TOWEL, 0),
        (2, K::POT_BOOZE, 0),
        (1, K::DAGGER, 2),
        (1, K::HALBERD, 0),
        (1, K::SCR_TELEPORTATION, 0),
        (1, K::LEATHER_CLOAK, 0),
        (1, K::TIN_OPENER, 0),
    ] {
        let id = lay(&mut w, count, kind, spe);
        if kind == K::CORPSE {
            w.arena.items[id].corpse_species = Some(CorpseSpecies::Vanilla("NEWT".into()));
        }
    }
    w
}

/// The hero of the trace when she comes to `#adjust`: the whole pile is hers.
pub fn packed() -> SimulationWorld {
    let mut s = AgentSession::new_with_world(stage()).unwrap();
    let p = ask(counted(&mut s, 2, Command::Pickup, &[]));
    let daggers = pick(&p, "b");
    s.command(Command::Pickup, &[daggers]);
    let p = ask(s.command(Command::Pickup, &[]));
    let all = pick(&p, "$abcdefghijklmnopqrst");
    said(s.command(Command::Pickup, &[all]));
    let mut w = s.world().clone();
    purse_to_pack(&mut w);
    w
}

/// C keeps the hero's gold as an object with the letter `$`, which the lists
/// show; the engine counts it (`player_gold`). This makes the object, as just
/// picked up.
pub fn purse_to_pack(w: &mut SimulationWorld) {
    let count = std::mem::take(&mut w.player_gold);
    let at = ItemLocation::CarriedBy(w.player_id);
    let gold = new_object(w, K::GOLD_PIECE, at, Buc::Uncursed, 0);
    let gold = &mut w.arena.items[gold];
    gold.quantity = count;
    (gold.obj.invlet, gold.obj.pickup_prev) = ('$', true);
}

/// What C shows between two commands of the trace: `menu` lines up to their
/// `ask` (empty when the menu has no prompt), or a question, or `msg` lines.
#[derive(Debug, PartialEq, Eq)]
pub enum Shown {
    Menu(Vec<String>, String),
    Ask(String),
    Msg(String),
}

/// The trace from the `nth` (from 0) `cmd key <key>` to the next key that
/// answers nothing (`until`).
pub fn shown(key: &str, nth: usize) -> Vec<Shown> {
    let t = oracle::load("object-menus");
    let is_key =
        |e: &TraceEvent| matches!(e, TraceEvent::Cmd(c) if c.strip_prefix("key ") == Some(key));
    let starts = t.events.iter().enumerate().filter(|(_, e)| is_key(e));
    let start = starts.map(|(i, _)| i).nth(nth).expect("the key");
    let mut out = Vec::new();
    let mut menu: Vec<String> = Vec::new();
    let close = |menu: &mut Vec<String>, title: &str, out: &mut Vec<Shown>| {
        if !menu.is_empty() {
            out.push(Shown::Menu(std::mem::take(menu), title.into()));
            return true;
        }
        false
    };
    for e in &t.events[start + 1..] {
        match e {
            TraceEvent::Menu(line) => menu.push(line.clone()),
            TraceEvent::Ask(text) => {
                if !close(&mut menu, text, &mut out) {
                    out.push(Shown::Ask(text.clone()));
                }
            }
            TraceEvent::Msg(text) => {
                close(&mut menu, "", &mut out);
                out.push(Shown::Msg(text.clone()));
            }
            TraceEvent::Cmd(c) => {
                close(&mut menu, "", &mut out);
                // `key a` answers getobj after its count
                if c.starts_with("key ") && c != "key a" {
                    break;
                }
            }
            _ => {}
        }
    }
    close(&mut menu, "", &mut out);
    out
}

/// The prompt as the trace would show it.
pub fn of_prompt(p: &Prompt) -> Shown {
    match &p.kind {
        PromptKind::Menu { items, .. } => {
            let texts = items.iter().map(|i| i.text.clone());
            Shown::Menu(texts.collect(), p.text.clone())
        }
        _ => Shown::Ask(p.text.clone()),
    }
}

/// The answer that picks the rows with these letters.
pub fn pick(p: &Prompt, letters: &str) -> Answer {
    let PromptKind::Menu { items, .. } = &p.kind else {
        panic!("no menu: {p:?}");
    };
    let row = |l: char| items.iter().position(|i| i.keys.starts_with(l));
    let rows = letters
        .chars()
        .map(|l| row(l).unwrap_or_else(|| panic!("no row {l}")));
    Answer::Menu(rows.collect())
}

pub fn ask(reply: Reply) -> Prompt {
    match reply {
        Reply::Ask(p) => p,
        other => panic!("expected Ask, got {other:?}"),
    }
}

/// The lines of a command that came to its end.
pub fn said(reply: Reply) -> Vec<String> {
    match reply {
        Reply::Done { messages, .. } => messages,
        Reply::Refused { message } => vec![message],
        other => panic!("expected the end, got {other:?}"),
    }
}

/// Types the count `n`, then runs `cmd`.
pub fn counted(s: &mut AgentSession, n: u32, cmd: Command, answers: &[Answer]) -> Reply {
    for digit in n.to_string().bytes() {
        s.command(Command::Count(digit - b'0'), &[]);
    }
    s.command(cmd, answers)
}
