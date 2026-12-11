//! The command arms beyond `zap`: each asks its C prompts in order, then
//! builds the [`ActionAst`] that `parse_action` builds for the same choice.
//! What C checks after the prompts is left to the core's step.

// Every error is an Ask or a Refused reply, never the large Done.
#![allow(clippy::result_large_err)]

use nethacked_core::ac::ArmorSlot;
use nethacked_core::engraving::EngravingMedium;
use nethacked_core::magic::SpellKind;
use nethacked_data::{ItemKindId as K, WornMask};
use nethacked_i18n::Messages;
use nethacked_sim::{ActionAst, SimulationWorld};
use nethacked_types::{Coord, Direction, ItemClass, Tile};

use crate::command::{
    ask_direction, inventory_letter, refuse, Answer, Command, MenuItem, MenuMode, Plan, Prompt,
    PromptKind, Reply,
};
use crate::filters::{self, is_worn, otyp, worn_stuff};
use crate::getobj::{ask_item, carried, carried_ids, Answers, Fit, ItemPick, ItemQuery};
use crate::session::AgentSession;

mod m3;
mod remarm;
mod worn;

type Arm = Result<Plan, Reply>;

impl AgentSession {
    /// The arm of `cmd`; commands with no arm are not implemented.
    pub(crate) fn arm(&self, cmd: Command, answers: &mut Answers) -> Arm {
        let w = self.world();
        let never_mind = Messages::never_mind(w.locale);
        match cmd {
            Command::Drop => self.item_arm("drop", &filters::DROP, answers, ActionAst::Drop),
            Command::Wield => self.wield(answers),
            Command::Quaff => self.item_arm("quaff", &filters::DRINK, answers, ActionAst::Quaff),
            Command::Read => self.item_arm("read", &filters::READ, answers, ActionAst::Read),
            Command::Apply => self.item_arm("apply", &filters::APPLY, answers, ActionAst::Apply),
            Command::Rub => self.item_arm("rub", &filters::RUB, answers, ActionAst::Rub),
            Command::Eat => self.eat(answers),
            Command::Wear => self.put_on("wear", &filters::WEAR, answers),
            Command::PutOn => self.put_on("puton", &filters::PUT_ON, answers),
            Command::TakeOff => self.take_off(false, answers),
            Command::Remove => self.take_off(true, answers),
            Command::Offer => self.offer(answers),
            Command::Quiver => self.quiver(answers),
            Command::Engrave => self.engrave(answers),
            Command::Fire => toward(w, "fire", "", answers, |_, d| ActionAst::Fire(d)),
            Command::Kick => toward(w, "kick", "", answers, |c, _| ActionAst::Kick(c)),
            Command::Open => toward(w, "open", never_mind, answers, |c, _| {
                ActionAst::OpenDoor(c)
            }),
            Command::Close => toward(w, "close", "", answers, |c, _| ActionAst::CloseDoor(c)),
            Command::Untrap => toward(w, "untrap", "", answers, |c, _| ActionAst::Untrap(c)),
            Command::Pray => pray(w, answers),
            Command::Cast => cast(w, answers),
            Command::Ride => ride(w, answers),
            cmd => self.m3_arm(cmd, answers),
        }
    }

    /// C `getobj` for a query whose `-` mimes: the carried index picked.
    fn pick(&self, cmd: &str, q: &ItemQuery, answers: &mut Answers) -> Result<usize, Reply> {
        match ask_item(self, cmd, q, answers)? {
            ItemPick::Index(index) => Ok(index),
            ItemPick::Hands => Err(refuse("")),
        }
    }

    // C: wield.c dowield -> ready_weapon
    fn wield(&self, answers: &mut Answers) -> Arm {
        let w = self.world();
        match ask_item(self, "wield", &filters::WIELD, answers)? {
            ItemPick::Index(index) => Ok(Plan::Act(ActionAst::Wield(index))),
            ItemPick::Hands if w.uwep().is_some() => Ok(Plan::Act(ActionAst::WieldHands)),
            ItemPick::Hands => {
                let gloves = w.worn_in(ArmorSlot::Gloves).is_some();
                Err(refuse(Messages::already_empty_handed(gloves, w.locale)))
            }
        }
    }

    fn item_arm(
        &self,
        cmd: &str,
        q: &ItemQuery,
        answers: &mut Answers,
        act: fn(usize) -> ActionAst,
    ) -> Arm {
        Ok(Plan::Act(act(self.pick(cmd, q, answers)?)))
    }

    // C: eat.c doeat (floor food is not offered)
    fn eat(&self, answers: &mut Answers) -> Arm {
        let index = self.pick("eat", &filters::EAT, answers)?;
        if filters::eat_ok(self.world(), index) == Fit::ExcludeSelectable {
            return Err(refuse(Messages::cannot_eat_that(self.world().locale)));
        }
        Ok(Plan::Act(ActionAst::Eat(index)))
    }

    // C: do_wear.c dowear, doputon -> accessory_or_armor_on. A ring goes
    // to `PutOn`, with C's hand question when both ring fingers are free;
    // `W` sends the rest to `Wear`, `P` to `PutOn`.
    fn put_on(&self, cmd: &str, q: &ItemQuery, answers: &mut Answers) -> Arm {
        let w = self.world();
        if let Some(full) = m3::all_slots_full(w, cmd) {
            return Err(refuse(full));
        }
        let index = self.pick(cmd, q, answers)?;
        let id = carried_ids(w)[index];
        let ring = carried(w, index).is_some_and(|i| i.class == ItemClass::Ring)
            || otyp(w, id) == Some(K::MEAT_RING);
        if is_worn(w, id) {
            return Err(refuse(Messages::already_wearing_that(w.locale)));
        }
        let worn = w.worn();
        let (left, right) = (worn.slot(WornMask::W_RINGL), worn.slot(WornMask::W_RINGR));
        if ring && left.is_none() && right.is_none() {
            let hand = Some(m3::ring_hand(cmd, w.locale, answers)?);
            return Ok(Plan::Act(ActionAst::PutOn { item: index, hand }));
        }
        if ring || cmd == "puton" {
            return Ok(Plan::Act(ActionAst::PutOn {
                item: index,
                hand: None,
            }));
        }
        Ok(Plan::Act(ActionAst::Wear(index)))
    }

    // C: do_wear.c dotakeoff, doremring -> armor_or_accessory_off. C asks
    // only when not exactly one armor piece (`T`) or accessory (`R`) is
    // worn (count_worn_stuff).
    fn take_off(&self, accessory: bool, answers: &mut Answers) -> Arm {
        let w = self.world();
        let (armor, accessories) = worn_stuff(w);
        if armor.is_empty() && accessories.is_empty() {
            // not modelled: uskin, "The dragon scales are merged with your skin!" (M7)
            return Err(refuse(if accessory {
                Messages::not_wearing_accessories(w.locale)
            } else {
                Messages::not_wearing_armor(w.locale)
            }));
        }
        let (only, cmd, q) = match accessory {
            true => (accessories, "remove", &filters::REMOVE),
            false => (armor, "takeoff", &filters::TAKE_OFF),
        };
        let ids = carried_ids(w);
        let index = match only.as_slice() {
            [id] => ids.iter().position(|c| c == id).ok_or_else(|| refuse(""))?,
            _ => self.pick(cmd, q, answers)?,
        };
        if !is_worn(w, ids[index]) {
            return Err(refuse(Messages::not_wearing_that(w.locale)));
        }
        match accessory {
            true => Ok(Plan::Act(ActionAst::Remove(index))),
            false => Ok(Plan::Act(ActionAst::TakeOff(index))),
        }
    }

    // C: pray.c dosacrifice (floor corpses are not offered)
    fn offer(&self, answers: &mut Answers) -> Arm {
        let w = self.world();
        let altar = matches!(
            w.level.get_tile(hero(w)),
            Tile::Altar { .. } | Tile::HighAltar { .. }
        );
        if !altar {
            return Err(refuse(Messages::not_on_altar(w.locale)));
        }
        let index = self.pick("offer", &filters::OFFER, answers)?;
        Ok(Plan::Act(ActionAst::Sacrifice(index)))
    }

    // C: wield.c dowieldquiver -> doquiver_core("ready")
    fn quiver(&self, answers: &mut Answers) -> Arm {
        let w = self.world();
        let ids = carried_ids(w);
        if ids.is_empty() {
            return Err(refuse(Messages::nothing_to_ready(w.locale)));
        }
        let quivered = w.uquiver().is_some();
        let hands = if quivered {
            Fit::Suggest
        } else {
            Fit::Downplay
        };
        let q = ItemQuery {
            hands,
            ..filters::READY
        };
        match ask_item(self, "quiver", &q, answers)? {
            ItemPick::Index(index) => Ok(Plan::Act(ActionAst::Quiver(ids[index]))),
            ItemPick::Hands if quivered => Ok(Plan::Act(ActionAst::QuiverEmpty)),
            ItemPick::Hands => Err(refuse(Messages::no_ammo_readied_already(w.locale))),
        }
    }

    // C: engrave.c doengrave. Every stylus writes in the dust: the medium of
    // the item (doengrave_sfx_item) is not ported.
    fn engrave(&self, answers: &mut Answers) -> Arm {
        let loc = self.world().locale;
        ask_item(self, "engrave", &filters::STYLUS, answers)?;
        let text = match answers.take() {
            None => {
                return Err(Reply::Ask(Prompt {
                    id: "getlin:engrave".into(),
                    text: Messages::write_in_dust(loc).into(),
                    kind: PromptKind::Text,
                }))
            }
            // C mungspaces
            Some(Answer::Text(text)) => text.split_whitespace().collect::<Vec<_>>().join(" "),
            Some(Answer::Cancel) => String::new(),
            Some(_) => return Err(refuse("")),
        };
        if text.is_empty() {
            return Err(refuse(Messages::never_mind(loc)));
        }
        let medium = EngravingMedium::Dust(1);
        Ok(Plan::Act(ActionAst::Engrave { text, medium }))
    }
}

/// The hero's square.
fn hero(w: &SimulationWorld) -> Coord {
    let hero = w.arena.actors.get(w.player_id);
    hero.map_or(Coord::new_unchecked(0, 0), |a| a.coord)
}

/// The square `dir` from the hero; the hero's own for `.`, `<` and `>`.
fn neighbour(w: &SimulationWorld, dir: Direction) -> Coord {
    let hero = hero(w);
    hero.step(dir).unwrap_or(hero)
}

/// C `getdir`, then `act` on the neighbour; `cancel` is C's text on a cancel.
fn toward(
    w: &SimulationWorld,
    cmd: &str,
    cancel: &str,
    answers: &mut Answers,
    act: impl Fn(Coord, Direction) -> ActionAst,
) -> Arm {
    match ask_direction(cmd, w.locale, answers)? {
        Some(dir) => match at_self(w, cmd, dir) {
            Some(refusal) => Err(refusal),
            None => Ok(Plan::Act(act(neighbour(w, dir), dir))),
        },
        None => Err(refuse(cancel)),
    }
}

/// C's answer when the direction leaves the hero where she is (`.`, `s`, and
/// for kick and close also `<` and `>`). C's close spends the turn; here it
/// passes none. Open (C switches to `#loot`) and untrap go on to the core.
fn at_self(w: &SimulationWorld, cmd: &str, dir: Direction) -> Option<Reply> {
    let loc = w.locale;
    let level = matches!(dir, Direction::None | Direction::Up | Direction::Down);
    match cmd {
        // C: dokick.c dokick
        "kick" if level => Some(refuse("")),
        // C: dothrow.c throw_obj
        "fire" if dir == Direction::None => Some(refuse(Messages::throw_at_yourself(loc))),
        // C: lock.c doclose
        "close" if level => Some(refuse(Messages::you_are_in_the_way(loc))),
        _ => None,
    }
}

// C: pray.c dopray (prayconfirm is on by default)
fn pray(w: &SimulationWorld, answers: &mut Answers) -> Arm {
    match answers.take() {
        None => Err(Reply::Ask(Prompt {
            id: "yn_function:pray".into(),
            text: Messages::pray_confirm(w.locale).into(),
            kind: PromptKind::YesNo {
                choices: "yn".into(),
            },
        })),
        Some(Answer::YesNo('y')) => Ok(Plan::Act(ActionAst::Pray)),
        Some(_) => Err(refuse("")),
    }
}

// C: spell.c docast -> getspell, spelleffects -> getdir. Every spell the core
// knows is IMMEDIATE or RAY in C, so each asks a direction.
fn cast(w: &SimulationWorld, answers: &mut Answers) -> Arm {
    let loc = w.locale;
    if w.known_spells.is_empty() {
        return Err(refuse(Messages::no_spells_known(loc)));
    }
    let spell_index = match answers.take() {
        None => return Err(Reply::Ask(spell_menu(w))),
        Some(Answer::Menu(picked)) => match picked.as_slice() {
            [i] if *i < w.known_spells.len() => *i,
            _ => return Err(refuse("")),
        },
        Some(_) => return Err(refuse("")),
    };
    match ask_direction("cast", loc, answers)? {
        Some(dir) => Ok(Plan::Act(ActionAst::Cast { spell_index, dir })),
        // C releases the energy toward the last direction; the core cannot.
        None => Err(refuse("")),
    }
}

/// C `spell.c dospellmenu(SPELLMENU_CAST)`: one line per known spell.
fn spell_menu(w: &SimulationWorld) -> Prompt {
    let items = w.known_spells.iter().enumerate();
    let items = items.map(|(i, (kind, _))| MenuItem {
        text: Messages::spell_name(spell_name(*kind), w.locale),
        keys: inventory_letter(i).to_string(),
    });
    Prompt {
        id: "select_menu:cast".into(),
        text: Messages::choose_spell(w.locale).into(),
        kind: PromptKind::Menu {
            items: items.collect(),
            mode: MenuMode::One,
        },
    }
}

/// The C spell a core spell kind stands for.
fn spell_name(kind: SpellKind) -> &'static str {
    match kind {
        SpellKind::ForceBolt => "force bolt",
        SpellKind::MagicMissile => "magic missile",
        SpellKind::CureLightWounds => "healing",
        SpellKind::ExtraHealing => "extra healing",
    }
}

// C: steed.c doride
fn ride(w: &SimulationWorld, answers: &mut Answers) -> Arm {
    if w.hero.mount.is_some() {
        return Ok(Plan::Act(ActionAst::Dismount));
    }
    let Some(dir) = ask_direction("ride", w.locale, answers)? else {
        return Err(refuse(""));
    };
    let steed = w.actor_at(neighbour(w, dir));
    match steed.filter(|id| *id != w.player_id) {
        Some(steed) => Ok(Plan::Act(ActionAst::Mount(steed))),
        None => Err(refuse(Messages::nobody_there(w.locale))),
    }
}
