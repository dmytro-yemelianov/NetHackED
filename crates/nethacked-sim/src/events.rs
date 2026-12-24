//! Observable game events emitted during simulation steps.

use nethacked_arena::{ActorId, ItemId};
use nethacked_dungeon::SeenObject;
use nethacked_types::{Coord, DoorState};
use serde::{Deserialize, Serialize};

/// The object of a flight, for the scene only. It holds the object's true kind, which the hero
/// may not know, so neither JSON nor `Debug` tells it: agents read the events of a step.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Flown(Option<Box<SeenObject>>);

impl Flown {
    pub fn new(object: SeenObject) -> Self {
        Flown(Some(Box::new(object)))
    }

    /// `None` in an event that was read back from JSON.
    pub fn seen(&self) -> Option<&SeenObject> {
        self.0.as_deref()
    }
}

impl std::fmt::Debug for Flown {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Flown")
    }
}

/// Structured observable game events emitted to the UI/presentation layer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum GameEvent {
    ActorMoved {
        actor: ActorId,
        from: Coord,
        to: Coord,
    },
    AttackLanded {
        attacker: ActorId,
        target: ActorId,
        damage: u32,
        lethal: bool,
    },
    AttackMissed {
        attacker: ActorId,
        target: ActorId,
    },
    BeamPropagated {
        path: Vec<Coord>,
    },
    /// C `dobuzz`'s `tmp_at(DISP_BEAM, ...)` to `tmp_at(DISP_END, 0)`: the
    /// squares a ray was seen in, in order, each with C's zap symbol
    /// `(beam << 2) | dir` (`zapdir_to_glyph` less `GLYPH_ZAP_OFF`): `beam`
    /// the kind of ray 0..7, `dir` 0 `|`, 1 `-`, 2 `\`, 3 `/`.
    RayDrawn {
        squares: Vec<(Coord, u8)>,
    },
    /// C `explode`'s `tmp_at(DISP_BEAM, ...)` to `tmp_at(DISP_END, 0)`
    /// (explode.c:388-438): the squares of a blast the hero sees, columns
    /// first as C draws them, each with its part of the blast, the offset of
    /// `explosion[i][j]` from `S_expl_tl` (0..9); `expltype` is C's
    /// `enum explosion_types`, which gives the colour.
    ExplosionDrawn {
        expltype: u8,
        squares: Vec<(Coord, u8)>,
    },
    /// C `tmp_at(DISP_FLASH, obj_to_glyph(obj))` (or `DISP_TETHER`) to
    /// `tmp_at(DISP_END, 0)`: an object in flight and the squares it was
    /// shown on, in order.
    FlightDrawn {
        #[serde(skip)]
        object: Flown,
        squares: Vec<Coord>,
    },
    /// The hero strikes at a next square (C `hitum`'s attack, or
    /// `domove_fight_empty`), before what it does there; `off` for the second
    /// weapon's or the second punch. C draws nothing for it.
    BlowSwung {
        at: Coord,
        off: bool,
    },
    /// A monster strikes at `at`, where it takes the hero to be, and she is
    /// not there (C `wildmiss`, or an engulfer that recoils); she sees it, as
    /// the line says. C draws nothing for it.
    BlowWide {
        attacker: ActorId,
        at: Coord,
    },
    /// The hero lost hit points by something other than a creature's blow,
    /// which `AttackLanded` tells: C `losehp`, or a blast's damage. She feels
    /// it as the status line shows it. C draws nothing for it.
    HeroHurt,
    /// The hero's kick is on its way to a next square (C `dokick`), before
    /// what it does there. C draws nothing for it.
    KickSwung {
        at: Coord,
    },
    /// The kick hurt the monster on `at` (C `kickdmg`), whose lines say it;
    /// `lethal` when it has no life left.
    KickLanded {
        at: Coord,
        lethal: bool,
    },
    DoorToggled {
        coord: Coord,
        new_state: DoorState,
    },
    ItemPickedUp {
        actor: ActorId,
        item: ItemId,
    },
    ItemDropped {
        actor: ActorId,
        item: ItemId,
    },
    ItemWielded {
        actor: ActorId,
        item: ItemId,
    },
    DressingStarted {
        item: ItemId,
        putting_on: bool,
    },
    DressingFinished {
        item: ItemId,
        putting_on: bool,
    },
    DressingInterrupted {
        item: ItemId,
        putting_on: bool,
    },
    ItemStolen {
        actor: ActorId,
        item: ItemId,
    },
    LevelChanged {
        from_depth: usize,
        to_depth: usize,
    },
    TurnAdvanced {
        turn: u64,
    },
    /// Internal timeout dispatch; gameplay callbacks are supplied separately.
    ObjectTimerExpired {
        timer: crate::object_timers::ObjectTimer,
    },
    EngravingAdded {
        coord: Coord,
        text: String,
    },
    EngravingDegraded {
        coord: Coord,
        remaining: Option<String>,
    },
    Victory,
    LogMessage {
        text: String,
    },
}
