//! Action and Effect AST in Safe Rust.
//!
//! Modelled in Lean 4 in `NetMechanics.AST` (machine-checked model; not formally linked to this code).
//! Implements deep embedding of actions, atomic state effects, and operational semantics.

use crate::buc::Buc;
use crate::combat::Combatant;
use crate::energy::NORMAL_SPEED;
use crate::engraving::EngravingMedium;
use crate::grid::{Coord, Tile};
use serde::{Deserialize, Serialize};

pub use nethacked_types::{ActorId, Direction, RingHand, Skill, SlotId};

/// The hero's answer to the question the engine is waiting on (see
/// `ActionAst::Answer`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Reply {
    /// `y` of a yes/no question.
    Yes,
    /// `n` of a yes/no question.
    No,
    /// `q`, or Escape: leave the question.
    Quit,
    /// The line typed at a `getlin` prompt.
    Text(String),
    /// The rows picked from a menu: each is a row's index and a count (0: all
    /// of it).
    Picks(Vec<(usize, u32)>),
    /// The square chosen with the cursor (`getpos`).
    Position(Coord),
}

/// What a command does with the hero's gold. It is C's one `$` stack of the
/// pack and here a number, the purse, so no item index names it. `count` is
/// the count typed at getobj's prompt (`None`: all of it), which splits that
/// many off.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum GoldUse {
    /// `d` and `$` (C `dodrop`).
    Drop { count: Option<u32> },
    /// `t` and `$` (C `throw_gold`); `dir` is `None` when the direction was
    /// cancelled, which undoes the split.
    Throw {
        count: Option<u32>,
        dir: Option<Direction>,
    },
    /// `Q`, or `f` with nothing quivered, and `$` (C `doquiver_core`).
    Ready { count: Option<u32> },
    /// `r` and `$` (C `doread`).
    Read,
    /// `a` and `$` (C `flip_coin`).
    Flip,
    /// `e` and `$` (C `doeat`), of who lives on metal.
    Eat,
}

/// How the hero runs: C's `context.run` (context.h:146) set by `rhack` (cmd.c:1397, `do_rush`
/// :1599, `do_run` :1615). Travel (`context.run == 8`) is [`ActionAst::Travel`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RunMode {
    /// `H` and the other shifted movement keys (`context.run == 1`).
    Shift,
    /// `#rush` (`context.run == 2`).
    Rush,
    /// `#run` (`context.run == 3`).
    Run,
}

impl RunMode {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActionAst {
    Move(Direction),
    MeleeAttack(Coord),
    OpenDoor(Coord),
    CloseDoor(Coord),
    Kick(Coord),
    PickUp,
    Drop(usize),
    Wield(usize),
    /// Put on an owned suit of armor; subsequent actions wait while dressing.
    Wear(usize),
    /// Take off the selected worn suit of armor.
    Remove(usize),
    /// `#dip` (C `dodip`).
    Dip {
        /// `None`: her hands (`-`).
        item_index: Option<usize>,
        /// The carried potion to dip into. `None`: no potion was named; C asks
        /// about the fountain, the sink or the pool first.
        potion: Option<usize>,
    },
    PutInContainer {
        item_index: usize,
        container_index: usize,
    },
    TakeFromContainer {
        container_index: usize,
        item_index: usize,
    },
    /// `q`; `None`: no potion was named (C `dodrink` asks about the fountain
    /// or the sink first).
    Quaff(Option<usize>),
    /// `#sit` (C `dosit`).
    Sit,
    /// `#force` (C `doforce`).
    Force,
    /// `#loot` (C `doloot`): the containers underfoot.
    Loot,
    /// `#tip` (C `dotip`): a container underfoot or of the pack.
    Tip,
    /// `^T` (C `dotelecmd`).
    Teleport,
    Read(usize),
    Engrave {
        text: String,
        medium: EngravingMedium,
    },
    ZapWand {
        dir: Direction,
        energy: u32,
    },
    /// Select an index in the complete directly carried inventory snapshot.
    ZapSelectedWand {
        item_index: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        expected_item: Option<SlotId>,
        dir: Direction,
        energy: u32,
    },
    CancelZapSelection,
    Wait,
    Pray,
    /// A spell at a square (C `throwspell`'s `getpos`).
    CastAt {
        spell_index: usize,
        at: Coord,
    },
    /// A spell picked from the menu (C `docast`), which asks for the direction
    /// or the square where it needs one.
    CastAsk(usize),
    /// `#turn` (C `doturn`).
    TurnUndead,
    /// `#jump` (C `dojump`).
    Jump,
    /// `+` (C `dovspell`): the known spells.
    KnownSpells,
    /// `#offer` of what lies here (C `floorfood("sacrifice")`).
    OfferHere,
    /// `#invoke` the carried object (C `doinvoke`).
    Invoke(usize),
    /// `e` of what lies here (C `floorfood("eat")`).
    EatHere,
    /// The tinning kit on what lies here (C `floorfood("tin")`).
    TinHere,
    /// `#terrain` (C `doterrain`).
    Terrain,
    /// `#genocided` (C `dogenocided`).
    ListGenocided,
    /// Engrave with a carried object (C `doengrave`'s `getobj`).
    EngraveWith {
        item_index: usize,
        text: String,
    },
    /// Apply a wand to break it (C `do_break_wand`).
    BreakWand(usize),
    Pay,
    /// `#chat` in a direction (C `dochat`, talk.c).
    Chat(Direction),
    /// Run in a direction (C `rhack` with `context.run`).
    Run(Direction, RunMode),
    /// `_`: travel to a square (C `dotravel`, cmd.c:5366).
    Travel(Coord),
    /// `^_`: travel to the square last chosen (C `dotravel` with `iflags.travelcc`).
    Retravel,
    /// `^O` and `#overview`: what she knows of the dungeon (C `dooverview`).
    Overview,
    /// `#annotate`: name the level (C `donamelevel`).
    Annotate,
    /// `I` then `u`: list the items that are on a shopkeeper's bill (C `dotypeinv`).
    InventoryBill,
    Sacrifice(usize),
    Ascend,
    Descend,
    Eat(usize),
    Cast {
        spell_index: usize,
        dir: Direction,
    },
    Wish(String),
    Rub(usize),
    Apply(usize),
    Quiver(SlotId),
    Fire(Direction),
    /// `#ride` towards a direction; `None` when she rides already.
    Ride(Option<Direction>),
    /// `#monster`.
    Monster,
    Search,
    Untrap(Coord),
    /// `P`: put on the carried ring, amulet or eyewear at `item`; `hand`
    /// answers C's ring-finger question (C `doputon`).
    PutOn {
        item: usize,
        hand: Option<RingHand>,
    },
    /// `T`: take off the worn item at `item` (C `dotakeoff`).
    TakeOff(usize),
    /// `A`: take off the listed worn items (C `doddoremarm`).
    TakeOffAll(Vec<usize>),
    /// `w -`: empty the hands (C `dowield` with `-`).
    WieldHands,
    /// `w` with a count: wield `count` of the stack at `item` (C `dowield`).
    WieldCount {
        item: usize,
        count: u32,
    },
    /// `Q -`: empty the quiver (C `dowieldquiver` with `-`).
    QuiverEmpty,
    /// `Q` with a count: ready `count` of the stack `item` (C `dowieldquiver`).
    QuiverCount {
        item: SlotId,
        count: u32,
    },
    /// `x`: swap the wielded and the alternate weapon (C `doswapweapon`).
    Swap,
    /// `X`: two-weapon combat on or off (C `dotwoweapon`).
    TwoWeapon,
    /// `t`: throw the carried item at `item` toward `dir`; `count` is the
    /// count typed at getobj's prompt, which splits that many off the stack
    /// first (invent.c:2075-2084); `shotlimit` is C's count prefix, a cap on
    /// the volley; `dir` is `None` when the direction was cancelled, which
    /// undoes the split (C `dothrow`, `throw_obj`).
    Throw {
        item: usize,
        count: Option<u32>,
        shotlimit: Option<u32>,
        dir: Option<Direction>,
    },
    /// `f` with nothing quivered: C `dofire`'s `doquiver_core("fire")`
    /// readies `count` of the carried `item` (0: the whole stack), then the
    /// same `f` goes on to fire-assist or to the throw toward `dir` (`None`:
    /// the direction was cancelled), capped by the count prefix `shotlimit`.
    FireRefill {
        item: SlotId,
        count: u32,
        shotlimit: Option<u32>,
        dir: Option<Direction>,
    },
    /// `#enhance`: advance a weapon skill (C `enhance_weapon_skill`).
    Enhance(Skill),
    /// `d` with a count: drop `count` of the stack at `item` (C `dodrop`).
    DropCount {
        item: usize,
        count: u32,
    },
    /// `,`: pick up some of the floor objects: each pick is an index into the
    /// pile (`items_at_floor`, the top object first, as `:` lists it) and a count (0: all of it) (C `pickup` over a menu's picks).
    PickUpSome {
        picks: Vec<(usize, u32)>,
    },
    /// `#name` type, `C`: call the type of the stack at `item` by `name`
    /// (empty: clear it) (C `docallcmd`, `docall`).
    CallType {
        item: usize,
        name: String,
    },
    /// `#name` object: name the stack at `item` (empty: clear it) (C `do_oname`).
    NameItem {
        item: usize,
        name: String,
    },
    /// `#name` floor object: call the type of the object remembered at `at`, or
    /// under the hero when `at` is `None` (C `namefloorobj`: getpos, then the
    /// `u_at` branch or `object_from_map`).
    CallFloor {
        name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at: Option<Coord>,
    },
    /// `\` menu: rename a discovery, given by the row's number: the type's
    /// place in C's `disco[]` (its class's base and the order of discovery;
    /// C `rename_disco`'s menu identifier). It tells no type.
    RenameDiscovery {
        number: u16,
        name: String,
    },
    /// `#adjust`: move or swap the inventory letter `from` to `to` (C `doorganize`).
    /// `count` is the typed count of GETOBJ_ALLOWCNT (invent.c:4981): only that many
    /// of the stack move, the rest stays (C `doorganize_core` `splitting`); `None`
    /// moves the whole stack.
    Adjust {
        from: char,
        to: char,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        count: Option<u32>,
    },
    /// A command whose object is the hero's gold, the letter `$`.
    Gold(GoldUse),
    /// The answer to the question the engine is waiting on (`pending` in the
    /// sim). While a question is pending every other action is refused with
    /// no time; with nothing pending an answer takes no time either.
    Answer(Reply),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum EffectAst {
    SpendEnergy(u32),
    RestoreEnergy(u32),
    InflictDamage(u32),
    HealDamage(u32),
    MovePlayer(Coord),
    SetTile { coord: Coord, new_tile: Tile },
    TransformBuc { item_index: usize, new_buc: Buc },
    LogMessage(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldState {
    pub player_coord: Coord,
    pub player_energy: u32,
    pub player_combat: Combatant,
    pub turn: u64,
}

impl WorldState {
    pub fn apply_effect(&mut self, effect: &EffectAst) {
        match effect {
            EffectAst::SpendEnergy(amt) => {
                self.player_energy = self.player_energy.saturating_sub(*amt);
            }
            EffectAst::RestoreEnergy(amt) => {
                self.player_energy += *amt;
            }
            EffectAst::InflictDamage(amt) => {
                self.player_combat.apply_damage(*amt);
            }
            EffectAst::HealDamage(amt) => {
                let max_hp = self.player_combat.max_hp;
                self.player_combat.hp = (self.player_combat.hp + *amt).min(max_hp);
            }
            EffectAst::MovePlayer(coord) => {
                self.player_coord = *coord;
            }
            EffectAst::SetTile { .. } => {}
            EffectAst::TransformBuc { .. } => {}
            EffectAst::LogMessage(_) => {}
        }
    }

    pub fn apply_effects(&mut self, effects: &[EffectAst]) {
        for eff in effects {
            self.apply_effect(eff);
        }
    }

    pub fn eval_action(&mut self, action: &ActionAst) -> Vec<EffectAst> {
        let effects = match action {
            ActionAst::Wait => vec![EffectAst::SpendEnergy(NORMAL_SPEED)],
            ActionAst::Move(_) => vec![EffectAst::SpendEnergy(NORMAL_SPEED)],
            ActionAst::MeleeAttack(_) => vec![EffectAst::SpendEnergy(NORMAL_SPEED)],
            _ => vec![EffectAst::SpendEnergy(NORMAL_SPEED)],
        };
        self.apply_effects(&effects);
        effects
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ast_wait_eval() {
        let mut world = WorldState {
            player_coord: Coord::new(10, 10).unwrap(),
            player_energy: 12,
            player_combat: Combatant {
                hp: 12,
                max_hp: 12,
                ac: 10,
                level: 1,
                to_hit_bonus: 0,
                damage_bonus: 0,
                is_dead: false,
            },
            turn: 1,
        };

        let effects = world.eval_action(&ActionAst::Wait);
        assert_eq!(effects, vec![EffectAst::SpendEnergy(NORMAL_SPEED)]);
        assert_eq!(world.player_energy, 0);
    }
}
