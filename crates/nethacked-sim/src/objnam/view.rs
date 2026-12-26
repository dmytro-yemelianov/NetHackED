//! The plain view of an object, its type and the hero (N1): what C's naming
//! functions read, collected for `nethacked_i18n::objnam` to render.

use nethacked_arena::{ItemId, ItemRecord};
use nethacked_core::ac::ArmorSlot;
use nethacked_data::{
    artifacts::canonical_artifact_id, item_skill_id, objclass, pmname, ItemDef, ItemKindId as K,
    Material, MonGender, MonsterDef, MonsterSpeciesId as Pm, ObjIdx, Prop, RoleId,
};
use nethacked_i18n::objnam::{Bound, Damageable, MonView, ObjKind, ObjView, TypeView};
use nethacked_types::{
    ItemClass, Skill, CORPSTAT_FEMALE, CORPSTAT_GENDER, CORPSTAT_HISTORIC, CORPSTAT_MALE,
    CORPSTAT_RANDOM,
};

use crate::actions::equipment::resolve_item_def;
use crate::o_init::japanese_item_name;
use crate::object_timers::{ObjectTimerKind, ObjectTimerTarget};
use crate::weapon::is_weptool;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// The object as `xname` names it when the hero looks at it: `dknown`
    /// holds unless the hero is blind or hallucinates (C `observe_object`).
    /// Nothing is stored; `xname_observe` does that.
    // C: objnam.c xname_flags (observe_object, then obj_is_pname)
    pub fn obj_view(&self, id: ItemId) -> ObjView {
        let mut view = self.obj_view_unobserved(id);
        view.dknown |= self.observes();
        view.identified = !self.not_fully_identified_at(id, view.dknown);
        if view.typ.class == ItemClass::Armor {
            view.armor_simple = self.armor_name(id, view.dknown);
        }
        view
    }

    /// C `obj_is_pname(obj)`: an artifact with a name that the hero knows
    /// fully (or the game is over) is called by that name.
    // C: objnam.c obj_is_pname
    pub fn obj_is_pname(&self, id: ItemId) -> bool {
        nethacked_i18n::objnam::obj_is_pname(&self.obj_view_unobserved(id))
    }

    /// The object with the knowledge it has now (C's `gd.distantname`: the
    /// hero names it from a distance and observes nothing).
    pub fn obj_view_unobserved(&self, id: ItemId) -> ObjView {
        let Some(item) = self.arena.items.get(id) else {
            return ObjView::plain("", 1);
        };
        ObjView {
            armor_simple: match item.class {
                ItemClass::Armor => self.armor_name(id, item.obj.dknown),
                _ => "armor",
            },
            worn: self.slot_phrase(id),
            bound: match () {
                _ if self.worn.uball == Some(id) => Some(Bound::Ball),
                _ if self.worn.uchain == Some(id) => Some(Bound::Chain),
                _ => None,
            },
            slippery: self.slippery_gloves(id),
            shine: self.shine_of(id),
            // C count_contents(obj, FALSE, FALSE, TRUE, FALSE)
            contents: self.arena.items_in_container(id).len() as u32,
            identified: !self.not_fully_identified(id),
            unpaid: self.unpaid_quote(id),
            partly_used: self.partly_used(id),
            leashed_to: self.leashed_to(id),
            ..self.record_view(item)
        }
    }

    /// `doname`'s " (attached to %s)": the living monster on this leash.
    // C: part of `doname_base` (objnam.c)
    fn leashed_to(&self, id: ItemId) -> Option<String> {
        use nethacked_i18n::monnam::noit_mon_nam;
        let leashmon = self
            .leash_in_use(id)
            .then(|| self.arena.items[id].obj.leashmon)?;
        let pet = self.find_mid(leashmon, crate::corpse_revival::revive::FM_FMON)?;
        Some(noit_mon_nam(&self.monster_view(pet), self.locale))
    }

    /// `doname`'s "partly used": a lit candle's fuel is measured by its timer.
    // C: part of `doname_base` (objnam.c)
    fn partly_used(&self, id: ItemId) -> bool {
        let obj = &self.arena.items[id].obj;
        let mut turns_left = obj.age;
        if obj.lamplit {
            let target = ObjectTimerTarget::Active(id);
            let due = self.peek_timer(ObjectTimerKind::BurnObject, target);
            turns_left += due as i64 - self.scheduler.turn as i64;
        }
        self.burnt_down(self.otyp(id), turns_left)
    }

    /// `quan` coins of the purse, which the engine keeps as a number.
    pub(crate) fn gold_view(&self, quan: u32) -> ObjView {
        ObjView {
            typ: self.type_view(K::GOLD_PIECE.obj_index()),
            quan,
            ..ObjView::default()
        }
    }

    /// The view of a record that may be in no pile: an object the hero has
    /// used up. Its slot, its contents and whether it is identified are not
    /// in it.
    pub(crate) fn record_view(&self, item: &ItemRecord) -> ObjView {
        let def = self.base_def(item);
        let typ = self.item_type_view(item, def);
        let otyp = def.and_then(|d| d.id);
        let o = &item.obj;
        let skill = otyp.and_then(item_skill_id);
        ObjView {
            monster: self.mon_view(item, typ.kind),
            quan: item.quantity,
            spe: i32::from(item.enchantment),
            wizard: self.wizard(),
            buc: item.buc,
            known: o.known,
            dknown: o.dknown,
            bknown: o.bknown,
            rknown: o.rknown,
            cknown: o.cknown,
            lknown: o.lknown,
            tknown: item.trap_known,
            oname: self.oname_of(item),
            artifact: item.artifact_id.is_some(),
            poisoned: item.poisoned && self.is_poisonable(item, skill),
            diluted: o.odiluted,
            historic: typ.kind == ObjKind::Statue && self.sees_historic(item),
            owt: item.weight,
            oc_weight: def.map_or(item.weight, |d| d.weight),
            damageable: self.damageable(item.class, otyp),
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
            partly_used: self.burnt_down(otyp, o.age),
            lit: o.lamplit,
            identified: false,
            gameover: self.game_end().is_some(),
            o_id: o.o_id,
            written: self.written_at_the_end(item),
            ubirthday: self.ubirthday(),
            override_id: false,
            cleric: self.role_is(nethacked_data::RoleId::Priest),
            samurai: self.role_is(RoleId::Samurai),
            typ,
            ..ObjView::default()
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

    fn item_type_view(&self, item: &ItemRecord, def: Option<&ItemDef>) -> TypeView {
        // a corpse the engine keeps by name only
        let corpse = item.is_corpse().then(|| self.ruleset.item_by_id(K::CORPSE));
        let idx = corpse.flatten().or(def).and_then(|d| self.obj_index_of(d));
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
        let kind = idx.kind();
        let def = self.def_at(idx);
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
            japanese: kind.and_then(|k| japanese_item_name(k.obj_index())),
            name_known: self.oc_name_known_at(idx),
            uses_known: c.is_some_and(|c| c.uses_known),
            unique: c.map_or(def.is_some_and(|d| d.unique), |c| c.unique),
            magic: c.map_or(def.is_some_and(|d| d.oc_magic), |c| c.magic),
            charged: c.is_some_and(|c| c.charged),
            mineral: self.oc_material_at(idx) == Material::Mineral,
        }
    }

    /// The definition of the type at `idx`; none for C's unnamed objects.
    pub(crate) fn def_at(&self, idx: ObjIdx) -> Option<&ItemDef> {
        match idx.kind() {
            Some(kind) => self.ruleset.item_by_id(kind),
            None => self.pack_item(idx),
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
    pub(crate) fn oname_of(&self, item: &ItemRecord) -> Option<String> {
        if item.obj.oname.is_some() {
            return item.obj.oname.clone();
        }
        let id = item.artifact_id.as_deref()?;
        let kind = self.ruleset.artifacts.iter().find(|a| a.id == id)?.item;
        Some(self.ruleset.item_by_id(kind)?.name.clone())
    }

    /// C `obj_pmname(obj)` of the object `id`; empty for one of no monster.
    // C: do_name.c obj_pmname
    pub(crate) fn obj_pmname_of(&self, id: ItemId) -> String {
        let item = &self.arena.items[id];
        let kind = self
            .otyp(id)
            .and_then(single_kind)
            .unwrap_or(ObjKind::Corpse);
        self.mon_view(item, kind).map_or(String::new(), |m| m.name)
    }

    /// What the names of corpses, statues, figurines, tins and eggs read of
    /// the monster. A monster of a rule pack has its one name.
    fn mon_view(&self, item: &ItemRecord, kind: ObjKind) -> Option<MonView> {
        let of = |m: usize| &self.ruleset.monsters[m];
        let m = self
            .corpsenm_of(item)
            .map(of)
            .or_else(|| self.corpse_def(item))?;
        Some(MonView {
            knows_egg: m
                .id
                .is_some_and(|id| self.mvflags(id) & crate::mvitals::MV_KNOWS_EGG != 0),
            name: match m.id {
                Some(id) => obj_pmname(kind, item.enchantment, id).to_string(),
                None => m.name.clone(),
            },
            pname: nethacked_data::mondata::type_is_pname(m),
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
    pub(crate) fn is_poisonable(&self, item: &ItemRecord, skill: Option<(Skill, bool)>) -> bool {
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
    /// `is_rottable` of an object: `add_erosion_words` says no word of an
    /// object none of them damages (its `is_damageable`).
    /// A pack's item has no material: nothing damages it.
    // C: mkobj.c is_flammable
    // C: mkobj.c is_rottable
    // C: objclass.h is_rustprone
    // C: objclass.h is_crackable
    // C: objclass.h is_corrodeable
    // C: objnam.c add_erosion_words
    pub(crate) fn damageable(&self, class: ItemClass, otyp: Option<K>) -> Damageable {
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
            crackable: omat == M::Glass && class == ItemClass::Armor,
        }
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
    if nethacked_data::mondata::type_is_pname(m) {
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
