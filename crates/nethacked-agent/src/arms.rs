//! The command arms beyond `zap`: each asks its C prompts in order, then
//! builds the [`ActionAst`] that `parse_action` builds for the same choice.
//! What C checks after the prompts is left to the core's step.

// Every error is an Ask or a Refused reply, never the large Done.
#![allow(clippy::result_large_err)]

use nethacked_core::engraving::EngravingMedium;
use nethacked_data::{ItemKindId as K, WornMask};
use nethacked_i18n::{Locale, Messages};
use nethacked_sim::{ActionAst, GoldUse, SimulationWorld};
use nethacked_types::{Coord, Direction, ItemClass, Tile};

use crate::actions::{corpse_here, suggests};
use crate::command::{
    ask_direction, refuse, Answer, Command, MenuMode, Plan, Prompt, PromptKind, Reply,
};
use crate::filters::{self, is_worn, otyp};
use crate::getobj::{ask_item, carried, carried_ids, Answers, Fit, ItemPick, ItemQuery};
use crate::menus::{heading, line, MenuAsk};
use crate::session::AgentSession;

mod enhance;
mod feature;
mod loot;
mod m3;
mod naming;
mod remarm;
mod stacks;
mod tip;
mod travel;
mod typeinv;
mod weapons;
mod worn;

pub(crate) use enhance::skill_lines;
pub(crate) use weapons::fired;

type Arm = Result<Plan, Reply>;

/// The command ends: nothing is said and no time passes.
fn nothing() -> Arm {
    Ok(Plan::Show(Vec::new()))
}

impl AgentSession {
    /// The arm of `cmd`; commands with no arm are not implemented.
    pub(crate) fn arm(&self, cmd: Command, answers: &mut Answers) -> Arm {
        let w = self.world();
        let never_mind = Messages::never_mind(w.locale);
        match cmd {
            Command::Drop => self.drop_item(answers),
            Command::Wield => self.wield(answers),
            Command::Quaff => self.quaff(answers),
            Command::Dip => self.dip(answers),
            Command::Sit => Ok(Plan::Act(ActionAst::Sit)),
            Command::Force => Ok(Plan::Act(ActionAst::Force)),
            Command::Loot => Ok(Plan::Act(ActionAst::Loot)),
            Command::Tip => Ok(Plan::Act(ActionAst::Tip)),
            Command::Teleport => Ok(Plan::Act(ActionAst::Teleport)),
            Command::Read => self.read(answers),
            Command::Apply => self.apply(answers),
            // C: apply.c dorub, before it asks what
            Command::Rub if weapons::handless(w) => {
                Err(refuse(Messages::cant_rub_without_hands(w.locale)))
            }
            Command::Rub => self.item_arm("rub", &filters::RUB, answers, ActionAst::Rub),
            Command::Eat => self.eat(answers),
            Command::Wear => self.put_on("wear", &filters::WEAR, answers),
            Command::PutOn => self.put_on("puton", &filters::PUT_ON, answers),
            Command::TakeOff => self.take_off(false, answers),
            Command::Remove => self.take_off(true, answers),
            Command::Offer => self.offer(answers),
            Command::Invoke => {
                let index = self.pick("invoke", &filters::INVOKE, answers)?;
                Ok(Plan::Act(ActionAst::Invoke(index)))
            }
            Command::EatHere => Ok(Plan::Act(ActionAst::EatHere)),
            Command::TinHere => Ok(Plan::Act(ActionAst::TinHere)),
            Command::Terrain => Ok(Plan::Act(ActionAst::Terrain)),
            Command::Genocided => Ok(Plan::Act(ActionAst::ListGenocided)),
            Command::Quiver => self.quiver(answers),
            Command::Engrave => self.engrave(answers),
            Command::Fire => self.fire(answers),
            Command::Throw => self.throw(answers),
            // C: cmd.c do_fight
            Command::Fight => toward(w, "fight", "", answers, |c, _| ActionAst::MeleeAttack(c)),
            Command::Kick if w.hero.mount.is_some() => kick_from_the_saddle(w, answers),
            Command::Kick => toward(w, "kick", "", answers, |c, _| ActionAst::Kick(c)),
            Command::Open => toward(w, "open", never_mind, answers, |c, _| {
                ActionAst::OpenDoor(c)
            }),
            Command::Close => toward(w, "close", "", answers, |c, _| ActionAst::CloseDoor(c)),
            Command::Untrap => toward(w, "untrap", "", answers, |c, _| ActionAst::Untrap(c)),
            Command::Pray | Command::Cast | Command::Jump => magic_arm(w, cmd, answers),
            Command::Turn | Command::KnownSpells => magic_arm(w, cmd, answers),
            Command::Ride => ride(w, answers),
            Command::Monster => Ok(Plan::Act(ActionAst::Monster)),
            cmd => self.m3_arm(cmd, answers),
        }
    }

    /// C `getobj` for a query whose `-` mimes and which takes no gold: the
    /// carried index picked.
    fn pick(&self, cmd: &str, q: &ItemQuery, answers: &mut Answers) -> Result<usize, Reply> {
        match self.pick_or_gold(cmd, q, answers)? {
            Some(index) => Ok(index),
            None => Err(refuse("")),
        }
    }

    /// C `getobj` for a query whose `-` mimes: the carried index picked, or
    /// none for the gold.
    fn pick_or_gold(
        &self,
        cmd: &str,
        q: &ItemQuery,
        answers: &mut Answers,
    ) -> Result<Option<usize>, Reply> {
        match ask_item(self, cmd, q, answers)? {
            ItemPick::Index(index) | ItemPick::Count(index, _) => Ok(Some(index)),
            ItemPick::Purse(_) => Ok(None),
            ItemPick::Hands => Err(refuse("")),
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

    /// C's `check_capacity((char *) 0)` ahead of a command's prompts.
    pub(crate) fn load_allows(&self) -> Result<(), Reply> {
        let w = self.world();
        if w.loaded_too_much() {
            return Err(refuse(Messages::too_much_stuff(w.locale)));
        }
        Ok(())
    }

    // C: part of `doread` (read.c), its getobj
    fn read(&self, answers: &mut Answers) -> Arm {
        self.load_allows()?;
        let picked = self.pick_or_gold("read", &filters::READ, answers)?;
        let coin = ActionAst::Gold(GoldUse::Read);
        Ok(Plan::Act(picked.map_or(coin, ActionAst::Read)))
    }

    // C: part of `doapply` (apply.c), its getobj
    fn apply(&self, answers: &mut Answers) -> Arm {
        self.load_allows()?;
        let picked = self.pick_or_gold("apply", &filters::APPLY, answers)?;
        let coin = ActionAst::Gold(GoldUse::Flip);
        Ok(Plan::Act(picked.map_or(coin, ActionAst::Apply)))
    }

    // C: eat.c doeat (floor food is not offered)
    fn eat(&self, answers: &mut Answers) -> Arm {
        // C doeat begins with floorfood: what lies here is asked about first, and then the pack
        if answers.is_empty() && self.food_underfoot() {
            return Ok(Plan::Act(ActionAst::EatHere));
        }
        let query = filters::eat_query(self.world());
        let Some(index) = self.pick_or_gold("eat", query, answers)? else {
            return Ok(Plan::Act(ActionAst::Gold(GoldUse::Eat)));
        };
        if filters::eat_ok(self.world(), index) == Fit::ExcludeSelectable {
            return Err(refuse(Messages::cannot_eat_that(self.world().locale)));
        }
        Ok(Plan::Act(ActionAst::Eat(index)))
    }

    /// Something at her feet that `floorfood` would ask about.
    // C: part of eat.c floorfood
    fn food_underfoot(&self) -> bool {
        let w = self.world();
        let pile = w.arena.items_at_floor(w.hero_coord());
        pile.iter().any(|&o| w.is_edible(o))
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
        let (armor, accessories) = w.count_worn_stuff();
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
            [id] => ids.iter().position(|c| c == id),
            _ => self.pick_or_gold(cmd, q, answers)?,
        };
        let Some(index) = index.filter(|i| is_worn(w, ids[*i])) else {
            return Err(refuse(Messages::not_wearing_that(w.locale)));
        };
        match accessory {
            true => Ok(Plan::Act(ActionAst::Remove(index))),
            false => Ok(Plan::Act(ActionAst::TakeOff(index))),
        }
    }

    // not modelled: with an offering in the pack too, C asks of the corpse at her feet first
    // (`floorfood`); here she picks from the pack (M8)
    // C: pray.c dosacrifice
    fn offer(&self, answers: &mut Answers) -> Arm {
        let w = self.world();
        let altar = matches!(w.level.get_tile(hero(w)), Tile::Altar { .. });
        if !altar {
            return Err(refuse(Messages::not_on_altar(w.locale)));
        }
        if corpse_here(w) && !suggests(w, &filters::OFFER) {
            return Ok(Plan::Act(ActionAst::OfferHere));
        }
        let index = self.pick("offer", &filters::OFFER, answers)?;
        Ok(Plan::Act(ActionAst::Sacrifice(index)))
    }

    /// The text is asked before the command, by what is known of the stylus.
    // C: engrave.c doengrave
    fn engrave(&self, answers: &mut Answers) -> Arm {
        self.load_allows()?;
        let stylus = match ask_item(self, "engrave", &filters::STYLUS, answers)? {
            ItemPick::Hands => None,
            ItemPick::Index(index) | ItemPick::Count(index, _) => Some(index),
            // not modelled: coins, which are no object of the pack here (M8)
            ItemPick::Purse(_) => return Err(refuse("")),
        };
        let text = match answers.take() {
            None => {
                let w = self.world();
                let otmp = stylus.and_then(|i| carried_ids(w).get(i).copied());
                return Err(Reply::Ask(Prompt {
                    id: "getlin:engrave".into(),
                    text: w.engrave_prompt(otmp),
                    kind: PromptKind::Text,
                }));
            }
            Some(Answer::Text(text)) => text.clone(),
            // C goes on with no text: a wand has spent its charge
            Some(Answer::Cancel) => String::new(),
            Some(_) => return Err(refuse("")),
        };
        Ok(Plan::Act(match stylus {
            Some(item_index) => ActionAst::EngraveWith { item_index, text },
            None => {
                let medium = EngravingMedium::Dust;
                ActionAst::Engrave { text, medium }
            }
        }))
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
/// for fight, kick and close also `<` and `>`). C's close spends the turn; here it
/// passes none. Open (C switches to `#loot`) and untrap go on to the core.
fn at_self(w: &SimulationWorld, cmd: &str, dir: Direction) -> Option<Reply> {
    let loc = w.locale;
    let level = matches!(dir, Direction::None | Direction::Up | Direction::Down);
    match cmd {
        // C: cmd.c rhack
        "fight" if level => {
            let vertical = matches!(dir, Direction::Up | Direction::Down);
            Some(refuse(Messages::fight_prefix_needs_move(vertical, loc)))
        }
        // C: dokick.c dokick
        "kick" if level => Some(refuse("")),
        // C: lock.c doclose
        "close" if level => Some(refuse(Messages::you_are_in_the_way(loc))),
        _ => None,
    }
}

/// Prayer and casting ask here; the engine asks the rest.
// C: cmd.c extcmdlist (`pray`, `cast`, `jump`, `turn`, `showspells`)
fn magic_arm(w: &SimulationWorld, cmd: Command, answers: &mut Answers) -> Arm {
    match cmd {
        Command::Pray => pray(w, answers),
        Command::Cast => cast(w, answers),
        Command::Jump => Ok(Plan::Act(ActionAst::Jump)),
        Command::Turn => Ok(Plan::Act(ActionAst::TurnUndead)),
        _ => Ok(Plan::Act(ActionAst::KnownSpells)),
    }
}

// C: pray.c dopray (prayconfirm is on by default)
fn pray(w: &SimulationWorld, answers: &mut Answers) -> Arm {
    confirmed(w, "pray", Messages::pray_confirm, ActionAst::Pray, answers)
}

/// A kick needs no direction from the saddle: it is the steed's, if she says so.
// C: dokick.c dokick
fn kick_from_the_saddle(w: &SimulationWorld, answers: &mut Answers) -> Arm {
    let kick = ActionAst::Kick(w.hero_coord());
    if !w.can_kick_a_steed() {
        return Ok(Plan::Act(kick)); // the engine says why
    }
    confirmed(w, "kick", Messages::kick_your_steed, kick, answers)
}

/// C `yn_function(query, ynchars, ...) == 'y'` before a command.
fn confirmed(
    w: &SimulationWorld,
    id: &str,
    query: fn(Locale) -> &'static str,
    action: ActionAst,
    answers: &mut Answers,
) -> Arm {
    match answers.take() {
        None => Err(Reply::Ask(Prompt {
            id: format!("yn_function:{id}"),
            text: query(w.locale).into(),
            kind: PromptKind::YesNo {
                choices: "yn".into(),
            },
        })),
        Some(Answer::YesNo('y')) => Ok(Plan::Act(action)),
        Some(_) => Err(refuse("")),
    }
}

// C: spell.c docast -> getspell; the engine asks where the spell goes
fn cast(w: &SimulationWorld, answers: &mut Answers) -> Arm {
    let loc = w.locale;
    if w.spells.spl_book.is_empty() {
        return Err(refuse(Messages::no_spells_known(loc)));
    }
    if let Some(why) = w.casting_refused() {
        return Err(refuse(Messages::caster_line(why, loc)));
    }
    let picked = spell_menu(w, answers)?;
    picked
        .map(|spell| Plan::Act(ActionAst::CastAsk(spell)))
        .ok_or_else(|| refuse(""))
}

/// C `spell.c dospellmenu(SPELLMENU_CAST)`: one line per known spell.
fn spell_menu(w: &SimulationWorld, answers: &mut Answers) -> Result<Option<usize>, Reply> {
    let mut rows = vec![(None, heading(Messages::spell_menu_heading(w.locale)))];
    let spells = w.spell_rows().into_iter().enumerate();
    rows.extend(spells.map(|(i, row)| (Some(i), line(row.text, row.letter))));
    let ask = MenuAsk {
        id: "cast",
        title: Messages::choose_spell(w.locale).into(),
        how: MenuMode::One,
    };
    let picked = ask.select(rows, answers)?.unwrap_or_default();
    Ok(picked.first().map(|(spell, _)| *spell))
}

// C: steed.c doride
fn ride(w: &SimulationWorld, answers: &mut Answers) -> Arm {
    if w.hero.mount.is_some() {
        return Ok(Plan::Act(ActionAst::Ride(None)));
    }
    let Some(dir) = ask_direction("ride", w.locale, answers)? else {
        return Err(refuse(""));
    };
    Ok(Plan::Act(ActionAst::Ride(Some(dir))))
}
