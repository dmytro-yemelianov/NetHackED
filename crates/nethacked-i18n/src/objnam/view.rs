//! `ObjView`: everything `xname_flags` and `doname_base` read (N1). Plain
//! data: the simulation collects it (`SimulationWorld::obj_view`), and the
//! functions of this module render it in either language.

use nethacked_types::{Buc, ItemClass};

use super::worn::{Bound, WornPhrase};

/// The objects C's naming code tests by number or by group (`otyp`,
/// `oc_armcat`, obj.h's `Is_*`). No object is in two of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ObjKind {
    /// No test of the naming code holds.
    #[default]
    Plain,
    /// No C type: a pack item or a bare name, which is shown whole.
    Whole,
    AmuletOfYendor,
    FakeAmuletOfYendor,
    Lenses,
    Towel,
    Figurine,
    /// `GRAY_DRAGON_SCALES` .. `YELLOW_DRAGON_SCALES`.
    DragonScales,
    /// `ARM_BOOTS`.
    Boots,
    /// `ARM_GLOVES`.
    Gloves,
    /// `ELVEN_SHIELD` .. `ORCISH_SHIELD`.
    RacialShield,
    ShieldOfReflection,
    SlimeMold,
    /// C `globby`.
    Glob,
    Tin,
    Egg,
    Corpse,
    MeatRing,
    Statue,
    Water,
    Oil,
    Mail,
    Novel,
    BookOfTheDead,
    /// C's macro `GemStone`: " stone" follows the name.
    GemStone,
    Aklys,
    Crysknife,
    /// `Is_box`: a large box or a chest.
    Box,
    /// Any other `Is_container` but a bag of tricks.
    Container,
    BagOfTricks,
    HornOfPlenty,
    Leash,
    Candelabrum,
    /// An oil lamp, a magic lamp or a brass lantern.
    Lamp,
    Candle,
    WoodenHarp,
    MagicHarp,
    TShirt,
    HawaiianShirt,
    AlchemySmock,
    CandyBar,
}

/// What the naming functions read of `objects[otyp]` in this game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeView {
    /// C `oc_class`.
    pub class: ItemClass,
    pub kind: ObjKind,
    /// C `OBJ_NAME`: "healing", "long sword"; the whole name of
    /// [`ObjKind::Whole`]. `None` for C's objects without a name.
    pub actual: Option<String>,
    /// C `OBJ_DESCR`: the look of this game.
    pub descr: Option<String>,
    /// C `oc_uname`: the name the hero gave the type.
    pub uname: Option<String>,
    /// C `Japanese_item_name`, for a Samurai.
    pub japanese: Option<&'static str>,
    /// C `oc_name_known`.
    pub name_known: bool,
    /// C `oc_uses_known`.
    pub uses_known: bool,
    /// C `oc_unique`.
    pub unique: bool,
    /// C `oc_magic`.
    pub magic: bool,
    /// C `oc_charged`.
    pub charged: bool,
    /// `oc_material == MINERAL`: a "stone", else a "gem".
    pub mineral: bool,
}

/// The monster of a corpse, statue, figurine, tin or egg (C `corpsenm`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonView {
    /// C `obj_pmname` and `pmnames[NEUTRAL]`.
    pub name: String,
    /// C `type_is_pname`.
    pub pname: bool,
    /// C `the_unique_pm`.
    pub unique: bool,
    /// C `vegetarian`.
    pub vegetarian: bool,
    /// C `mvflags & MV_KNOWS_EGG`: she tells its eggs.
    pub knows_egg: bool,
    /// C `nonrotting_corpse`: a tin of it is never rotten.
    pub nonrotting: bool,
}

/// What can damage an object (objclass.h `is_rustprone` ..).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Damageable {
    pub rustprone: bool,
    pub corrodeable: bool,
    pub flammable: bool,
    pub rottable: bool,
    pub crackable: bool,
}

impl Damageable {
    /// C `is_damageable`: something can damage it.
    pub fn any(self) -> bool {
        self.first() || self.second()
    }

    /// C `is_flammable || is_rustprone || is_crackable`: what `oeroded` counts.
    pub fn first(self) -> bool {
        self.flammable || self.rustprone || self.crackable
    }

    /// C `is_rottable || is_corrodeable`: what `oeroded2` counts.
    pub fn second(self) -> bool {
        self.rottable || self.corrodeable
    }
}

/// An object as the hero sees it: its type, its state and what the hero
/// knows of it. The knowledge bits are those C has after `xname_flags`
/// observed the object.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjView {
    /// C `noit_mon_nam` of the pet a leash is tied to (`leashmon`).
    pub leashed_to: Option<String>,
    pub typ: TypeView,
    /// C `quan`.
    pub quan: u32,
    /// C `spe`.
    pub spe: i32,
    /// C `wizard`: the debug mode counts a towel's wetness.
    pub wizard: bool,
    pub buc: Buc,
    /// C `known`, `dknown`, `bknown`, `rknown`, `cknown`, `lknown`, `tknown`.
    pub known: bool,
    pub dknown: bool,
    pub bknown: bool,
    pub rknown: bool,
    pub cknown: bool,
    pub lknown: bool,
    pub tknown: bool,
    /// C `not_fully_identified`, negated.
    pub identified: bool,
    /// C `ONAME`: the object's own name, also an artifact's.
    pub oname: Option<String>,
    /// C `oartifact`.
    pub artifact: bool,
    pub monster: Option<MonView>,
    /// C `armor_simple_name`.
    pub armor_simple: &'static str,
    /// C `is_poisonable(obj) && obj->opoisoned`.
    pub poisoned: bool,
    /// C `odiluted`.
    pub diluted: bool,
    /// A historic statue, as an Archeologist sees it.
    pub historic: bool,
    /// C `owt`.
    pub owt: u32,
    /// C `oc_weight`.
    pub oc_weight: u32,
    pub damageable: Damageable,
    /// C `is_weptool`: named as a weapon by `doname_base`.
    pub weptool: bool,
    /// C `oeroded`, `oeroded2`, `oerodeproof`.
    pub oeroded: u8,
    pub oeroded2: u8,
    pub erodeproof: bool,
    pub greased: bool,
    /// C `oeaten`, not 0.
    pub eaten: bool,
    /// C `iflags.partly_eaten_hack`: `xname` names a glob "partly eaten".
    pub partly_eaten_hack: bool,
    /// C `obroken`, `olocked`, `otrapped`.
    pub broken: bool,
    pub locked: bool,
    pub trapped: bool,
    /// C `recharged`.
    pub recharged: u8,
    /// A candle that has burned for a while (objnam.c:1449-1472).
    pub partly_used: bool,
    /// C `lamplit`.
    // not modelled: lamps and candles that burn (M7); no object is lit
    pub lit: bool,
    /// The slot the object fills.
    pub worn: WornPhrase,
    /// The hero's own ball (`W_BALL`), or her chain (`W_CHAIN`).
    pub bound: Option<Bound>,
    /// C `obj == uarmg && Glib`: the gloves of slippery fingers.
    pub slippery: bool,
    /// How a wielded or worn artifact shines, unless she is blind.
    pub shine: Option<Shine>,
    /// How many stacks a container or statue holds (C `count_contents`).
    pub contents: u32,
    /// C `program_state.gameover`: the disclosure shows more.
    pub gameover: bool,
    /// C `o_id`, the object's number; 0 for one without it.
    pub o_id: u32,
    /// C `tshirt_text` or `apron_text` of it with the letters its erosion
    /// took (`erode_obj_text`); empty before the end of the game.
    pub written: String,
    /// C `ubirthday`, which a Hawaiian shirt's motif depends on.
    pub ubirthday: u32,
    /// C `iflags.override_ID`: the `^I` menu and `stage` show everything.
    pub override_id: bool,
    /// C `Role_if(PM_CLERIC)`.
    pub cleric: bool,
    /// C `Role_if(PM_SAMURAI)`.
    pub samurai: bool,
    /// C `shk_owns` or `mon_owns` for `shk_your`: "Izchak's" (or "the") for
    /// a shop's object, "the goblin's" for a monster's; `None` for neither.
    pub owner: Option<String>,
    /// C `is_unpaid(obj)` of `doname_base` (objnam.c:1654): whether the
    /// object itself is unpaid (else its contents are), and its
    /// `unpaid_cost(obj, COST_CONTENTS)` with its `currency()` word (which
    /// the caller draws); `None` when nothing in it is.
    pub unpaid: Option<(bool, i64, String)>,
}

/// What `doname` adds to "(weapon in right hand)" of an artifact that shines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shine {
    /// It warns of monsters: C `glow_strength` and its colour's name.
    Warns(usize, String),
    /// C `artifact_light` that is lit.
    Lit(crate::ArtiLight),
}

impl Default for TypeView {
    /// A known type without special rules: a weapon named "".
    fn default() -> Self {
        Self {
            class: ItemClass::Weapon,
            kind: ObjKind::Whole,
            actual: Some(String::new()),
            descr: None,
            uname: None,
            japanese: None,
            name_known: true,
            uses_known: false,
            unique: false,
            magic: false,
            charged: false,
            mineral: false,
        }
    }
}

impl Default for ObjView {
    /// One staged object: every knowledge bit set, no state.
    fn default() -> Self {
        Self {
            leashed_to: None,
            typ: TypeView::default(),
            quan: 1,
            spe: 0,
            wizard: false,
            buc: Buc::Uncursed,
            known: true,
            dknown: true,
            bknown: true,
            rknown: true,
            cknown: true,
            lknown: true,
            tknown: false,
            identified: true,
            oname: None,
            artifact: false,
            monster: None,
            armor_simple: "armor",
            poisoned: false,
            diluted: false,
            historic: false,
            owt: 0,
            oc_weight: 0,
            damageable: Damageable::default(),
            weptool: false,
            oeroded: 0,
            oeroded2: 0,
            erodeproof: false,
            greased: false,
            eaten: false,
            partly_eaten_hack: false,
            broken: false,
            locked: false,
            trapped: false,
            recharged: 0,
            partly_used: false,
            lit: false,
            worn: WornPhrase::None,
            bound: None,
            slippery: false,
            shine: None,
            contents: 0,
            gameover: false,
            o_id: 0,
            written: String::new(),
            ubirthday: 0,
            override_id: false,
            cleric: false,
            samurai: false,
            owner: None,
            unpaid: None,
        }
    }
}

impl ObjView {
    /// `quan` of a named object with every flag at its staged default: a
    /// weapon whose name is shown as it is.
    pub fn plain(name: &str, quan: u32) -> Self {
        let mut view = Self {
            quan,
            ..Self::default()
        };
        view.typ.actual = Some(name.to_string());
        view
    }

    /// The object as if it filled the slot of `worn`: C prints some lines
    /// before it sets the slot.
    pub fn worn_as(&self, worn: WornPhrase) -> Self {
        Self {
            worn,
            ..self.clone()
        }
    }

    /// C `oc_name_known` or `iflags.override_ID`.
    pub fn nn(&self) -> bool {
        self.typ.name_known || self.override_id
    }

    /// C `known` as `xname_flags` reads it: cleared for a unique object
    /// whose type was forgotten (objnam.c:625).
    pub fn is_known(&self) -> bool {
        let t = &self.typ;
        let forgotten = !t.name_known && t.uses_known && t.unique;
        self.override_id || (self.known && !forgotten)
    }

    /// C `dknown` or `iflags.override_ID`.
    pub fn is_dknown(&self) -> bool {
        self.dknown || self.override_id
    }

    /// C `bknown` or `iflags.override_ID`; a Cleric always knows it
    /// (objnam.c:629).
    pub fn is_bknown(&self) -> bool {
        self.bknown || self.override_id || self.cleric
    }

    /// The same view of one of the stack (C `CXN_SINGULAR`).
    pub fn singular(&self) -> Self {
        Self {
            quan: 1,
            ..self.clone()
        }
    }
}
