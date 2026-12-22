//! O1's shop, temple, vault and run state: the monster extensions `eshk`, `epri` and `egd`, the
//! hero's `ushops`, `uinvault`, travel and run, and the level's `doors` (X2). Each is applied to
//! X1's state, written back as the same JSON and compared by value.

use nethacked_arena::{BillX, DLevel, FCSIZ};
use nethacked_arena::{Egd, Epri, Eshk, FakeCorridor, MCoord, MonState};
use nethacked_dungeon::{DestArea, Rect};
use nethacked_types::Coord;
use serde_json::{json, Value};

use super::state::Fields;
use crate::end::{DelayedKiller, Killer};
use crate::world::{KillerFormat, SimulationWorld};

type Get = fn(&SimulationWorld) -> i64;
type Set = fn(&mut SimulationWorld, i64);

/// The numbers of the `hero` line that X1 holds in `hero_rooms` and `move_ctx`.
pub(super) const NUMS3: [(&str, Get, Set); 5] = [
    // C: you.h u.uinvault, u.tx, u.ty
    (
        "uinvault",
        |w| w.hero_rooms.uinvault.into(),
        |w, v| w.hero_rooms.uinvault = v as i32,
    ),
    (
        "tx",
        |w| w.hero_rooms.tx.into(),
        |w, v| w.hero_rooms.tx = v as i16,
    ),
    (
        "ty",
        |w| w.hero_rooms.ty.into(),
        |w, v| w.hero_rooms.ty = v as i16,
    ),
    // C: context.h svc.context.run, svc.context.travel
    (
        "run",
        |w| w.move_ctx.run.into(),
        |w, v| w.move_ctx.run = v as u8,
    ),
    (
        "travel",
        |w| i64::from(w.move_ctx.travel),
        |w, v| w.move_ctx.travel = v != 0,
    ),
];

/// The keys of the `hero` line that are lists of room numbers.
pub(super) const ROOM_LISTS: [&str; 3] = ["ushops", "ushops0", "dkillers"];

fn room_list(a: &[u8; 5]) -> Value {
    a.iter()
        .take_while(|n| **n != 0)
        .map(|n| Value::from(*n))
        .collect()
}

/// `u.ushops` and `u.ushops0` as the line writes them (each up to its first 0).
pub(super) fn room_list_fields(w: &SimulationWorld, f: &mut Fields) {
    f.insert("ushops".into(), room_list(&w.hero_rooms.ushops));
    f.insert("ushops0".into(), room_list(&w.hero_rooms.ushops0));
    // F160: C's chain of delayed killers, [id, format, name] for each
    let chain: Vec<Value> = w
        .ending
        .delayed_killers
        .iter()
        .map(|d| json!([d.id, d.killer.format as i64, d.killer.name]))
        .collect();
    f.insert("dkillers".into(), chain.into());
}

/// Applies the room lists of a `hero` line.
pub(super) fn apply_room_lists(w: &mut SimulationWorld, f: &Fields) {
    if let Some(list) = f.get("dkillers").and_then(Value::as_array) {
        w.ending.delayed_killers = list
            .iter()
            .map(|e| {
                let format = e.get(1).and_then(Value::as_i64).unwrap_or(0) as i32;
                let format = KillerFormat::from_c(format);
                let name = e.get(2).and_then(Value::as_str).unwrap_or("").to_string();
                DelayedKiller {
                    id: e.get(0).and_then(Value::as_i64).unwrap_or(0) as i32,
                    killer: Killer { format, name },
                }
            })
            .collect();
    }
    for key in ROOM_LISTS {
        if key == "dkillers" {
            continue;
        }
        let Some(list) = f.get(key).and_then(Value::as_array) else {
            continue;
        };
        let mut a = [0u8; 5];
        for (d, v) in a.iter_mut().zip(list) {
            *d = v.as_u64().unwrap_or(0) as u8;
        }
        match key {
            "ushops" => w.hero_rooms.ushops = a,
            _ => w.hero_rooms.ushops0 = a,
        }
    }
}

fn n(v: &Value, k: &str) -> i64 {
    v.get(k).and_then(Value::as_i64).unwrap_or(0)
}

fn pair(v: &Value, k: &str) -> MCoord {
    let at = |i: usize| v.get(k).and_then(|p| p.get(i)).and_then(Value::as_i64);
    MCoord {
        x: at(0).unwrap_or(0) as i16,
        y: at(1).unwrap_or(0) as i16,
    }
}

fn level(v: &Value, dnum: &str, dlevel: &str) -> DLevel {
    DLevel {
        dnum: n(v, dnum) as i16,
        dlevel: n(v, dlevel) as i16,
    }
}

fn eshk_of(m_id: u32, v: &Value) -> Box<Eshk> {
    let text = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let bill = v
        .get("bill")
        .and_then(Value::as_array)
        .into_iter()
        .flatten();
    let bill = bill.map(|b| {
        let at = |i: usize| b.get(i).and_then(Value::as_i64).unwrap_or(0);
        BillX {
            bo_id: at(0) as u32,
            useup: at(1) != 0,
            price: at(2),
            bquan: at(3),
        }
    });
    Box::new(Eshk {
        parentmid: m_id,
        robbed: n(v, "robbed"),
        credit: n(v, "credit"),
        debit: n(v, "debit"),
        loan: n(v, "loan"),
        shoptype: n(v, "shoptype") as i32,
        shoproom: n(v, "shoproom") as i8,
        following: n(v, "following") != 0,
        surcharge: n(v, "surcharge") != 0,
        dismiss_kops: n(v, "dismiss_kops") != 0,
        shk: pair(v, "shk"),
        shd: pair(v, "shd"),
        shoplevel: level(v, "shdnum", "shdlevel"),
        bill: bill.collect(),
        break_seq: n(v, "break_seq"),
        seq_peaceful: n(v, "seq_peaceful") != 0,
        visitct: n(v, "visitct") as i32,
        customer: text("customer"),
        shknam: text("shknam"),
        bill_left: n(v, "bill_left") != 0,
    })
}

fn epri_of(m_id: u32, v: &Value) -> Epri {
    Epri {
        parentmid: m_id,
        shralign: n(v, "shralign") as i8,
        shroom: n(v, "shroom") as i8,
        shrpos: pair(v, "shrpos"),
        shrlevel: level(v, "shrdnum", "shrdlevel"),
        cheapskate_count: n(v, "cheapskate_count") as u32,
        intone_time: n(v, "intone_time"),
        enter_time: n(v, "enter_time"),
        hostile_time: n(v, "hostile_time"),
        peaceful_time: n(v, "peaceful_time"),
    }
}

fn egd_of(m_id: u32, v: &Value) -> Box<Egd> {
    let mut fakecorr = vec![FakeCorridor::default(); FCSIZ];
    let list = v
        .get("fakecorr")
        .and_then(Value::as_array)
        .into_iter()
        .flatten();
    for (d, c) in fakecorr.iter_mut().zip(list) {
        let at = |i: usize| c.get(i).and_then(Value::as_i64).unwrap_or(0);
        *d = FakeCorridor {
            fx: at(0) as i16,
            fy: at(1) as i16,
            ftyp: at(2) as i8,
            flags: at(3) as u8,
        };
    }
    Box::new(Egd {
        parentmid: m_id,
        fcbeg: n(v, "fcbeg") as i32,
        fcend: n(v, "fcend") as i32,
        vroom: n(v, "vroom") as i32,
        gdx: n(v, "gdx") as i16,
        gdy: n(v, "gdy") as i16,
        ogx: n(v, "ogx") as i16,
        ogy: n(v, "ogy") as i16,
        gdlevel: level(v, "gddnum", "gddlevel"),
        warncnt: n(v, "warncnt") as i8,
        dropgoldcnt: n(v, "dropgoldcnt") as i8,
        gddone: n(v, "gddone") != 0,
        witness: n(v, "witness") as u8,
        fakecorr,
    })
}

/// Applies the `eshk`, `epri` and `egd` of a `mon` line (a whole line without one has none).
pub(super) fn apply_exts(mon: &mut MonState, f: &Fields, full: bool) {
    let m_id = mon.m_id;
    let has = |k: &str| full || f.contains_key(k);
    let get = |k: &str| f.get(k).filter(|v| v.is_object());
    if has("eshk") {
        mon.eshk = get("eshk").map(|v| eshk_of(m_id, v));
    }
    if has("epri") {
        mon.epri = get("epri").map(|v| epri_of(m_id, v));
    }
    if has("egd") {
        mon.egd = get("egd").map(|v| egd_of(m_id, v));
    }
}

fn eshk_json(e: &Eshk) -> Value {
    let bill: Vec<Value> = e
        .bill
        .iter()
        .map(|b| json!([b.bo_id, i64::from(b.useup), b.price, b.bquan]))
        .collect();
    let mut v = json!({"following": i64::from(e.following), "shk": [e.shk.x, e.shk.y],
        "shd": [e.shd.x, e.shd.y], "shoptype": e.shoptype, "shoproom": e.shoproom,
        "billct": e.billct(), "robbed": e.robbed, "credit": e.credit, "debit": e.debit,
        "loan": e.loan, "surcharge": i64::from(e.surcharge),
        "dismiss_kops": i64::from(e.dismiss_kops), "shdnum": e.shoplevel.dnum,
        "shdlevel": e.shoplevel.dlevel, "break_seq": e.break_seq,
        "seq_peaceful": i64::from(e.seq_peaceful), "visitct": e.visitct,
        "customer": e.customer, "shknam": e.shknam, "bill": bill});
    // written only when set, as the kit does: traces before X3 lack the key
    if e.bill_left {
        v["bill_left"] = json!(1);
    }
    v
}

fn epri_json(e: &Epri) -> Value {
    json!({"shralign": e.shralign, "shroom": e.shroom, "shrpos": [e.shrpos.x, e.shrpos.y],
        "shrdnum": e.shrlevel.dnum, "shrdlevel": e.shrlevel.dlevel,
        "cheapskate_count": e.cheapskate_count, "intone_time": e.intone_time,
        "enter_time": e.enter_time, "hostile_time": e.hostile_time,
        "peaceful_time": e.peaceful_time})
}

fn egd_json(e: &Egd) -> Value {
    let used = e.fakecorr.iter().take(e.fcend.max(0) as usize);
    let fake: Vec<Value> = used.map(|c| json!([c.fx, c.fy, c.ftyp, c.flags])).collect();
    json!({"fcbeg": e.fcbeg, "fcend": e.fcend, "vroom": e.vroom, "gdx": e.gdx, "gdy": e.gdy,
        "ogx": e.ogx, "ogy": e.ogy, "gddnum": e.gdlevel.dnum, "gddlevel": e.gdlevel.dlevel,
        "warncnt": e.warncnt, "dropgoldcnt": e.dropgoldcnt, "gddone": i64::from(e.gddone),
        "witness": e.witness, "fakecorr": fake})
}

/// The `eshk`, `epri` and `egd` the monster has, as the `mon` line writes them.
pub(super) fn ext_fields(mon: &MonState, f: &mut Fields) {
    if let Some(e) = &mon.epri {
        f.insert("epri".into(), epri_json(e));
    }
    if let Some(e) = &mon.eshk {
        f.insert("eshk".into(), eshk_json(e));
    }
    if let Some(e) = &mon.egd {
        f.insert("egd".into(), egd_json(e));
    }
}

/// One `dest_area` of `level dest`: none without a region (`lx` 0), nor a part left
/// out where C has -1 or 0 for its `nlx`.
// C: dungeon.h dest_area
pub(super) fn dest_of(v: Option<&Value>) -> Option<DestArea> {
    let n: Vec<i64> = v?.as_array()?.iter().filter_map(Value::as_i64).collect();
    let rect = |r: &[i64]| {
        let at = |i: usize| r.get(i).map_or(0, |n| (*n).max(0) as usize);
        let (x1, y1, x2, y2) = (at(0), at(1), at(2), at(3));
        (x1 > 0).then_some(Rect { x1, y1, x2, y2 })
    };
    Some(DestArea {
        area: rect(n.get(..4)?)?,
        exclude: rect(n.get(4..)?),
    })
}

/// `level doors n=<doorindex> x,y ...`: the words after `doors`, and `n`.
pub(super) fn doors_of(words: &[String]) -> Vec<Coord> {
    let at = |w: &String| {
        let (x, y) = w.split_once(',')?;
        Some(Coord::new_unchecked(x.parse().ok()?, y.parse().ok()?))
    };
    words.iter().skip(1).filter_map(at).collect()
}

/// The `level doors` line of the world, written whole (`n=0` when there is none).
pub(super) fn doors_line(w: &SimulationWorld) -> String {
    let list: String = w
        .level
        .doors
        .iter()
        .map(|c| format!(" {},{}", c.x, c.y))
        .collect();
    format!("level doors n={}{list}", w.level.doors.len())
}
