//! Wishing (zap.c `makewish`, objnam.c `readobjnam`; cards Q1, Q2).
//!
//! [`SimulationWorld::parse_wish_text`] is C `readobjnam` up to its label
//! `typfnd`: what the player asked for, before any object is made.
//!
//! [`SimulationWorld::parse_wish_text`]: crate::SimulationWorld::parse_wish_text

use nethacked_data::{MonGender, MonsterSpeciesId, ObjIdx};
use nethacked_types::ItemClass;

mod lookup;
mod make;
pub(crate) mod names;
mod parse;
mod prefix;
mod state;
pub(crate) mod text;

pub use make::Wished;
pub(crate) use prefix::SPE_LIM;
pub(crate) use state::WT_IRON_BALL_INCR;
pub(crate) use text::mungspaces;
pub use text::Buf;

/// What a wish's text came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Parsed {
    /// "nothing": the player declines the wish (C `no_wish`).
    Nothing,
    /// An object of the type `typ` (C's label `typfnd`).
    Type(WishData),
    /// A random object of the class `oclass` (C's label `any`).
    Any(WishData),
    /// `cnt` gold pieces, whose prefixes C ignores.
    Gold(WishData),
    /// Nothing in the game fits (C's null object).
    NoMatch,
}

/// C `TIN_UNDEFINED`, `TIN_EMPTY`, `TIN_SPINACH` (objnam.c:3929).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TinContents {
    #[default]
    Undefined,
    /// "empty", for a tin or a container.
    Empty,
    Spinach,
}

/// C `struct _readobjnam_data` (objnam.c:13): what the wish says, field by
/// field. C's `p`, `tmp`, `tinv` and `otmp` are locals here. C's pointers into
/// the text are offsets into `text`, `None` for a null one.
// C: objnam.c readobjnam_init
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WishData {
    /// The line C works in, and behind it C's `globbuf`.
    pub text: Buf,
    /// The text not read yet.
    pub bp: usize,
    pub origbp: usize,
    /// Class; `None` for C's 0, not known.
    pub oclass: Option<ItemClass>,
    /// " called ...": the type's user-given name.
    pub un: Option<usize>,
    /// " labeled ...", or the description to look for.
    pub dn: Option<usize>,
    /// The real name to look for.
    pub actualn: Option<usize>,
    /// " named ...": the object's own name; [`WishData::named`] reads it.
    pub name: Option<usize>,
    pub cnt: i32,
    /// The enchantment or the charges, without its sign.
    pub spe: i32,
    /// 1 or -1 when the wish gives `spe`, else 0.
    pub spesgn: i32,
    /// The type; `None` for C's 0.
    pub typ: Option<ObjIdx>,
    /// 1 after "very", 2 after "thoroughly", for the erosion that follows.
    pub very: i32,
    /// How often a wand was recharged, at most 7.
    pub rechrg: i32,
    pub blessed: bool,
    pub uncursed: bool,
    pub iscursed: bool,
    pub ispoisoned: bool,
    pub isgreased: bool,
    /// Rusty, burnt or cracked: 1 to 3.
    pub eroded: i32,
    /// Corroded or rotted: 1 to 3.
    pub eroded2: i32,
    pub erodeproof: bool,
    pub locked: bool,
    pub unlocked: bool,
    pub broken: bool,
    /// The real Amulet, which only debug mode gives.
    pub real: bool,
    pub fake: bool,
    pub halfeaten: bool,
    /// The monster of a corpse, a statue, dragon scales, ...
    pub mntmp: Option<MonsterSpeciesId>,
    pub contents: TinContents,
    pub islit: bool,
    pub unlabeled: bool,
    pub ishistoric: bool,
    pub isdiluted: bool,
    /// 1 trapped (only in debug mode), 2 untrapped, 0 not said.
    pub trapped: i32,
    pub doorless: bool,
    pub open: bool,
    pub closed: bool,
    pub looted: bool,
    /// An index of `tintxts[]`; `None` for C's `RANDOM_TIN`.
    pub tvariety: Option<i8>,
    /// The monster's gender; `None` for C's -1, not specified.
    pub mgend: Option<MonGender>,
    /// A towel's, 0 to 5.
    pub wetness: i32,
    /// A glob's: 0 not said, 1 small to 4 very large.
    pub gsize: i32,
    /// The number of a slime mold's fruit.
    pub ftype: i8,
    pub zombify: bool,
    /// C `fruitbuf`: the whole line, unchanged.
    pub fruitbuf: Vec<u8>,
}

/// C `svc.context.current_fruit`. Not modelled: named fruits (M8).
const CURRENT_FRUIT: i8 = 1;

impl WishData {
    /// C `readobjnam_init(bp, d)`, with `mungspaces(bp)` and the copy in
    /// `fruitbuf` that follow it.
    // C: objnam.c readobjnam_init
    fn new(line: &str) -> Self {
        let text = Buf::new(line);
        Self {
            fruitbuf: text.at(0).to_vec(),
            text,
            ftype: CURRENT_FRUIT,
            ..Self::default()
        }
    }

    /// The C string `d->bp`.
    fn bp(&self) -> &[u8] {
        self.text.at(self.bp)
    }

    /// The name the player gives the object, as typed (C `oname` cuts it).
    pub fn named(&self) -> Option<String> {
        let name = self.text.at(self.name?);
        Some(String::from_utf8_lossy(name).into_owned())
    }
}
