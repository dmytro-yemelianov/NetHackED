//! The hero's rooms, C's `context` and the globals of `mklev.c`, `rect.c` and `hack.c` that the
//! shop, temple, vault and travel cards read (X1). Every default is C's value at the start of a
//! game, so a default is not written to a save.

use nethacked_arena::ActorId;
use nethacked_dungeon::room::MAXNROFROOMS;
use nethacked_types::{Coord, Tile, TrapType};
use serde::{Deserialize, Serialize};

/// C's `u.urooms` family (you.h:384-390), `u.uinvault` (you.h:490) and the travel goal
/// `u.tx`, `u.ty` (you.h:369). Each list holds `roomno + 3` values, 0 ending it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HeroRooms {
    /// `u.urooms`: the rooms the hero is in.
    pub urooms: [u8; 5],
    /// `u.urooms0`: the same, for the previous position.
    pub urooms0: [u8; 5],
    /// `u.uentered`: the rooms entered this turn.
    pub uentered: [u8; 5],
    /// `u.ushops`: the shops she is in.
    pub ushops: [u8; 5],
    /// `u.ushops0`: the shops she was in.
    pub ushops0: [u8; 5],
    /// `u.ushops_entered`: the shops entered this turn.
    pub ushops_entered: [u8; 5],
    /// `u.ushops_left`: the shops left this turn.
    pub ushops_left: [u8; 5],
    /// `empty_shops`, `u_entered_shop`'s static (shk.c:753): the shops she was in when she
    /// last found one deserted, which she is not told of again. A static: not saved.
    #[serde(skip)]
    pub empty_shops: [u8; 5],
    /// `pickmovetime`, `pick_pick`'s static (shk.c:923): the move in which a shopkeeper last
    /// saw her pick up a pick. A static: not saved.
    #[serde(skip)]
    pub pickmovetime: u64,
    /// `credit_snap`, `credit_report`'s static (shk.c:632): the credit, the debit and the loan
    /// before (`[0]`) and now (`[1]`). A static: not saved.
    #[serde(skip)]
    pub credit_snap: [[i64; 3]; 2],
    /// `ga.auto_credit` (decl.h): she takes credit for the rest of what she drops. Set and
    /// cleared inside one command: not saved.
    #[serde(skip)]
    pub auto_credit: bool,
    /// `gr.repo` (decl.h): the shopkeeper who takes a dead hero's things and where they go. Used
    /// at the end of a game: not saved.
    #[serde(skip)]
    pub repo: Option<(ActorId, Coord)>,
    /// `u.uinvault`: the moves spent in a vault.
    pub uinvault: i32,
    /// `u.tx`, `u.ty`: the destination of travel.
    pub tx: i16,
    pub ty: i16,
}

impl HeroRooms {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// C's `context` (context.h:146-167) as far as running and travel read it, and the other
/// globals of `hack.c` and `shk.c` the shops' cards share.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MoveContext {
    /// `context.run`: 0 `h`, 1 `H`, 2 `fh`, 3 `FH`, 4 to 7 `ff` and `FF`, 8 travel.
    pub run: u8,
    /// `context.travel`: find the way automatically to `u.tx`, `u.ty`.
    pub travel: bool,
    /// `context.travel1`: the first travel step.
    pub travel1: bool,
    /// `context.nopick`: do not pick up objects.
    pub nopick: bool,
    /// `context.mv`.
    pub mv: bool,
    /// `iflags.travelcc`: the travel cache, `(-1, -1)` when empty (the default is `(0, 0)`).
    pub travelcc: (i16, i16),
    /// `gt.travelmap`: the squares travel has marked, `None` until `findtravelpath` makes it.
    pub travelmap: Option<Vec<Vec<bool>>>,
    /// `domove_attempting` (decl.h:311).
    pub domove_attempting: i64,
    /// `gf.followmsg` (decl.h:390): the last time of the shopkeeper's follow message.
    pub followmsg: i64,
    /// `gv.vault_x`, `gv.vault_y` (decl.h:1003): where `mklev` put the vault.
    pub vault_x: i16,
    pub vault_y: i16,
    /// `gs.sell_response` and `gs.sell_how` (decl.h): what the hero answered to an offer.
    pub sell_response: i8,
    pub sell_how: i8,
    /// `iflags.suppress_price`: a price is not shown while it is set.
    pub suppress_price: i32,
    /// `iflags.in_lava_effects`, while `safe_teleds` takes her out of the lava.
    #[serde(skip)]
    pub in_lava_effects: bool,
    /// The statics of `spoteffects`, while it works on a square.
    #[serde(skip)]
    pub spot: Option<SpotGuard>,
    /// C's `u.umoved` where it is no step's own: she pulls at the lava that
    /// holds her (hack.c:1629) or falls into the trap she disarms
    /// (trap.c:5410); and of a step whose energy waits in a question it came
    /// to (a trap that asks where to go), until the answer pays that energy.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub umoved: bool,
}

/// C's statics of `spoteffects`, which keep it from the hero's square a second
/// time while it works on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpotGuard {
    /// `spotloc`.
    pub at: Coord,
    /// `spotterrain`.
    pub terrain: std::mem::Discriminant<Tile>,
    /// `spottrap` and `spottraptyp`, while the trap springs.
    pub trap: Option<TrapType>,
}

impl MoveContext {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// C's `NhRect` (rect.h:8): a free rectangle of the level.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NhRect {
    pub lx: i16,
    pub ly: i16,
    pub hx: i16,
    pub hy: i16,
}

/// The globals of level making: `gs.smeq` (decl.h:849), `gm.made_branch` (decl.h:616),
/// and rect.c's `rect`, `n_rects` and `rect_cnt` (rect.c:19-21).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MklevGlobals {
    /// `gs.smeq[MAXNROFROOMS + 1]`: which rooms are joined.
    pub smeq: Vec<i8>,
    /// `gm.made_branch`: used only during level creation.
    pub made_branch: bool,
    /// rect.c `rect`: the free rectangles; `n_rects` is its length.
    pub rect: Vec<NhRect>,
    /// rect.c `rect_cnt`.
    pub rect_cnt: i32,
}

impl Default for MklevGlobals {
    fn default() -> Self {
        Self {
            smeq: vec![0; MAXNROFROOMS + 1],
            made_branch: false,
            rect: Vec::new(),
            rect_cnt: 0,
        }
    }
}

impl MklevGlobals {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// rect.c `n_rects`.
    pub fn n_rects(&self) -> usize {
        self.rect.len()
    }
}
