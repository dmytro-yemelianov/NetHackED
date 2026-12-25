//! The getobj callbacks of the item commands, as [`Fit`], and each
//! command's [`ItemQuery`].
//!
//! Polymorphed forms (C `canwearobj`, `is_edible` for metallivores) are left
//! out.

use nethacked_arena::{ItemId, ItemRecord};
use nethacked_core::ac::ArmorSlot;
use nethacked_data::{item_skill, ItemDef, ItemKindId as K, Prop, WornMask};
use nethacked_sim::question::GetobjOk;
use nethacked_sim::SimulationWorld;
use nethacked_types::ItemClass as C;

use crate::getobj::{carried_ids, Fit, ItemQuery};

/// `hands` is the C callback's answer for `-` (`obj_ok(NULL)`). Gold is
/// excluded; [`with_gold`] changes that.
const fn query(
    verb: &'static str,
    fit: fn(&SimulationWorld, usize) -> Fit,
    prompt_always: bool,
    hands: Fit,
) -> ItemQuery<'static> {
    ItemQuery {
        verb,
        fit,
        gold: Fit::Exclude,
        prompt_always,
        hands,
        allow_count: false,
    }
}

/// C `GETOBJ_ALLOWCNT`: a count may come with the letter.
const fn counted(q: ItemQuery<'static>) -> ItemQuery<'static> {
    ItemQuery {
        allow_count: true,
        ..q
    }
}

/// What the C callback says of gold.
const fn with_gold(gold: Fit, q: ItemQuery<'static>) -> ItemQuery<'static> {
    ItemQuery { gold, ..q }
}

pub(crate) const DROP: ItemQuery = with_gold(
    Fit::Suggest,
    counted(query("drop", any_obj_ok, true, Fit::Exclude)),
);
pub(crate) const WIELD: ItemQuery = counted(query("wield", wield_ok, true, Fit::Suggest));
pub(crate) const WEAR: ItemQuery = query("wear", wear_ok, false, Fit::Exclude);
pub(crate) const PUT_ON: ItemQuery = query("put on", puton_ok, false, Fit::Exclude);
pub(crate) const TAKE_OFF: ItemQuery = with_gold(
    Fit::Inaccess,
    query("take off", takeoff_ok, false, Fit::Exclude),
);
pub(crate) const REMOVE: ItemQuery = with_gold(
    Fit::Inaccess,
    query("remove", remove_ok, false, Fit::Exclude),
);
pub(crate) const DRINK: ItemQuery = query("drink", drink_ok, false, Fit::Exclude);
pub(crate) const READ: ItemQuery =
    with_gold(Fit::Downplay, query("read", read_ok, true, Fit::Exclude));
pub(crate) const EAT: ItemQuery = query("eat", eat_ok, false, Fit::Exclude);
/// `EAT` of who lives on metal.
const EAT_GOLD: ItemQuery = with_gold(Fit::Suggest, EAT);
pub(crate) const APPLY: ItemQuery = with_gold(
    Fit::Downplay,
    query("use or apply", apply_ok, false, Fit::Exclude),
);
pub(crate) const RUB: ItemQuery = query("rub", rub_ok, false, Fit::Exclude);
pub(crate) const INVOKE: ItemQuery = query("invoke", invoke_ok, false, Fit::Exclude);
pub(crate) const OFFER: ItemQuery = query("sacrifice", offer_ok, false, Fit::Exclude);
/// C `ready_ok(NULL)` downplays `-` with nothing quivered; the quiver
/// command suggests it otherwise.
/// C `doquiver_core(verb)`'s getobj: `-` is suggested while something is
/// quivered.
pub(crate) const fn ready_query(verb: &'static str, quivered: bool) -> ItemQuery<'static> {
    let hands = if quivered {
        Fit::Suggest
    } else {
        Fit::Downplay
    };
    with_gold(Fit::Suggest, counted(query(verb, ready_ok, true, hands)))
}
pub(crate) const THROW: ItemQuery = with_gold(
    Fit::Suggest,
    counted(query("throw", throw_ok, true, Fit::Exclude)),
);
/// C `doorganize`'s getobj; with misplaced gold (`check_invent_gold`) the
/// second, which takes gold.
pub(crate) const ADJUST: ItemQuery = counted(query("adjust", any_obj_ok, true, Fit::Exclude));
pub(crate) const ADJUST_GOLD: ItemQuery = with_gold(
    Fit::Suggest,
    counted(query("adjust", any_obj_ok, true, Fit::Exclude)),
);
/// The object `docallcmd` names, and the one whose type it calls.
pub(crate) const NAME: ItemQuery = query("name", name_ok, true, Fit::Exclude);
pub(crate) const CALL: ItemQuery = query("call", call_ok, false, Fit::Exclude);
pub(crate) const STYLUS: ItemQuery = with_gold(
    Fit::Downplay,
    query("write with", stylus_ok, true, Fit::Suggest),
);

/// C `P_BOW`..`P_CROSSBOW`, the launcher skills.
const LAUNCHER_SKILLS: [&str; 3] = ["bow", "sling", "crossbow"];
/// C `is_graystone`.
const GRAYSTONES: [K; 4] = [K::LUCKSTONE, K::LOADSTONE, K::FLINT, K::TOUCHSTONE];

/// A carried item with its id and ruleset entry.
struct Obj<'w> {
    id: ItemId,
    item: &'w ItemRecord,
    def: Option<&'w ItemDef>,
}

fn obj(w: &SimulationWorld, index: usize) -> Option<Obj<'_>> {
    let id = *carried_ids(w).get(index)?;
    let item = w.arena.items.get(id)?;
    let def = w.ruleset.item(&item.name);
    Some(Obj { id, item, def })
}

/// C `obj->otyp` of an item.
pub(crate) fn otyp(w: &SimulationWorld, id: ItemId) -> Option<K> {
    let item = w.arena.items.get(id)?;
    w.ruleset.item(&item.name)?.id
}

impl Obj<'_> {
    fn kind(&self) -> Option<K> {
        self.def.and_then(|d| d.id)
    }

    fn is(&self, kinds: &[K]) -> bool {
        self.kind().is_some_and(|k| kinds.contains(&k))
    }

    fn skill(&self) -> Option<(&'static str, bool)> {
        self.kind().and_then(item_skill)
    }

    /// Weapon or tool of one of these (positive) skills.
    fn uses_skill(&self, skills: &[&str]) -> bool {
        matches!(self.item.class, C::Weapon | C::Tool)
            && matches!(self.skill(), Some((s, false)) if skills.contains(&s))
    }

    /// C `is_ammo`.
    fn is_ammo(&self) -> bool {
        matches!(self.item.class, C::Weapon | C::Gem)
            && matches!(self.skill(), Some((s, true)) if LAUNCHER_SKILLS.contains(&s))
    }

    /// C `is_launcher`.
    fn is_launcher(&self) -> bool {
        self.item.class == C::Weapon && self.uses_skill(&LAUNCHER_SKILLS)
    }
}

/// C `pair_of(obj)`: lenses, gloves and boots.
pub(crate) fn pair_of(w: &SimulationWorld, id: ItemId) -> bool {
    let def = w.arena.items.get(id).and_then(|i| w.ruleset.item(&i.name));
    let slot = def.and_then(|d| d.armor.as_ref()).map(|a| a.slot);
    otyp(w, id) == Some(K::LENSES) || matches!(slot, Some(ArmorSlot::Gloves | ArmorSlot::Boots))
}

/// Worn as armor or an accessory (C `W_ARMOR | W_ACCESSORY`).
pub(crate) fn is_worn(w: &SimulationWorld, id: ItemId) -> bool {
    let mask = WornMask(WornMask::W_ARMOR.0 | WornMask::W_ACCESSORY.0);
    w.owornmask(id).intersects(mask)
}

/// C `do_wear.c count_worn_stuff`: the worn armor pieces (cloak, suit and
/// shirt count as the outermost one) and the worn accessories.
pub(crate) fn worn_stuff(w: &SimulationWorld) -> (Vec<ItemId>, Vec<ItemId>) {
    use ArmorSlot::*;
    let outer = [Cloak, Suit, Shirt].into_iter().find_map(|s| w.worn_in(s));
    let armor = [Helmet, Shield, Gloves, Boots]
        .into_iter()
        .filter_map(|s| w.worn_in(s));
    let accessories = [
        WornMask::W_RINGL,
        WornMask::W_RINGR,
        WornMask::W_AMUL,
        WornMask::W_TOOL,
    ];
    let accessories = accessories.into_iter().filter_map(|m| w.worn().slot(m));
    (armor.chain(outer).collect(), accessories.collect())
}

// C: invent.c any_obj_ok, adjust_ok, adjust_gold_ok
fn any_obj_ok(_: &SimulationWorld, _: usize) -> Fit {
    Fit::Suggest
}

// C: wield.c wield_ok
fn wield_ok(w: &SimulationWorld, index: usize) -> Fit {
    let Some(o) = obj(w, index) else {
        return Fit::Exclude;
    };
    match o.item.class {
        C::Weapon => Fit::Suggest,
        C::Tool if o.skill().is_some() => Fit::Suggest, // is_weptool
        _ => Fit::Downplay,
    }
}

// C: wield.c ready_ok
fn ready_ok(w: &SimulationWorld, index: usize) -> Fit {
    let Some(o) = obj(w, index) else {
        return Fit::Exclude;
    };
    let twoweap_swap = w.uswapwep() == Some(o.id) && w.worn().twoweap();
    if w.uwep() == Some(o.id) || twoweap_swap {
        return if o.item.quantity == 1 {
            Fit::Downplay
        } else {
            Fit::Suggest
        };
    }
    if o.is_ammo() {
        let fits = ammo_and_launcher(w, o.id, w.uwep()) || ammo_and_launcher(w, o.id, w.uswapwep());
        return if fits { Fit::Suggest } else { Fit::Downplay };
    }
    match o.item.class {
        _ if o.is_launcher() => Fit::Downplay,
        C::Weapon => Fit::Suggest,
        _ => Fit::Downplay,
    }
}

/// C `ammo_and_launcher(ammo, launcher)`: the launcher's skill is the
/// ammunition's.
pub(crate) fn ammo_and_launcher(w: &SimulationWorld, ammo: ItemId, l: Option<ItemId>) -> bool {
    let skill = |id: ItemId| otyp(w, id).and_then(item_skill);
    let launcher = l.filter(|l| w.arena.items.get(*l).is_some_and(|i| i.class == C::Weapon));
    let is_ammo = w
        .arena
        .items
        .get(ammo)
        .is_some_and(|i| matches!(i.class, C::Weapon | C::Gem))
        && skill(ammo).is_some_and(|(s, neg)| neg && LAUNCHER_SKILLS.contains(&s));
    let pair = (skill(ammo), launcher.and_then(skill));
    is_ammo && matches!(pair, (Some((a, true)), Some((l, false))) if a == l)
}

/// Whether `id` is gold (C `oclass == COIN_CLASS`).
pub(crate) fn is_coin(w: &SimulationWorld, id: ItemId) -> bool {
    w.arena.items.get(id).is_some_and(|i| i.class == C::Coin)
}

/// Not modelled: Mjollnir (M7).
// C: dothrow.c throw_ok
fn throw_ok(w: &SimulationWorld, index: usize) -> Fit {
    let Some(o) = obj(w, index) else {
        return Fit::Exclude;
    };
    // not a candidate if known to be stuck
    if o.item.obj.bknown && w.welded(Some(o.id)) {
        return Fit::Downplay;
    }
    let wielded = w.uwep() == Some(o.id);
    if (wielded && o.is(&[K::AKLYS])) || o.is(&[K::BOOMERANG]) {
        return Fit::Suggest;
    }
    let twoweap_swap = w.uswapwep() == Some(o.id) && w.worn().twoweap();
    if o.item.quantity == 1 && (wielded || twoweap_swap) {
        return Fit::Downplay;
    }
    let uslinging =
        w.uwep().and_then(|u| otyp(w, u)).and_then(item_skill) == Some(("sling", false));
    match o.item.class {
        C::Weapon if !uslinging => Fit::Suggest,
        C::Gem if uslinging => Fit::Suggest,
        // not modelled: a boulder for a throws_rocks form (M7)
        _ => Fit::Downplay,
    }
}

// C: do_wear.c equip_ok
fn equip_ok(w: &SimulationWorld, index: usize, removing: bool, accessory: bool) -> Fit {
    let Some(o) = obj(w, index) else {
        return Fit::Exclude;
    };
    if removing != is_worn(w, o.id) {
        return Fit::Inaccess;
    }
    let armor = o.item.class == C::Armor;
    let extra = o.is(&[K::MEAT_RING, K::BLINDFOLD, K::TOWEL, K::LENSES]);
    if !(armor || matches!(o.item.class, C::Ring | C::Amulet) || extra) {
        return Fit::Exclude;
    }
    if accessory == armor {
        return Fit::Downplay;
    }
    if armor && !removing && !canwearobj(w, &o) {
        return Fit::Downplay;
    }
    if removing && w.is_inaccessible(o.id, false) {
        return Fit::Inaccess;
    }
    Fit::Suggest
}

/// C `canwearobj(otmp, &mask, FALSE)`: whether the armor's slot is free
/// for it. Not modelled: the forms that cannot wear armor (M7), a trap
/// holding the feet, which the engine's own refusal names (`u.utrap`, M8).
// C: do_wear.c canwearobj
fn canwearobj(w: &SimulationWorld, o: &Obj<'_>) -> bool {
    use ArmorSlot::*;
    let Some(slot) = o.def.and_then(|d| d.armor.as_ref()).map(|a| a.slot) else {
        return false;
    };
    let worn = |s| w.worn_in(s).is_some();
    let uwep = w.uwep();
    let two_handed = uwep.is_some() && w.bimanual(uwep);
    if w.welded(uwep) && two_handed && matches!(slot, Suit | Shirt) {
        return false;
    }
    let glib = w.uprop(Prop::Glib).intrinsic != 0;
    match slot {
        Helmet => !worn(Helmet),
        Shield => !worn(Shield) && !two_handed && !w.worn().twoweap(),
        Boots => !worn(Boots),
        Gloves => !worn(Gloves) && !w.welded(uwep) && !glib,
        Shirt => !worn(Suit) && !worn(Cloak) && !worn(Shirt),
        Cloak => !worn(Cloak),
        Suit => !worn(Cloak) && !worn(Suit),
    }
}

// C: do_wear.c puton_ok
fn puton_ok(w: &SimulationWorld, index: usize) -> Fit {
    equip_ok(w, index, false, true)
}

// C: do_wear.c remove_ok
fn remove_ok(w: &SimulationWorld, index: usize) -> Fit {
    equip_ok(w, index, true, true)
}

// C: do_wear.c wear_ok
fn wear_ok(w: &SimulationWorld, index: usize) -> Fit {
    equip_ok(w, index, false, false)
}

// C: do_wear.c takeoff_ok
fn takeoff_ok(w: &SimulationWorld, index: usize) -> Fit {
    equip_ok(w, index, true, false)
}

/// Suggest items of `classes`, `other` for the rest.
fn by_class(w: &SimulationWorld, index: usize, classes: &[C], other: Fit) -> Fit {
    match obj(w, index) {
        Some(o) if classes.contains(&o.item.class) => Fit::Suggest,
        Some(_) => other,
        None => Fit::Exclude,
    }
}

// C: potion.c drink_ok
fn drink_ok(w: &SimulationWorld, index: usize) -> Fit {
    by_class(w, index, &[C::Potion], Fit::Exclude)
}

// C: read.c read_ok
fn read_ok(w: &SimulationWorld, index: usize) -> Fit {
    by_class(w, index, &[C::Scroll, C::Spellbook], Fit::Downplay)
}

// C: artifact.c invoke_ok
fn invoke_ok(w: &SimulationWorld, index: usize) -> Fit {
    let id = crate::getobj::carried_ids(w).get(index).copied();
    crate::question::fit_of(id.map(|id| w.invoke_ok(id)))
}

// C: eat.c eat_ok
pub(crate) fn eat_ok(w: &SimulationWorld, index: usize) -> Fit {
    let id = crate::getobj::carried_ids(w).get(index).copied();
    crate::question::fit_of(id.map(|id| w.eat_ok(id)))
}

/// The query of `e` for what she is now.
// C: eat.c eat_ok
pub(crate) fn eat_query(w: &SimulationWorld) -> &'static ItemQuery<'static> {
    match w.eats_gold() {
        true => &EAT_GOLD,
        false => &EAT,
    }
}

// C: apply.c apply_ok
fn apply_ok(w: &SimulationWorld, index: usize) -> Fit {
    let Some(o) = obj(w, index) else {
        return Fit::Exclude;
    };
    let tool_like = o.uses_skill(&["pick_axe", "axe", "polearms", "lance"])
        || o.is(&[K::BULLWHIP, K::ART_SNICKERSNEE]);
    let dknown = o.item.obj.dknown;
    let name_known = |kind: Option<K>| kind.is_some_and(|k| w.oc_name_known(k));
    match o.item.class {
        C::Tool | C::Wand | C::Spellbook => Fit::Suggest,
        C::Weapon if tool_like => Fit::Suggest,
        // an unknown potion may be applied, but is not suggested
        C::Potion if !dknown || !name_known(o.kind()) => Fit::Downplay,
        _ if o.is(&[K::POT_OIL, K::CREAM_PIE, K::EUCALYPTUS_LEAF]) => Fit::Suggest,
        _ if o.is(&[K::LUMP_OF_ROYAL_JELLY]) => Fit::Suggest,
        _ if o.is(&[K::BANANA]) && w.hallucination() => Fit::Downplay,
        // a gray stone, unless the hero knows that it is no touchstone
        _ if o.is(&GRAYSTONES) => {
            let known = name_known(Some(K::TOUCHSTONE)) || name_known(o.kind());
            match dknown && !o.is(&[K::TOUCHSTONE]) && known {
                true => Fit::ExcludeSelectable,
                false => Fit::Suggest,
            }
        }
        _ => Fit::ExcludeSelectable,
    }
}

// C: apply.c rub_ok
fn rub_ok(w: &SimulationWorld, index: usize) -> Fit {
    let Some(o) = obj(w, index) else {
        return Fit::Exclude;
    };
    let lamp = o.is(&[K::OIL_LAMP, K::MAGIC_LAMP, K::BRASS_LANTERN]);
    if lamp || o.is(&GRAYSTONES) || o.is(&[K::LUMP_OF_ROYAL_JELLY]) {
        Fit::Suggest
    } else {
        Fit::Exclude
    }
}

// C: eat.c offer_ok
fn offer_ok(w: &SimulationWorld, index: usize) -> Fit {
    let Some(o) = obj(w, index) else {
        return Fit::Exclude;
    };
    let amulet = o.item.class == C::Amulet;
    if !amulet && o.item.class != C::Food {
        return Fit::Exclude;
    }
    let corpse = o.item.corpse_species.is_some() || o.is(&[K::CORPSE]);
    if !corpse && !o.is(&[K::AMULET_OF_YENDOR, K::FAKE_AMULET_OF_YENDOR]) {
        return Fit::ExcludeSelectable;
    }
    // C Is_astralevel: corpses are downplayed there, amulets everywhere else
    if (w.u_uz() == w.dungeon.topology.astral_level) != amulet {
        return Fit::Downplay;
    }
    Fit::Suggest
}

// C: do_name.c name_ok
fn name_ok(w: &SimulationWorld, index: usize) -> Fit {
    let Some(o) = obj(w, index) else {
        return Fit::Exclude;
    };
    let artifact = o.item.artifact_id.is_some();
    match !o.item.obj.dknown || artifact || o.is(&[K::SPE_NOVEL]) {
        true => Fit::Downplay,
        false => Fit::Suggest,
    }
}

/// A type with a name stays likely when it is discovered, until a space
/// takes the name away.
// C: do_name.c call_ok
fn call_ok(w: &SimulationWorld, index: usize) -> Fit {
    let o = obj(w, index);
    let idx = o.as_ref().and_then(|o| w.obj_idx(o.id));
    let (Some(o), Some(idx)) = (o, idx.filter(|idx| w.objtyp_is_callable(*idx))) else {
        return Fit::Exclude;
    };
    let known = w.oc_name_known_at(idx) && w.oc_uname_at(idx).is_none();
    match !o.item.obj.dknown || known {
        true => Fit::Downplay,
        false => Fit::Suggest,
    }
}

// C: engrave.c stylus_ok
fn stylus_ok(w: &SimulationWorld, index: usize) -> Fit {
    match w.stylus_ok(carried_ids(w).get(index).copied()) {
        GetobjOk::Suggest => Fit::Suggest,
        _ => Fit::Downplay,
    }
}
