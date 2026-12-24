//! What C's `struct you` says of how far the hero sees and what holds her.

use nethacked_arena::ActorId;
use nethacked_types::Direction;
use serde::{Deserialize, Serialize};

/// C `enum utraptypes` (you.h:345): what kind of trap holds the hero.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum UTrapType {
    #[default]
    None,
    BearTrap,
    Pit,
    Web,
    Lava,
    InFloor,
    BuriedBall,
}

/// C `u.uevent` (you.h:242): what the hero has done, as far as the engine reads it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UEvent {
    /// C `u.uevent.udemigod`: she carried the Amulet out of the Valley of the Dead and a god has taken notice.
    pub udemigod: bool,
    /// C `u.uevent.invoked`: she did the invocation ritual.
    pub invoked: bool,
    /// C `u.uevent.uheard_tune`: 1 she knows of the passtune, 2 she heard
    /// it, 3 the bridge is gone.
    pub uheard_tune: u8,
    /// C `u.uevent.uopened_dbridge`: she opened the drawbridge.
    pub uopened_dbridge: bool,
    /// C `u.uevent.uvibrated`: she stepped on the vibrating square.
    pub uvibrated: bool,
    /// C `u.uevent.ascended`: she has offered the Amulet.
    pub ascended: bool,
    /// C `u.uevent.uhand_of_elbereth`: crowned, and as which title (1-3).
    // C: you.h:51
    pub uhand_of_elbereth: u8,
}

/// C `struct you`'s words for the view and for who holds the hero. The
/// Eyes of the Overworld come with M7; until then theirs keeps its first
/// value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HeroPlight {
    /// C `u.utrap`: the turns the trap still holds her.
    pub utrap: u32,
    /// C `u.utraptype`.
    pub utraptype: UTrapType,
    /// C `u.nv_range`: how far she sees in the dark; nothing in C changes it.
    pub nv_range: i32,
    /// C `u.xray_range`: how far she sees through walls; -1 for not at all.
    pub xray_range: i32,
    /// C `u.uswallow`: [`HeroPlight::ustuck`] has engulfed her.
    pub uswallow: bool,
    /// C `u.ustuck`: who engulfed her, holds her or is held by her.
    pub ustuck: Option<ActorId>,
    /// C `u.uundetected`: she hides, in the form of a hider (M7).
    pub uundetected: bool,
    /// C `u.uinwater`: she is under water.
    #[serde(default)]
    pub uinwater: bool,
    /// C `iflags.save_uinwater`, `iflags.save_uswallow`: the two while magic
    /// shows her the map.
    pub save_uinwater: bool,
    pub save_uswallow: bool,
    /// C `u.uswldtim`: how long she has been swallowed (you.h:428).
    pub uswldtim: u32,
    /// C `u.ulycn`: the lycanthrope she became, a monster index (`NON_PM` is `None`).
    pub ulycn: Option<crate::mkobj::species::Mndx>,
    /// C `u.usick_type`: `SICK_VOMITABLE` (1) and `SICK_NONVOMITABLE` (2) (you.h:399).
    pub usick_type: u8,
    /// C `u.uhppeak`: the highest `uhpmax` so far (a new hero starts at 0 here, C at `uhpmax`).
    pub uhppeak: i32,
    /// C `u.uenpeak`: the highest `uenmax` so far.
    pub uenpeak: i32,
    /// C `u.udg_cnt`: the turns until a demigod is noticed (`intervene`).
    pub udg_cnt: u32,
    /// C `u.ucreamed`: the turns her face is covered with cream.
    pub ucreamed: u32,
    /// C `u.uevent`.
    pub uevent: UEvent,
    /// C `u.ux0`, `u.uy0`: her square before her last move (hack.c:2780,
    /// teleport.c:490, monmove.c:1651).
    // not modelled: set also by drop_ball (ball.c:929) and float_down
    // (trap.c:4077), the ball and chain (M7); savebones (bones.c:561), the
    // hero off the map while bones are saved (M7); move_into_trap (trap.c:5407),
    // #untrap (M7)
    pub ux0: i16,
    pub uy0: i16,
    /// C `u.dx`, `u.dy`, `u.dz`: her last direction.
    pub udx: i8,
    pub udy: i8,
    pub udz: i8,
}

/// A new hero (C u_init.c:1019).
impl Default for HeroPlight {
    fn default() -> Self {
        Self {
            utrap: 0,
            utraptype: UTrapType::None,
            nv_range: 1,
            xray_range: -1,
            uswallow: false,
            ustuck: None,
            uundetected: false,
            uinwater: false,
            save_uinwater: false,
            save_uswallow: false,
            uswldtim: 0,
            ulycn: None,
            usick_type: 0,
            uhppeak: 0,
            uenpeak: 0,
            udg_cnt: 0,
            ucreamed: 0,
            uevent: UEvent::default(),
            ux0: 0,
            uy0: 0,
            udx: 0,
            udy: 0,
            udz: 0,
        }
    }
}

impl HeroPlight {
    pub(crate) fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// C `u.ux0`, `u.uy0` as a square.
    pub(crate) fn u0(&self) -> nethacked_types::Coord {
        let at = |v: i16| v.max(0) as usize;
        nethacked_types::Coord::new_unchecked(at(self.ux0), at(self.uy0))
    }

    /// C `u.ux0 = u.ux, u.uy0 = u.uy`.
    pub(crate) fn set_u0(&mut self, here: nethacked_types::Coord) {
        (self.ux0, self.uy0) = (here.x as i16, here.y as i16);
    }

    /// C `u.dx = dx, u.dy = dy, u.dz = dz`.
    pub(crate) fn set_udir(&mut self, dx: i32, dy: i32, dz: i32) {
        (self.udx, self.udy, self.udz) = (dx as i8, dy as i8, dz as i8);
    }

    /// `u.dx`, `u.dy` and `u.dz` of the direction `dir`.
    pub(crate) fn face(&mut self, dir: Direction) {
        let (dx, dy) = dir.delta();
        let dz = match dir {
            Direction::Up => -1,
            Direction::Down => 1,
            _ => 0,
        };
        self.set_udir(dx as i32, dy as i32, dz);
    }

    /// C's `u.dx`, `u.dy` and `u.dz` as a direction; `None` is herself.
    pub(crate) fn udir(&self) -> Direction {
        let to = (isize::from(self.udx), isize::from(self.udy));
        match self.udz {
            _ if to != (0, 0) => (Direction::all_compass().into_iter())
                .find(|d| d.delta() == to)
                .unwrap_or(Direction::None),
            0 => Direction::None,
            1.. => Direction::Down,
            _ => Direction::Up,
        }
    }

    /// C `u.utrap && u.utraptype == TT_PIT`.
    pub(crate) fn in_pit(&self) -> bool {
        self.utrap > 0 && self.utraptype == UTrapType::Pit
    }
}
