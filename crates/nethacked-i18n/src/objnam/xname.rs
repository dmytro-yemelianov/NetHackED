//! C `xname_flags` (N1) and the type names, rendered from an [`ObjView`].
//! English follows objnam.c branch by branch; the Ukrainian of the same view
//! is in `xname_uk.rs`.

use nethacked_types::generated::grammar::TINTXTS;
use nethacked_types::{Buc, ItemClass, Locale};

use super::view::{MonView, ObjKind, ObjView, TypeView};
use super::xname_uk::{obj_typename_uk, xname_uk};
use crate::weapons::ordin;
use crate::{an, makeplural};

/// C `xname(obj)`: the object as the hero knows it, without article, count,
/// blessing or enchantment; plural for more than one.
// C: objnam.c xname
pub fn xname(o: &ObjView, locale: Locale) -> String {
    match locale {
        Locale::En => xname_flags(o),
        Locale::Uk => xname_uk(o),
    }
}

/// C `xname_flags(obj, cxn_flags)`; `CXN_SINGULAR` is [`ObjView::singular`].
/// Observing the object, the Cleric's `bknown` and the unique object's
/// cleared `known` are the view's.
// C: objnam.c xname_flags
fn xname_flags(o: &ObjView) -> String {
    let mut buf = String::new();
    // not modelled: find_artifact, an artifact seen for the first time (M7)
    if !obj_is_pname(o) {
        buf = class_name(o);
        if o.quan != 1 {
            buf = makeplural(&buf);
        }
        // not modelled: the shirt, apron and candy texts once the game is
        // over (M7)
        if o.oname.is_none() || !o.is_dknown() {
            return without_the(buf);
        }
        buf.push_str(" named ");
    }
    let oname = o.oname.as_deref().unwrap_or_default();
    match oname.strip_prefix("The ") {
        Some(rest) if o.artifact => buf.push_str(&format!("the {rest}")),
        _ => buf.push_str(oname),
    }
    without_the(buf)
}

/// C `mshot_xname(obj)`: "the 2nd arrow" within a volley (`shot`), else the
/// name.
// C: objnam.c mshot_xname
pub(crate) fn mshot_xname(o: &ObjView, shot: Option<u32>, locale: Locale) -> String {
    let name = xname(o, locale);
    match (shot, locale) {
        (Some(i), Locale::En) => format!("the {i}{} {name}", ordin(i)),
        (Some(i), Locale::Uk) => format!("{i}-й {name}"),
        (None, _) => name,
    }
}

/// The end of `xname_flags` (objnam.c:1011): a leading "the " goes.
fn without_the(buf: String) -> String {
    match buf.get(..4) {
        Some(the) if the.eq_ignore_ascii_case("the ") => buf[4..].to_string(),
        _ => buf,
    }
}

/// C `obj_is_pname(obj)`: an identified artifact is called by its name.
// C: objnam.c obj_is_pname
pub fn obj_is_pname(o: &ObjView) -> bool {
    // C's program_state.gameover: the disclosure identifies the pack first
    o.artifact && o.oname.is_some() && (o.override_id || o.identified)
}

/// C `the_unique_obj(obj)`: "the Amulet of Yendor", not "an".
// C: objnam.c the_unique_obj
pub fn the_unique_obj(o: &ObjView) -> bool {
    let known = o.is_known();
    if !o.is_dknown() {
        false
    } else if o.typ.kind == ObjKind::FakeAmuletOfYendor && !known {
        true // lie
    } else {
        o.typ.unique && (known || o.typ.kind == ObjKind::AmuletOfYendor)
    }
}

/// C `xcalled(buf, siz, pfx, sfx)`. Its truncation to C's buffer is not
/// needed: a type name is at most 63 characters.
// C: objnam.c xcalled
fn xcalled(pfx: &str, sfx: &str) -> String {
    format!("{pfx} called {sfx}")
}

/// C's fruits by index: the engine has no fruit option, so there is only the
/// default one, whatever the index.
// C: objnam.c fruit_from_indx
fn fruit_from_indx(_indx: i32) -> &'static str {
    // not modelled: svp.pl_fruit and the fruit list (M8)
    "slime mold"
}

/// C `fruitname(juice)`: the fruit, or its juice.
// C: objnam.c fruitname
pub fn fruitname(juice: bool) -> String {
    // not modelled: "slice of pizza", makesingular of a chosen fruit (M8)
    let juice = if juice { " juice" } else { "" };
    format!("{}{juice}", fruit_from_indx(0))
}

/// `actualn` and `dn` of `xname_flags` and `obj_typename`: the name, a
/// Samurai's where there is one, and the look.
pub(super) fn type_names(t: &TypeView, samurai: bool) -> (&str, Option<&str>) {
    let mut actual = t.actual.as_deref();
    let mut descr = t.descr.as_deref();
    if samurai {
        actual = t.japanese.or(actual);
        if matches!(t.kind, ObjKind::WoodenHarp | ObjKind::MagicHarp) {
            descr = Some("koto");
        }
    }
    (actual.unwrap_or("object?"), descr)
}

/// The switch of `xname_flags` on `obj->oclass` (objnam.c:671).
fn class_name(o: &ObjView) -> String {
    let (actual, descr) = type_names(&o.typ, o.samurai);
    let dn = descr.unwrap_or(actual);
    if o.typ.kind == ObjKind::Whole {
        return known_or_called(o, "", actual, dn);
    }
    match o.typ.class {
        ItemClass::Amulet => amulet(o, actual, dn),
        ItemClass::Weapon | ItemClass::Venom | ItemClass::Tool => weapon_or_tool(o, actual, dn),
        ItemClass::Armor => armor(o, actual, dn),
        ItemClass::Food => food(o, actual),
        ItemClass::Coin | ItemClass::Chain => actual.to_string(),
        ItemClass::Rock => rock(o, actual),
        ItemClass::Ball => {
            let very = if o.owt > o.oc_weight { "very " } else { "" };
            format!("{very}heavy iron ball")
        }
        ItemClass::Potion => potion(o, actual, dn),
        ItemClass::Scroll => scroll(o, actual, dn),
        ItemClass::Wand => typed(o, "wand", actual, dn),
        ItemClass::Ring => typed(o, "ring", actual, dn),
        ItemClass::Spellbook => spellbook(o, actual, dn),
        ItemClass::Gem => gem(o, actual, dn),
        ItemClass::Illegal => "glorkum".to_string(),
    }
}

/// `prefix` with the name when the type is known, "dn called un" when the
/// hero named it, else the look.
fn known_or_called(o: &ObjView, prefix: &str, actual: &str, dn: &str) -> String {
    let body = match o.typ.uname.as_deref() {
        _ if !o.is_dknown() => dn.to_string(),
        _ if o.nn() => actual.to_string(),
        Some(un) => xcalled(dn, un),
        None => dn.to_string(),
    };
    format!("{prefix}{body}")
}

/// "wand", "wand of striking", "wand called zappy" or "oak wand".
fn typed(o: &ObjView, word: &str, actual: &str, dn: &str) -> String {
    match o.typ.uname.as_deref() {
        _ if !o.is_dknown() => word.to_string(),
        _ if o.nn() => format!("{word} of {actual}"),
        Some(un) => xcalled(word, un),
        None => format!("{dn} {word}"),
    }
}

fn amulet(o: &ObjView, actual: &str, dn: &str) -> String {
    let yendor = matches!(
        o.typ.kind,
        ObjKind::AmuletOfYendor | ObjKind::FakeAmuletOfYendor
    );
    match o.typ.uname.as_deref() {
        _ if !o.is_dknown() => "amulet".to_string(),
        // each must be identified individually
        _ if yendor && o.is_known() => actual.to_string(),
        _ if yendor => dn.to_string(),
        _ if o.nn() => actual.to_string(),
        Some(un) => xcalled("amulet", un),
        None => format!("{dn} amulet"),
    }
}

fn weapon_or_tool(o: &ObjView, actual: &str, dn: &str) -> String {
    let wet_towel = o.typ.kind == ObjKind::Towel && o.spe > 0;
    let prefix = if o.typ.kind == ObjKind::Lenses {
        "pair of "
    } else if wet_towel && o.spe < 3 {
        "moist "
    } else if wet_towel {
        "wet "
    } else if o.poisoned {
        "poisoned "
    } else {
        ""
    };
    let name = known_or_called(o, prefix, actual, dn);
    // not modelled: a wet towel's "(%d)" of wizard mode
    match &o.monster {
        Some(m) if o.typ.kind == ObjKind::Figurine => format!("{name} of {}", an(&m.name)),
        _ => name,
    }
}

fn armor(o: &ObjView, actual: &str, dn: &str) -> String {
    let pair = match o.typ.kind {
        ObjKind::DragonScales => return format!("set of {actual}"),
        ObjKind::RacialShield if !o.is_dknown() => return "shield".to_string(),
        ObjKind::ShieldOfReflection if !o.is_dknown() => return "smooth shield".to_string(),
        ObjKind::Boots | ObjKind::Gloves => "pair of ",
        _ => "",
    };
    match o.typ.uname.as_deref() {
        _ if o.nn() => format!("{pair}{actual}"),
        Some(un) => format!("{pair}{}", xcalled(o.armor_simple, un)),
        None => format!("{pair}{dn}"),
    }
}

fn food(o: &ObjView, actual: &str) -> String {
    match o.typ.kind {
        ObjKind::SlimeMold => fruit_from_indx(o.spe).to_string(),
        // not modelled: iflags.partly_eaten_hack, shrink_glob's line (M7)
        ObjKind::Glob => {
            let size = match o.owt {
                0..=100 => "small",
                101..=300 => "medium",
                301..=500 => "large",
                _ => "very large",
            };
            format!("{size} {actual}")
        }
        ObjKind::Tin if o.is_known() => tin_details(o, actual),
        _ => actual.to_string(),
    }
}

/// C `tin_variety(obj, TRUE)` of a tin whose variety is set: an index of
/// `tintxts[]`.
// C: eat.c tin_variety
pub(super) fn tin_variety(o: &ObjView) -> Option<usize> {
    const ROTTEN_TIN: usize = 0;
    const HOMEMADE_TIN: usize = 1;
    let r = if o.buc == Buc::Cursed {
        ROTTEN_TIN
    } else {
        // not modelled: the draw for a tin without a variety; it changes no
        // name, as tin_details reads it only for a negative spe (M7)
        usize::try_from(-o.spe - 1).ok()?
    };
    let nonrotting = o.monster.as_ref().is_some_and(|m| m.nonrotting);
    Some(if r == ROTTEN_TIN && nonrotting {
        HOMEMADE_TIN
    } else {
        r
    })
}

/// C `tin_details(obj, mnum, buf)`: what the tin holds.
// C: eat.c tin_details
fn tin_details(o: &ObjView, buf: &str) -> String {
    if o.spe == 1 {
        return format!("{buf} of spinach");
    }
    let Some(m) = &o.monster else {
        return "empty tin".to_string();
    };
    let variety = tin_variety(o).filter(|_| (o.cknown || o.override_id) && o.spe < 0);
    let head = match variety {
        // these go before the word tin
        Some(r @ 0..=1) => format!("{} {buf} of ", TINTXTS[r].txt),
        Some(r) => format!("{buf} of {} ", TINTXTS.get(r).map_or("", |t| t.txt)),
        None => format!("{buf} of "),
    };
    let meat = if m.vegetarian { "" } else { " meat" };
    format!("{head}{}{meat}", m.name)
}

fn rock(o: &ObjView, actual: &str) -> String {
    // not modelled: "next boulder", a pile being pushed (M6)
    match &o.monster {
        Some(m) if o.typ.kind == ObjKind::Statue => {
            let historic = if o.historic { "historic " } else { "" };
            format!("{historic}{actual} of {}", statue_monster(m))
        }
        _ => actual.to_string(),
    }
}

/// "Medusa", "the Oracle" or "a gnome".
fn statue_monster(m: &MonView) -> String {
    if m.pname {
        m.name.clone()
    } else if m.unique {
        format!("the {}", m.name)
    } else {
        an(&m.name)
    }
}

fn potion(o: &ObjView, actual: &str, dn: &str) -> String {
    let body = match o.typ.uname.as_deref() {
        _ if !o.is_dknown() => return "potion".to_string(),
        _ if o.nn() => format!("potion of {}{actual}", holiness(o)),
        Some(un) => xcalled("potion", un),
        None => format!("{dn} potion"),
    };
    let diluted = if o.diluted { "diluted " } else { "" };
    format!("{diluted}{body}")
}

/// "holy " or "unholy " for water whose blessing is known.
pub(super) fn holiness(o: &ObjView) -> &'static str {
    match o.buc {
        _ if o.typ.kind != ObjKind::Water || !o.is_bknown() => "",
        Buc::Blessed => "holy ",
        Buc::Cursed => "unholy ",
        Buc::Uncursed => "",
    }
}

fn scroll(o: &ObjView, actual: &str, dn: &str) -> String {
    match o.typ.uname.as_deref() {
        None if o.is_dknown() && !o.nn() && o.typ.magic => format!("scroll labeled {dn}"),
        _ => typed(o, "scroll", actual, dn),
    }
}

fn spellbook(o: &ObjView, actual: &str, dn: &str) -> String {
    let word = match o.typ.kind {
        ObjKind::Novel if o.typ.uname.is_some() && o.is_dknown() => "novel",
        ObjKind::Novel => "book",
        _ => "spellbook",
    };
    let whole = matches!(o.typ.kind, ObjKind::Novel | ObjKind::BookOfTheDead);
    if whole && o.is_dknown() && o.nn() {
        return actual.to_string();
    }
    typed(o, word, actual, dn)
}

fn gem(o: &ObjView, actual: &str, dn: &str) -> String {
    let rock = if o.typ.mineral { "stone" } else { "gem" };
    if o.is_dknown() && o.nn() {
        let stone = if o.typ.kind == ObjKind::GemStone {
            " stone"
        } else {
            ""
        };
        return format!("{actual}{stone}");
    }
    typed(o, rock, actual, dn)
}

/// C `obj_typename(otyp)`: the type with the hero's name for it and its look,
/// "ring of protection called prot (ruby)".
// C: objnam.c obj_typename
pub fn obj_typename(t: &TypeView, samurai: bool, locale: Locale) -> String {
    match locale {
        Locale::En => obj_typename_en(t, samurai),
        Locale::Uk => obj_typename_uk(t, samurai),
    }
}

fn obj_typename_en(t: &TypeView, samurai: bool) -> String {
    let (actual, descr) = type_names(t, samurai);
    let nn = t.name_known;
    let called = |s: String| match t.uname.as_deref() {
        Some(un) => xcalled(&s, un),
        None => s,
    };
    let look = |s: String| match descr {
        Some(dn) => format!("{s} ({dn})"),
        None => s,
    };
    let word = match t.class {
        _ if t.kind == ObjKind::Whole => return look(called(actual.to_string())),
        ItemClass::Coin => return actual.to_string(),
        ItemClass::Amulet => {
            let name = if nn { actual } else { "amulet" };
            return look(called(name.to_string()));
        }
        ItemClass::Spellbook if t.kind == ObjKind::Novel => {
            let word = if nn { "novel" } else { "book" };
            return look(called(word.to_string()));
        }
        ItemClass::Potion => "potion",
        ItemClass::Scroll => "scroll",
        ItemClass::Wand => "wand",
        ItemClass::Spellbook => "spellbook",
        ItemClass::Ring => "ring",
        _ => return other_typename(t, actual, descr, called, look),
    };
    look(called(match nn {
        true if t.unique => actual.to_string(),
        true => format!("{word} of {actual}"),
        false => word.to_string(),
    }))
}

/// `obj_typename`'s default case (objnam.c:258), armor's prefix before it.
fn other_typename(
    t: &TypeView,
    actual: &str,
    descr: Option<&str>,
    called: impl Fn(String) -> String,
    look: impl Fn(String) -> String,
) -> String {
    let prefix = match t.kind {
        ObjKind::Gloves | ObjKind::Boots => "pair of ",
        ObjKind::DragonScales => "set of ",
        _ => "",
    };
    if t.name_known {
        let stone = match t.kind {
            ObjKind::GemStone => " stone",
            _ => "",
        };
        return look(called(format!("{prefix}{actual}{stone}")));
    }
    let gem = match t.class {
        ItemClass::Gem if t.mineral => " stone",
        ItemClass::Gem => " gem",
        _ => "",
    };
    called(format!("{prefix}{}{gem}", descr.unwrap_or(actual)))
}

/// C `simple_typename(otyp)`: the name or the look, without the hero's name.
// C: objnam.c simple_typename
pub fn simple_typename(t: &TypeView, samurai: bool, locale: Locale) -> String {
    let unnamed = TypeView {
        uname: None,
        ..t.clone()
    };
    let mut name = obj_typename(&unnamed, samurai, locale);
    if let Some(at) = name.find(" (") {
        name.truncate(at); // strip the appended description
    }
    name
}
