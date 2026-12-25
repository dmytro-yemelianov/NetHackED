//! The staged pending question of a stage.

use nethacked_arena::ItemLocation;
use nethacked_sim::SimulationWorld;

use crate::session::AgentSession;
use crate::stage::{parse_buc, StageQuestion};

impl AgentSession {
    /// The pending question a staged one stands for, built once the staged
    /// items are carried: `items` index the pack as it then is. `lifted` is the
    /// floor object a `lift` question asks about.
    pub(crate) fn question_of(
        &self,
        q: &StageQuestion,
        lifted: Option<nethacked_arena::ItemId>,
    ) -> Result<nethacked_sim::question::PendingQuestion, String> {
        use nethacked_sim::question::{
            CallQuestion, IdentifyQuestion, LiftQuestion, PendingQuestion, QuestionRow,
            WishQuestion,
        };
        let (w, pack) = (self.world(), crate::getobj::carried_ids(self.world()));
        let prompt = q.prompt.clone();
        Ok(match q.kind.as_str() {
            "lift" => PendingQuestion::Lift(LiftQuestion {
                item: lifted.ok_or("a staged lift needs its floor object")?,
                count: 1,
                prompt,
                rest: Vec::new(),
                loot: None,
                grapple: None,
            }),
            "wish" => PendingQuestion::Wish(WishQuestion {
                tries: 0,
                prompt,
                giver: Default::default(),
            }),
            "call" => PendingQuestion::Call(CallQuestion {
                otyp: crate::filters::otyp(w, first_item(&pack)?)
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
                    throne: None,
                })
            }
            other => return Err(format!("unknown question kind '{other}'")),
        })
    }
}

/// The object a staged `lift` question asks about: a dagger under the hero.
pub(crate) fn add_floor_dagger(w: &mut SimulationWorld) -> Result<nethacked_arena::ItemId, String> {
    let here = w.arena.actors.get(w.player_id).ok_or("no hero")?.coord;
    let rec = w
        .ruleset
        .create_item_record("dagger", ItemLocation::Floor(here), parse_buc(None)?)
        .ok_or("unknown item 'dagger'")?;
    Ok(w.arena.spawn_item(rec))
}

fn first_item(pack: &[nethacked_arena::ItemId]) -> Result<nethacked_arena::ItemId, String> {
    let none = || "a staged question needs a carried item".to_string();
    pack.first().copied().ok_or_else(none)
}
