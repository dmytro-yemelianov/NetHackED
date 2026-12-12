//! The plain view of an object, its type and the hero (N1): what C's naming
//! functions read, collected for `nethacked_i18n::objnam` to render.

use nethacked_arena::{CorpseSpecies, ItemId, ItemRecord};
use nethacked_core::ac::ArmorSlot;
use nethacked_data::object_tables::JAPANESE_ITEMS;
use nethacked_data::{
    artifacts::canonical_artifact_id, item_skill_id, objclass, pmname, ItemDef, ItemKindId as K,
    Material, MonGender, MonsterDef, MonsterSpeciesId as Pm, ObjIdx, Prop, RoleId,
};
use nethacked_i18n::objnam::{Damageable, MonView, ObjKind, ObjView, TypeView};
use nethacked_types::{ItemClass, Skill};

use crate::actions::equipment::resolve_item_def;
use crate::weapon::is_weptool;
use crate::world::SimulationWorld;

/// C `CORPSTAT_GENDER` (hack.h:1190), the gender in the `spe` of a corpse,
/// statue or figurine: one of the values below, `CORPSTAT_NEUTER` (3) or
/// `CORPSTAT_RANDOM`.
const CORPSTAT_GENDER: i8 = 0x03;
/// C `CORPSTAT_RANDOM` (hack.h:1197): no gender was set.
const CORPSTAT_RANDOM: i8 = 0;
/// C `CORPSTAT_FEMALE` (hack.h:1198).
const CORPSTAT_FEMALE: i8 = 1;
/// C `CORPSTAT_MALE` (hack.h:1199).
const CORPSTAT_MALE: i8 = 2;
/// C `CORPSTAT_HISTORIC` (hack.h:1191), a bit of a statue's `spe`.
const CORPSTAT_HISTORIC: i8 = 0x04;

impl SimulationWorld {
    /// The object as `xname` names it when the hero looks at it: `dknown`
    /// holds unless the hero is blind or hallucinates (C `observe_object`).
    /// Nothing is stored; `xname_observe` does that.
    pub fn obj_view(&self, id: ItemId) -> ObjView {
        let mut view = self.obj_view_unobserved(id);
        view.dknown |= self.observes();
        if view.typ.class == ItemClass::Armor {
            view.armor_simple = self.armor_name(id, view.dknown);
        }
        view
    }

    /// The object with the knowledge it has now (C's `gd.distantname`: the
    /// hero names it from a distance and observes nothing).
    pub fn obj_view_unobserved(&self, id: ItemId) -> ObjView {
        let Some(item) = self.arena.items.get(id) else {
            return ObjView::plain("", 1);
        };
        let def = self.base_def(item);
        let typ = self.item_type_view(item, def);
        let otyp = def.and_then(|d| d.id);
        let o = &item.obj;
        let skill = otyp.and_then(item_skill_id);
        ObjView {
            monster: self.mon_view(item, typ.kind),
            armor_simple: match item.class {
                ItemClass::Armor => self.armor_name(id, item.obj.dknown),
                _ => "armor",
            },
            quan: item.quantity,
            spe: i32::from(item.enchantment),
            buc: item.buc,
            known: o.known,
            dknown: o.dknown,
            bknown: o.bknown,
            rknown: o.rknown,
            cknown: o.cknown,
            lknown: o.lknown,
            tknown: item.trap_known,
            oname: self.oname(item),
            artifact: item.artifact_id.is_some(),
            poisoned: item.poisoned && self.is_poisonable(item, skill),
            diluted: o.odiluted,
            historic: typ.kind == ObjKind::Statue && self.sees_historic(item),
            owt: item.weight,
            oc_weight: def.map_or(item.weight, |d| d.weight),
            damageable: self.damageable(item, otyp),
            weptool: is_weptool(item.class, skill),
            oeroded: item.erosion,
            oeroded2: o.oeroded2,
            erodeproof: item.proofed,
            greased: o.greased,
            eaten: o.oeaten != 0,
            broken: o.obroken,
            locked: item.locked,
            trapped: item.trapped,
            recharged: item.recharged,
            // not modelled: candles that burn down (obj->age) and lit
            // lamps (M7)
            partly_used: false,
            lit: false,
            worn: self.slot_phrase(id),
            slippery: self.slippery_gloves(id),
            // C count_contents(obj, FALSE, FALSE, TRUE, FALSE)
            contents: self.arena.items_in_container(id).len() as u32,
            identified: !self.view_not_identified(item, &typ, otyp),
            gameover: self.game_end().is_some(),
            o_id: o.o_id,
            override_id: false,
            cleric: false,
            samurai: false,
            typ,
        }
    }

    /// "historic", which only an Archeologist sees (objnam.c:805).
    fn sees_historic(&self, statue: &ItemRecord) -> bool {
        let archeologist = self.role_id == Some(RoleId::Archaeologist);
        archeologist && statue.enchantment & CORPSTAT_HISTORIC != 0
    }

    /// C `obj == uarmg && Glib` (objnam.c:1402).
    fn slippery_gloves(&self, id: ItemId) -> bool {
        self.worn_in(ArmorSlot::Gloves) == Some(id) && self.uprop(Prop::Glib).intrinsic != 0
    }

    /// Whether naming an object observes it (C `xname_flags`, objnam.c:627,
    /// and `observe_object`, o_init.c:447).
    pub(crate) fn observes(&self) -> bool {
        !self.blind() && !self.hallucination()
    }

    /// The type of an object: an artifact has its base object's.
    fn base_def(&self, item: &ItemRecord) -> Option<&ItemDef> {
        let def = resolve_item_def(item, &self.ruleset)?;
        match def.id {
            Some(id) if canonical_artifact_id(id).is_some() => {
                self.ruleset.item_by_id(id.obj_index().kind()?)
            }
            _ => Some(def),
        }
    }

    /// C `objects[obj->otyp]` of an object, as the naming functions read it.
    pub(crate) fn obj_type_view(&self, id: ItemId) -> TypeView {
        match self.arena.items.get(id) {
            Some(item) => self.item_type_view(item, self.base_def(item)),
            None => TypeView::default(),
        }
    }

    fn item_type_view(&self, item: &ItemRecord, def: Option<&ItemDef>) -> TypeView {
        // a corpse the engine keeps by name only
        let corpse = item.is_corpse().then(|| self.ruleset.item_by_id(K::CORPSE));
        let idx = corpse
            .flatten()
            .or(def)
            .and_then(|d| self.obj_index_of(d))
            // a pack item the game did not start with has no class row
            .filter(|idx| idx.index() < self.objects.len());
        if let Some(idx) = idx {
            return self.type_view(idx);
        }
        TypeView {
            class: item.class,
            actual: Some(item.name.clone()),
            ..TypeView::default()
        }
    }

    /// C `objects[otyp]` at C index `idx`, as the naming functions read it.
    pub fn type_view(&self, idx: ObjIdx) -> TypeView {
        let row = self.objects.row(idx);
        let kind = (idx.index() < ObjIdx::COUNT).then(|| idx.kind()).flatten();
        let def = match kind {
            Some(kind) => self.ruleset.item_by_id(kind),
            None => self.pack_item(idx),
        };
        let (actual, whole) = match def {
            Some(def) => obj_name(def),
            None => (None, false),
        };
        let c = (idx.index() < ObjIdx::COUNT).then(|| objclass(idx));
        TypeView {
            class: row.class,
            kind: if whole {
                ObjKind::Whole
            } else {
                self.obj_kind(kind, def)
            },
            actual,
            descr: self.oc_descr_at(idx).map(str::to_string),
            uname: self.oc_uname_at(idx).map(str::to_string),
            japanese: kind.and_then(japanese_item_name),
            name_known: self.oc_name_known_at(idx),
            uses_known: c.is_some_and(|c| c.uses_known),
            unique: c.map_or(def.is_some_and(|d| d.unique), |c| c.unique),
            magic: c.map_or(def.is_some_and(|d| d.oc_magic), |c| c.magic),
            charged: c.is_some_and(|c| c.charged),
            mineral: self.oc_material_at(idx) == Material::Mineral,
        }
    }

    /// The definition of a pack item by its row (after C's objects).
    fn pack_item(&self, idx: ObjIdx) -> Option<&ItemDef> {
        let pos = idx.index().checked_sub(ObjIdx::COUNT)?;
        self.ruleset
            .items
            .iter()
            .filter(|d| d.id.is_none())
            .nth(pos)
    }

    /// Which of the naming code's tests the type passes.
    fn obj_kind(&self, otyp: Option<K>, def: Option<&ItemDef>) -> ObjKind {
        if let Some(kind) = otyp.and_then(single_kind) {
            return kind;
        }
        match def.and_then(|d| d.armor.as_ref()).map(|a| a.slot) {
            Some(ArmorSlot::Boots) => return ObjKind::Boots,
            Some(ArmorSlot::Gloves) => return ObjKind::Gloves,
            _ => {}
        }
        match otyp {
            Some(k) if self.gem_stone(k) => ObjKind::GemStone,
            Some(k) if (K::LARGE_BOX..=K::BAG_OF_TRICKS).contains(&k) => ObjKind::Container,
            _ => ObjKind::Plain,
        }
    }

    /// C's macro `GemStone(typ)` (objnam.c:98).
    // C: objnam.c GemStone
    fn gem_stone(&self, k: K) -> bool {
        let precious = matches!(
            k,
            K::DILITHIUM_CRYSTAL
                | K::RUBY
                | K::DIAMOND
                | K::SAPPHIRE
                | K::BLACK_OPAL
                | K::EMERALD
                | K::OPAL
        );
        k == K::FLINT || (self.oc_material(k) == Material::Gemstone && !precious)
    }

    /// C `ONAME(obj)`: the object's name; an artifact's is its own.
    fn oname(&self, item: &ItemRecord) -> Option<String> {
        if item.obj.oname.is_some() {
            return item.obj.oname.clone();
        }
        let id = item.artifact_id.as_deref()?;
        let kind = self.ruleset.artifacts.iter().find(|a| a.id == id)?.item;
        Some(self.ruleset.item_by_id(kind)?.name.clone())
    }

    /// C `obj->corpsenm`: a corpse's species, or that of an egg, tin, statue
    /// or figurine.
    pub(crate) fn corpsenm(&self, item: &ItemRecord) -> Option<&MonsterDef> {
        match item.obj.corpsenm.as_ref() {
            Some(CorpseSpecies::Vanilla(c)) => self.ruleset.monster_by_id(Pm::from_c_name(c)?),
            Some(CorpseSpecies::Custom(name)) => self.ruleset.monster(name),
            Some(CorpseSpecies::Unspecified) => None,
            None => self.corpse_def(item),
        }
    }

    /// What the names of corpses, statues, figurines, tins and eggs read of
    /// the monster. A monster of a rule pack has its one name.
    fn mon_view(&self, item: &ItemRecord, kind: ObjKind) -> Option<MonView> {
        let m = self.corpsenm(item)?;
        Some(MonView {
            name: match m.id {
                Some(id) => obj_pmname(kind, item.enchantment, id).to_string(),
                None => m.name.clone(),
            },
            pname: m.has_flag("pname"),
            unique: the_unique_pm(m),
            vegetarian: vegetarian(m),
            nonrotting: matches!(
                m.id,
                Some(
                    Pm::LIZARD
                        | Pm::LICHEN
                        | Pm::ACID_BLOB
                        | Pm::DEATH
                        | Pm::PESTILENCE
                        | Pm::FAMINE
                )
            ),
        })
    }

    /// C `is_poisonable(otmp)` (obj.h:264): ammunition and missiles up to the
    /// shuriken, and a permanently poisoned artifact.
    // C: obj.h is_poisonable
    fn is_poisonable(&self, item: &ItemRecord, skill: Option<(Skill, bool)>) -> bool {
        let thrown =
            matches!(skill, Some((s, true)) if (Skill::Bow..=Skill::Shuriken).contains(&s));
        let id = item.artifact_id.as_deref();
        let permapoisoned = || {
            let artifacts = &self.ruleset.artifacts;
            artifacts
                .iter()
                .any(|a| Some(a.id.as_str()) == id && a.permanent_poison)
        };
        (item.class == ItemClass::Weapon && thrown) || (id.is_some() && permapoisoned())
    }

    /// C `is_rustprone`, `is_crackable`, `is_corrodeable`, `is_flammable` and
    /// `is_rottable` of an object.
    // C: objclass.h is_damageable, mkobj.c is_flammable, is_rottable
    fn damageable(&self, item: &ItemRecord, otyp: Option<K>) -> Damageable {
        use Material as M;
        let Some(otyp) = otyp else {
            return Damageable::default();
        };
        let omat = self.oc_material(otyp);
        let organic = omat <= M::Wood && omat != M::Liquid;
        let fire_res = self
            .ruleset
            .item_by_id(otyp)
            .is_some_and(|d| d.oprop == Some(Prop::FireRes));
        let fireproof = matches!(otyp, K::TALLOW_CANDLE | K::WAX_CANDLE | K::WAN_FIRE) || fire_res;
        Damageable {
            rustprone: omat == M::Iron,
            corrodeable: matches!(omat, M::Copper | M::Iron),
            flammable: !fireproof && (organic || omat == M::Plastic),
            rottable: organic || omat == M::DragonHide,
            crackable: omat == M::Glass && item.class == ItemClass::Armor,
        }
    }

    /// Whether something of the object is not known yet, for an artifact's
    /// name (C `not_fully_identified`; the `ident` lane ports it for the
    /// identify menu, and gate 1 leaves one copy).
    // C: objnam.c not_fully_identified
    fn view_not_identified(&self, item: &ItemRecord, typ: &TypeView, otyp: Option<K>) -> bool {
        let o = &item.obj;
        if item.class == ItemClass::Coin {
            return false;
        }
        let mail = otyp == Some(K::SCR_MAIL);
        if !o.known || !o.dknown || (!o.bknown && !mail) || !typ.name_known {
            return true;
        }
        let holds = matches!(
            typ.kind,
            ObjKind::Box | ObjKind::Container | ObjKind::BagOfTricks | ObjKind::Statue
        );
        if (!o.cknown && holds) || (!o.lknown && typ.kind == ObjKind::Box) {
            return true;
        }
        // not modelled: undiscovered_artifact, the list of artifacts (M7)
        let weptool = is_weptool(item.class, otyp.and_then(item_skill_id));
        let erodes = weptool
            || matches!(
                item.class,
                ItemClass::Armor | ItemClass::Weapon | ItemClass::Ball
            );
        !o.rknown && erodes && self.damageable(item, otyp).any()
    }
}

/// C `OBJ_NAME`: the engine's name without the class word C's naming puts
/// before it, and whether the name does not follow that pattern.
fn obj_name(def: &ItemDef) -> (Option<String>, bool) {
    let word = match def.class {
        ItemClass::Potion => "potion of ",
        ItemClass::Scroll => "scroll of ",
        ItemClass::Wand => "wand of ",
        ItemClass::Ring => "ring of ",
        ItemClass::Spellbook => "spellbook of ",
        _ => "",
    };
    let bare = matches!(def.id, Some(K::SPE_NOVEL | K::SPE_BOOK_OF_THE_DEAD));
    match def.name.strip_prefix(word) {
        Some(name) => (Some(name.to_string()), false),
        None => (Some(def.name.clone()), !bare),
    }
}

/// C `Japanese_item_name(i, NULL)`.
// C: objnam.c Japanese_item_name
fn japanese_item_name(k: K) -> Option<&'static str> {
    JAPANESE_ITEMS
        .iter()
        .find(|(item, _)| *item == k)
        .map(|(_, name)| *name)
}

/// The kinds that C's naming code tests by number.
fn single_kind(k: K) -> Option<ObjKind> {
    Some(match k {
        K::AMULET_OF_YENDOR => ObjKind::AmuletOfYendor,
        K::FAKE_AMULET_OF_YENDOR => ObjKind::FakeAmuletOfYendor,
        K::LENSES => ObjKind::Lenses,
        K::TOWEL => ObjKind::Towel,
        K::FIGURINE => ObjKind::Figurine,
        K::SHIELD_OF_REFLECTION => ObjKind::ShieldOfReflection,
        K::SLIME_MOLD => ObjKind::SlimeMold,
        K::TIN => ObjKind::Tin,
        K::EGG => ObjKind::Egg,
        K::CORPSE => ObjKind::Corpse,
        K::MEAT_RING => ObjKind::MeatRing,
        K::STATUE => ObjKind::Statue,
        K::POT_WATER => ObjKind::Water,
        K::POT_OIL => ObjKind::Oil,
        K::SCR_MAIL => ObjKind::Mail,
        K::SPE_NOVEL => ObjKind::Novel,
        K::SPE_BOOK_OF_THE_DEAD => ObjKind::BookOfTheDead,
        K::AKLYS => ObjKind::Aklys,
        K::CRYSKNIFE => ObjKind::Crysknife,
        K::LARGE_BOX | K::CHEST => ObjKind::Box,
        K::BAG_OF_TRICKS => ObjKind::BagOfTricks,
        K::HORN_OF_PLENTY => ObjKind::HornOfPlenty,
        K::LEASH => ObjKind::Leash,
        K::CANDELABRUM_OF_INVOCATION => ObjKind::Candelabrum,
        K::OIL_LAMP | K::MAGIC_LAMP | K::BRASS_LANTERN => ObjKind::Lamp,
        K::TALLOW_CANDLE | K::WAX_CANDLE => ObjKind::Candle,
        K::WOODEN_HARP => ObjKind::WoodenHarp,
        K::MAGIC_HARP => ObjKind::MagicHarp,
        K::T_SHIRT => ObjKind::TShirt,
        K::HAWAIIAN_SHIRT => ObjKind::HawaiianShirt,
        K::ALCHEMY_SMOCK => ObjKind::AlchemySmock,
        K::CANDY_BAR => ObjKind::CandyBar,
        K::GLOB_OF_GRAY_OOZE
        | K::GLOB_OF_BROWN_PUDDING
        | K::GLOB_OF_GREEN_SLIME
        | K::GLOB_OF_BLACK_PUDDING => ObjKind::Glob,
        _ if (K::GRAY_DRAGON_SCALES..=K::YELLOW_DRAGON_SCALES).contains(&k) => {
            ObjKind::DragonScales
        }
        _ if (K::ELVEN_SHIELD..=K::ORCISH_SHIELD).contains(&k) => ObjKind::RacialShield,
        _ => return None,
    })
}

/// C `obj_pmname(obj)` of a corpse, statue or figurine: the species by the
/// gender in its `spe`; a tin or an egg has `pmnames[NEUTRAL]` (eat.c:1454,
/// objnam.c:1531).
// C: do_name.c obj_pmname
fn obj_pmname(kind: ObjKind, spe: i8, mndx: Pm) -> &'static str {
    if !matches!(kind, ObjKind::Corpse | ObjKind::Statue | ObjKind::Figurine) {
        return pmname(mndx, MonGender::Neutral);
    }
    let cgend = spe & CORPSTAT_GENDER;
    let mgend = match cgend {
        CORPSTAT_MALE => MonGender::Male,
        CORPSTAT_FEMALE => MonGender::Female,
        _ => MonGender::Neutral,
    };
    match mndx {
        // not "aligned cleric", unless it was made neuter
        Pm::ALIGNED_CLERIC if cgend == CORPSTAT_RANDOM => pmname(Pm::CLERIC, mgend),
        _ => pmname(mndx, mgend),
    }
}

/// C `the_unique_pm(ptr)`: "the Oracle", but not "the Medusa".
// C: objnam.c the_unique_pm
pub(crate) fn the_unique_pm(m: &MonsterDef) -> bool {
    if m.has_flag("pname") {
        return false;
    }
    match m.id {
        // unique only as "of <deity>", which the caller handles
        Some(Pm::HIGH_CLERIC | Pm::LONG_WORM_TAIL) => false,
        Some(Pm::WIZARD_OF_YENDOR) => true,
        _ => m.gen_flags.iter().any(|f| f == "uniq"),
    }
}

/// C `vegetarian(ptr)`, with `vegan` and `noncorporeal` (mondata.h:232).
// C: mondata.h vegetarian
fn vegetarian(m: &MonsterDef) -> bool {
    match m.glyph {
        'b' | 'j' | 'F' | 'v' | 'y' | ' ' => true,
        'E' => m.id != Some(Pm::STALKER),
        '\'' => !matches!(m.id, Some(Pm::FLESH_GOLEM | Pm::LEATHER_GOLEM)),
        'P' => m.id != Some(Pm::BLACK_PUDDING),
        _ => false,
    }
}
