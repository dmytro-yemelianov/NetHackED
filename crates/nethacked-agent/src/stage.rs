//! Dev-only staging: the `stage` text action sets up a game state in one
//! deterministic step, for frontends and tests.
//!
//! The argument is JSON, every field optional:
//!
//! ```json
//! {"items":[{"name":"dagger","qty":3,"buc":"uncursed","spe":0,"worn":"quiver"}],
//!  "intrinsics":[{"prop":"Strangled","timeout":0}],
//!  "monsters":[{"name":"owlbear","dx":3,"dy":0,"peaceful":false}],
//!  "skills":{"dagger":"Basic","slots":3},
//!  "hp":5, "level":3}
//! ```
//!
//! A monster may also be `sleeping`, `tame`, `hidden`, `fleeing` (turns), have a
//! `disguise` or a `weapon` (`stage_monster.rs`). An item may also set C's knowledge bits, each default true (the staged
//! state): `known`, `dknown`, `bknown`, and `type_known` for its type
//! (`oc_name_known`, shared by every object of the type).
//!
//! `worn` is one of `wield`, `quiver`, `armor`, `ring_left`, `ring_right`,
//! `amulet`. Everything is checked before anything changes, so a refused
//! stage leaves the world as it was. Items are never merged into a carried
//! stack; gold goes into the purse. The effects go through the engine's own
//! functions (`setworn`, the `_on` functions, `find_ac`, `set_intrinsic`, the
//! monster records).

use nethacked_arena::ItemLocation;
use nethacked_core::skills::{next_level, practice_needed_to_advance};
use nethacked_data::props::intrinsic::FROMOUTSIDE;
use nethacked_data::Prop;
use nethacked_sim::{normalize_wish_name, Coord, SimulationWorld};
use nethacked_types::{Buc, ItemClass, RingHand, Skill, SkillLevel};
use serde::Deserialize;

use crate::observation::GameObservation;
use crate::session::AgentSession;
use crate::stage_hero::{apply_hero, check_hero, StageHero};
use crate::stage_monster::{add_monster, check_monster, set_tail, tail_squares, StageMonster};

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Stage {
    #[serde(default)]
    items: Vec<StageItem>,
    #[serde(default)]
    intrinsics: Vec<StageProp>,
    #[serde(default)]
    monsters: Vec<StageMonster>,
    hero: Option<StageHero>,
    skills: Option<serde_json::Map<String, serde_json::Value>>,
    hp: Option<u32>,
    level: Option<u32>,
    question: Option<StageQuestion>,
}

/// A staged pending question. `kind` picks the engine's variant, so the
/// transports see each way of answering: `lift` (yes/no/quit, about a dagger
/// that the stage puts under the hero), `identify`
/// (menu of the carried `items`, by index), `wish` and `call` (a line).
/// `prompt` is the test's own text; the cards that ask for real use the
/// engine's.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct StageQuestion {
    kind: String,
    prompt: String,
    #[serde(default)]
    items: Vec<usize>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct StageItem {
    name: String,
    qty: Option<u32>,
    buc: Option<String>,
    spe: Option<i8>,
    worn: Option<String>,
    known: Option<bool>,
    dknown: Option<bool>,
    bknown: Option<bool>,
    type_known: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct StageProp {
    prop: String,
    timeout: Option<u32>,
}

#[derive(Clone, Copy)]
enum Worn {
    Wield,
    Quiver,
    Armor,
    Ring(RingHand),
    Amulet,
}

fn parse_worn(s: &str) -> Result<Worn, String> {
    Ok(match s {
        "wield" => Worn::Wield,
        "quiver" => Worn::Quiver,
        "armor" => Worn::Armor,
        "ring_left" => Worn::Ring(RingHand::Left),
        "ring_right" => Worn::Ring(RingHand::Right),
        "amulet" => Worn::Amulet,
        _ => return Err(format!("unknown worn '{s}'")),
    })
}

pub(crate) fn parse_buc(s: Option<&str>) -> Result<Buc, String> {
    Ok(match s.map(str::to_ascii_lowercase).as_deref() {
        None | Some("uncursed") => Buc::Uncursed,
        Some("blessed") => Buc::Blessed,
        Some("cursed") => Buc::Cursed,
        Some(o) => return Err(format!("unknown buc '{o}'")),
    })
}

fn parse_prop(name: &str) -> Result<Prop, String> {
    let flat: String = name
        .chars()
        .filter(|c| *c != '_' && *c != ' ')
        .collect::<String>()
        .to_ascii_lowercase();
    let flat = match flat.as_str() {
        "seeinvisible" => "seeinvis".to_string(),
        "flying" | "levitation" | "warning" | "fast" | "invis" | "strangled" => flat,
        _ => flat,
    };
    Prop::ALL
        .into_iter()
        .find(|p| {
            let dbg = format!("{p:?}").to_ascii_lowercase();
            let serde = serde_json::to_value(p)
                .ok()
                .and_then(|v| v.as_str().map(|s| s.replace('_', "")))
                .unwrap_or_default();
            dbg == flat || serde == flat
        })
        .ok_or_else(|| format!("unknown prop '{name}'"))
}

fn parse_level(s: &str) -> Result<SkillLevel, String> {
    Ok(
        match s.to_ascii_lowercase().replace([' ', '_'], "").as_str() {
            "unskilled" => SkillLevel::Unskilled,
            "basic" => SkillLevel::Basic,
            "skilled" => SkillLevel::Skilled,
            "expert" => SkillLevel::Expert,
            "master" => SkillLevel::Master,
            "grandmaster" => SkillLevel::GrandMaster,
            _ => return Err(format!("unknown skill level '{s}'")),
        },
    )
}

impl AgentSession {
    /// A text action by name: `stage` (its JSON in `args.text`) here, every
    /// other name through [`Self::parse_named`] and one step.
    pub fn step_named(
        &mut self,
        name: &str,
        args: &crate::commands::ActionArgs,
    ) -> Result<GameObservation, String> {
        if name.trim().eq_ignore_ascii_case("stage") {
            return self.stage(args.text.as_deref().unwrap_or("{}"));
        }
        let action = self.parse_named(name, args)?;
        self.step(action)
    }

    /// `parse_action` with this session's inventory: `quiver` and
    /// `quivercount` may name their item by carried index.
    pub fn parse_named(
        &self,
        name: &str,
        args: &crate::commands::ActionArgs,
    ) -> Result<nethacked_sim::ActionAst, String> {
        if let Some(action) = self.answer_action(name, args.text.as_deref()) {
            return action;
        }
        let carried = crate::getobj::carried_ids(self.world());
        let args = crate::commands::m3::with_item_token(&carried, name, args)?;
        crate::commands::parse_action(name, &args)
    }

    /// The `stage` text action: `json` is the argument above. Refused unless
    /// dev mode is on. Returns the observation; the screen is `screen()`.
    pub fn stage(&mut self, json: &str) -> Result<GameObservation, String> {
        if !self.dev() {
            return Err("stage is available in dev mode only".into());
        }
        let st: Stage = serde_json::from_str(json).map_err(|e| format!("bad stage JSON: {e}"))?;
        self.check_stage(&st)?;
        self.apply_stage(st)?;
        Ok(self.get_observation())
    }

    /// Resolve every name and place before anything changes.
    fn check_stage(&self, st: &Stage) -> Result<(), String> {
        let w = self.world();
        for it in &st.items {
            let name = normalize_wish_name(&it.name);
            if w.ruleset.item(&name).is_none() {
                return Err(format!("unknown item '{}'", it.name));
            }
            parse_buc(it.buc.as_deref())?;
            if let Some(o) = &it.worn {
                parse_worn(o)?;
            }
            if it.qty == Some(0) {
                return Err("qty must be at least 1".into());
            }
        }
        for p in &st.intrinsics {
            parse_prop(&p.prop)?;
        }
        if let Some(q) = &st.question {
            if !["lift", "identify", "wish", "call"].contains(&q.kind.as_str()) {
                return Err(format!("unknown question kind '{}'", q.kind));
            }
            // the staged items join the pack before the question is built
            let pack = crate::getobj::carried_ids(w).len() + st.items.len();
            if q.kind != "wish" && pack == 0 || q.items.iter().any(|i| *i >= pack) {
                return Err("a staged question names an item that is not carried".into());
            }
        }
        let here = self.player_coord().ok_or("no hero")?;
        let mut taken: Vec<Coord> = Vec::new();
        for m in &st.monsters {
            if w.ruleset.monster(&m.name).is_none() {
                return Err(format!("unknown monster '{}'", m.name));
            }
            let at = offset(here, m.dx, m.dy)
                .ok_or_else(|| format!("monster '{}' is off the map", m.name))?;
            let busy = w.arena.actors.values().any(|a| a.coord == at && !a.is_dead);
            if !w.level.is_passable(at) || busy || taken.contains(&at) {
                return Err(format!("no room for '{}' at ({}, {})", m.name, m.dx, m.dy));
            }
            check_monster(w, m)?;
            taken.push(at);
            tail_squares(w, m, here, &mut taken)?;
        }
        check_hero(st.hero.as_ref(), &st.monsters)?;
        if let Some(sk) = &st.skills {
            for (k, v) in sk {
                if k == "slots" {
                    v.as_u64()
                        .filter(|n| *n <= 255)
                        .ok_or("skills.slots must be 0..=255")?;
                } else {
                    crate::commands::m3::skill(k).map_err(|_| format!("unknown skill '{k}'"))?;
                    parse_level(v.as_str().ok_or("a skill level is a string")?)?;
                }
            }
        }
        Ok(())
    }

    fn apply_stage(&mut self, st: Stage) -> Result<(), String> {
        let w = self.world_mut();
        for it in &st.items {
            add_item(w, it)?;
        }
        w.find_ac();
        for p in &st.intrinsics {
            let prop = parse_prop(&p.prop)?;
            w.set_intrinsic(prop, FROMOUTSIDE);
            if let Some(t) = p.timeout {
                w.set_itimeout(prop, i64::from(t));
            }
        }
        for (k, v) in st.skills.iter().flatten() {
            set_skill(w, k, v)?;
        }
        set_vitals(w, st.level, st.hp);
        let mut placed = Vec::new();
        for m in &st.monsters {
            let at = offset(w.hero_coord(), m.dx, m.dy).ok_or("off the map")?;
            let id = add_monster(w, m, at)?;
            let tail = tail_squares(w, m, w.hero_coord(), &mut Vec::new())?;
            set_tail(w, id, &tail)?;
            placed.push(id);
        }
        apply_hero(w, st.hero.as_ref(), &placed);
        w.update_memory();
        if let Some(q) = &st.question {
            let lifted = (q.kind == "lift")
                .then(|| add_floor_dagger(self.world_mut()))
                .transpose()?;
            self.world_mut().pending = Some(self.question_of(q, lifted)?);
        }
        self.last_events.clear();
        Ok(())
    }

    /// The pending question a staged one stands for, built once the staged
    /// items are carried: `items` index the pack as it then is. `lifted` is the
    /// floor object a `lift` question asks about.
    fn question_of(
        &self,
        q: &StageQuestion,
        lifted: Option<nethacked_arena::ItemId>,
    ) -> Result<nethacked_sim::question::PendingQuestion, String> {
        use nethacked_sim::question::{
            CallQuestion, IdentifyQuestion, LiftQuestion, PendingQuestion, QuestionRow,
            WishQuestion,
        };
        let w = self.world();
        let pack = crate::getobj::carried_ids(w);
        let prompt = q.prompt.clone();
        let first = |pack: &[nethacked_arena::ItemId]| {
            pack.first()
                .copied()
                .ok_or_else(|| "a staged question needs a carried item".to_string())
        };
        Ok(match q.kind.as_str() {
            "lift" => PendingQuestion::Lift(LiftQuestion {
                item: lifted.ok_or("a staged lift needs its floor object")?,
                count: 1,
                prompt,
                rest: Vec::new(),
            }),
            "wish" => PendingQuestion::Wish(WishQuestion {
                tries: 0,
                prompt,
                giver: Default::default(),
            }),
            "call" => PendingQuestion::Call(CallQuestion {
                otyp: crate::filters::otyp(w, first(&pack)?)
                    .ok_or("the item has no type")?
                    .obj_index(),
                prompt,
                spent: 0,
                rest: None,
            }),
            "identify" => {
                let mut rows = Vec::new();
                for i in &q.items {
                    let id = *pack.get(*i).ok_or_else(|| format!("no carried item {i}"))?;
                    rows.push(QuestionRow {
                        item: id,
                        letter: w.inv_letter(id),
                        text: w.doname(id),
                    });
                }
                PendingQuestion::Identify(IdentifyQuestion {
                    remaining: rows.len() as u32,
                    rows,
                    prompt,
                    next: false,
                    tries: 0,
                    spent: 0,
                })
            }
            other => return Err(format!("unknown question kind '{other}'")),
        })
    }
}

/// The object a staged `lift` question asks about: a dagger under the hero.
fn add_floor_dagger(w: &mut SimulationWorld) -> Result<nethacked_arena::ItemId, String> {
    let here = w.arena.actors.get(w.player_id).ok_or("no hero")?.coord;
    let rec = w
        .ruleset
        .create_item_record("dagger", ItemLocation::Floor(here), parse_buc(None)?)
        .ok_or("unknown item 'dagger'")?;
    Ok(w.arena.spawn_item(rec))
}

/// One staged item: carried, then worn or wielded through the engine.
fn add_item(w: &mut SimulationWorld, it: &StageItem) -> Result<(), String> {
    let name = normalize_wish_name(&it.name);
    let buc = parse_buc(it.buc.as_deref())?;
    let loc = ItemLocation::CarriedBy(w.player_id);
    let mut rec = w
        .ruleset
        .create_item_record(&name, loc, buc)
        .ok_or_else(|| format!("unknown item '{}'", it.name))?;
    let qty = it.qty.unwrap_or(1);
    if qty > 1 {
        rec.weight = rec.weight.saturating_mul(qty);
        rec.quantity = qty;
    }
    if let Some(spe) = it.spe {
        rec.enchantment = spe;
    }
    let flags = [
        (it.known, &mut rec.obj.known),
        (it.dknown, &mut rec.obj.dknown),
        (it.bknown, &mut rec.obj.bknown),
    ];
    for (set, bit) in flags {
        *bit = set.unwrap_or(*bit);
    }
    // the staged state knows the type unless the item says it does not
    if let Some(kind) = w.ruleset.item(&name).and_then(|d| d.id) {
        w.set_oc_name_known(kind, it.type_known.unwrap_or(true));
    }
    let coins = rec.class == ItemClass::Coin;
    let id = w.arena.spawn_item(rec);
    if coins {
        w.addinv(id, &mut Vec::new());
        return Ok(());
    }
    w.assigninvlet(id);
    let don = |w: &mut SimulationWorld, hand| {
        w.don_for_staging(id, hand)
            .map_err(|e| format!("{}: {e}", it.name))
    };
    match it.worn.as_deref().map(parse_worn).transpose()? {
        None => {}
        Some(Worn::Wield) => w.set_uwep(Some(id)),
        Some(Worn::Quiver) => w.set_uquiver(Some(id)),
        Some(Worn::Armor | Worn::Amulet) => don(w, None)?,
        Some(Worn::Ring(h)) => don(w, Some(h))?,
    }
    Ok(())
}

/// `skills.slots`, or one skill's level with room and practice to advance.
fn set_skill(w: &mut SimulationWorld, k: &str, v: &serde_json::Value) -> Result<(), String> {
    if k == "slots" {
        w.hero.skills.available_slots = v.as_u64().unwrap_or(0) as u8;
        return Ok(());
    }
    let skill: Skill = crate::commands::m3::skill(k)?;
    let level = parse_level(v.as_str().unwrap_or(""))?;
    let tree = &mut w.hero.skills;
    tree.skills.insert(skill, level);
    // Room to advance, and the practice that earns it.
    let want = next_level(level);
    if tree.max.get(&skill).is_none_or(|m| (*m as u8) < want as u8) {
        tree.max.insert(skill, want);
    }
    tree.advance
        .insert(skill, practice_needed_to_advance(level));
    Ok(())
}

/// XL (with the exp that level starts at) and HP.
fn set_vitals(w: &mut SimulationWorld, level: Option<u32>, hp: Option<u32>) {
    let pid = w.player_id;
    if let Some(n) = level {
        let n = n.max(1);
        if let Some(p) = w.arena.actors.get_mut(pid) {
            p.level = n as _;
        }
        w.progress.exp = nethacked_sim::progress::newuexp(n - 1) as _;
    }
    if let (Some(hp), Some(p)) = (hp, w.arena.actors.get_mut(pid)) {
        p.hp = hp as _;
        if (p.max_hp as u64) < u64::from(hp) {
            p.max_hp = hp as _;
        }
    }
}

pub(crate) fn offset(c: Coord, dx: i32, dy: i32) -> Option<Coord> {
    let x = usize::try_from(c.x as i64 + i64::from(dx)).ok()?;
    let y = usize::try_from(c.y as i64 + i64::from(dy)).ok()?;
    Coord::new(x, y)
}

/// Dev mode from the environment: `NETHACKED_DEV=1` (or `true`).
pub fn dev_from_env() -> bool {
    std::env::var("NETHACKED_DEV").is_ok_and(|v| v == "1" || v.eq_ignore_ascii_case("true"))
}
