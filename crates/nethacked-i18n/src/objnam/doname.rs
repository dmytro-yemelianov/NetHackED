//! C `doname_base` (N2): the whole name of an object, as the inventory and
//! the messages show it. The Ukrainian of the same view is in `doname_uk.rs`.

use nethacked_types::{Buc, ItemClass, Locale};

use super::corpse::{corpse_xname, Cxn};
use super::doname_uk::doname_uk;
use super::view::{MonView, ObjKind, ObjView, Shine};
use super::worn::{bound_words, plur, WornPhrase};
use super::xname::{obj_is_pname, the_unique_obj, xname};
use crate::{an, capitalize_first, Messages};

/// C `doname(obj)`: "a blessed rusty +1 dagger (weapon in right hand)".
// C: objnam.c doname
pub fn doname(o: &ObjView, locale: Locale) -> String {
    match locale {
        Locale::En => doname_base(o, false),
        Locale::Uk => doname_uk(o),
    }
}

/// C `doname_vague_quan(obj)`: "some" for a stack seen only from afar.
// C: objnam.c doname_vague_quan
pub fn doname_vague_quan(o: &ObjView, locale: Locale) -> String {
    match locale {
        Locale::En => doname_base(o, true),
        Locale::Uk if o.quan != 1 && !o.is_dknown() => doname_uk(&o.singular()),
        Locale::Uk => doname_uk(o),
    }
}

/// C `Doname2(obj)`: "A dagger".
// C: objnam.c Doname2
pub fn doname2(o: &ObjView, locale: Locale) -> String {
    capitalize_first(&doname(o, locale))
}

/// C `doname_base(obj, doname_flags)`; `vague` is `DONAME_VAGUE_QUAN`.
// C: objnam.c doname_base
fn doname_base(o: &ObjView, vague: bool) -> String {
    let mut bp = xname(o, Locale::En);
    // "poisoned arrow" for xname, "poisoned +0 arrow" for doname
    let poisoned = match bp.strip_prefix("poisoned ") {
        Some(rest) if o.poisoned => {
            bp = rest.to_string();
            true
        }
        _ => false,
    };
    let mut prefix = count_or_article(o, vague);
    // "empty" goes at the beginning, but the item count goes at the end
    if is_empty(o) {
        prefix.push_str("empty ");
    }
    prefix.push_str(buc_word(o));
    prefix.push_str(&box_words(o));
    if o.greased {
        prefix.push_str("greased ");
    }
    if (o.cknown || o.override_id) && o.contents > 0 {
        let n = o.contents;
        bp.push_str(&format!(" containing {n} item{}", plur(n)));
    }
    class_words(o, poisoned, &mut prefix, &mut bp);
    // not modelled: wizard mode's gender and weight of an object
    bp.push_str(&worn_suffix(o));
    bp.push_str(&unpaid_suffix(o, Locale::En));
    match prefix.strip_prefix("a ") {
        Some(rest) => an(&format!("{rest}{bp}")),
        None => format!("{prefix}{bp}"),
    }
}

/// The start of the prefix: "3 ", "some ", "the ", "a " (an() picks the
/// article at the end), or nothing before a corpse.
fn count_or_article(o: &ObjView, vague: bool) -> String {
    // not modelled: a fruit named after an artifact (M8)
    if o.quan != 1 && vague && !o.is_dknown() {
        "some ".to_string()
    } else if o.quan != 1 {
        format!("{} ", o.quan)
    } else if o.typ.kind == ObjKind::Corpse {
        String::new() // corpse_xname's article
    } else if obj_is_pname(o) || the_unique_obj(o) {
        "the ".to_string()
    } else {
        "a ".to_string()
    }
}

/// Whether "empty" is shown (objnam.c:1300-1316): a container or a statue
/// that holds nothing, and a bag of tricks or horn of plenty without charges
/// whose number is not known.
pub fn is_empty(o: &ObjView) -> bool {
    if !(o.cknown || o.override_id) {
        return false;
    }
    match o.typ.kind {
        ObjKind::BagOfTricks | ObjKind::HornOfPlenty => o.spe == 0 && !o.is_known(),
        ObjKind::Box | ObjKind::Container | ObjKind::Statue => o.contents == 0,
        _ => false,
    }
}

/// The blessing C shows (objnam.c:1318-1348), `None` when it shows none.
/// `flags.implicit_uncursed` is on, C's default: the engine has no option.
pub fn shown_buc(o: &ObjView) -> Option<Buc> {
    let t = &o.typ;
    if !o.is_bknown() || t.class == ItemClass::Coin {
        return None;
    }
    // "holy water" says it
    if t.kind == ObjKind::Water && t.name_known && o.buc != Buc::Uncursed {
        return None;
    }
    if o.buc != Buc::Uncursed {
        return Some(o.buc);
    }
    // an object whose charges or enchantment are shown is wholly known, so
    // one without "blessed" or "cursed" must be uncursed
    let unclear =
        !o.is_known() || !t.charged || matches!(t.class, ItemClass::Armor | ItemClass::Ring);
    let silent = matches!(
        t.kind,
        ObjKind::Mail | ObjKind::FakeAmuletOfYendor | ObjKind::AmuletOfYendor
    );
    (unclear && !silent && !o.cleric).then_some(Buc::Uncursed)
}

fn buc_word(o: &ObjView) -> &'static str {
    match shown_buc(o) {
        Some(Buc::Blessed) => "blessed ",
        Some(Buc::Cursed) => "cursed ",
        Some(Buc::Uncursed) => "uncursed ",
        None => "",
    }
}

/// "trapped " and the state of a box's lock (objnam.c:1357-1369).
fn box_words(o: &ObjView) -> String {
    if o.typ.kind != ObjKind::Box {
        return String::new();
    }
    let trapped = o.trapped && o.tknown && o.dknown;
    let lock = match () {
        _ if !(o.lknown || o.override_id) => "",
        _ if o.broken => "broken ",
        _ if o.locked => "locked ",
        _ => "unlocked ",
    };
    format!("{}{lock}", if trapped { "trapped " } else { "" })
}

/// C `%+d `.
fn signed(spe: i32) -> String {
    format!("{spe:+} ")
}

/// The number `doname` prints for `o` (objnam.c:1382-1551): the `%+d` of a
/// weapon, a weptool or armor and of a charged ring (also the meat ring), the
/// charges of a wand or of a charged tool, each only when the object is
/// known; none otherwise. The one rule every client's `enchantment` follows.
// C: objnam.c doname_base
pub fn doname_number(o: &ObjView) -> Option<i32> {
    use ItemClass::{Armor, Ring, Tool, Wand, Weapon};
    if !o.is_known() {
        return None;
    }
    let class = if o.weptool { Weapon } else { o.typ.class };
    let shown = match class {
        Armor | Weapon | Wand => true,
        Ring => o.typ.charged,
        ItemClass::Food => o.typ.kind == ObjKind::MeatRing && o.typ.charged,
        Tool => {
            let lit_kind = matches!(
                o.typ.kind,
                ObjKind::Candelabrum | ObjKind::Lamp | ObjKind::Candle
            );
            o.typ.charged && !lit_kind && o.worn != WornPhrase::BeingWorn
        }
        _ => false,
    };
    shown.then_some(o.spe)
}

/// The switch on the class (objnam.c:1382-1551): the words before the name
/// and the marks after it. The slot phrases are [`worn_suffix`]'s.
fn class_words(o: &ObjView, poisoned: bool, prefix: &mut String, bp: &mut String) {
    let class = if o.weptool {
        ItemClass::Weapon
    } else {
        o.typ.class
    };
    let ring = |prefix: &mut String| {
        if o.is_known() && o.typ.charged {
            prefix.push_str(&signed(o.spe));
        }
    };
    match class {
        ItemClass::Armor | ItemClass::Weapon => {
            if poisoned {
                prefix.push_str("poisoned ");
            }
            prefix.push_str(&erosion_words(o));
            if o.is_known() {
                prefix.push_str(&signed(o.spe));
            }
        }
        ItemClass::Tool => tool_words(o, prefix, bp),
        ItemClass::Wand => bp.push_str(&charges(o)),
        ItemClass::Potion if o.typ.kind == ObjKind::Oil && o.lit => bp.push_str(" (lit)"),
        ItemClass::Ring => ring(prefix),
        ItemClass::Food => {
            if o.eaten {
                prefix.push_str("partly eaten ");
            }
            match o.typ.kind {
                ObjKind::Corpse => *prefix = corpse_prefix(o, prefix),
                ObjKind::Egg => egg_words(o, prefix, bp),
                ObjKind::MeatRing => ring(prefix),
                _ => {}
            }
        }
        ItemClass::Ball | ItemClass::Chain => {
            prefix.push_str(&erosion_words(o));
            bp.push_str(o.bound.map_or("", |b| bound_words(b, Locale::En)));
        }
        _ => {}
    }
}

/// The tools' case (objnam.c:1428-1483).
fn tool_words(o: &ObjView, prefix: &mut String, bp: &mut String) {
    match o.typ.kind {
        _ if o.worn == WornPhrase::BeingWorn => {}
        ObjKind::Leash => {
            if let Some(pet) = &o.leashed_to {
                bp.push_str(&format!(" (attached to {pet})"));
            }
        }
        ObjKind::Candelabrum => {
            let state = if o.lit { ", lit" } else { " attached" };
            let n = o.spe;
            let s = if n == 1 { "" } else { "s" };
            bp.push_str(&format!(" ({n} of 7 candle{s}{state})"));
        }
        ObjKind::Lamp | ObjKind::Candle => {
            if o.partly_used {
                prefix.push_str("partly used ");
            }
            if o.lit {
                bp.push_str(" (lit)");
            }
        }
        _ if o.typ.charged => bp.push_str(&charges(o)),
        _ => {}
    }
}

/// " (0:5)": how often it was recharged, and the charges left.
pub(super) fn charges(o: &ObjView) -> String {
    if o.is_known() {
        format!(" ({}:{})", o.recharged, o.spe)
    } else {
        String::new()
    }
}

/// An egg's monster, when the hero knows it (objnam.c:1526).
fn egg_words(o: &ObjView, prefix: &mut String, bp: &mut String) {
    let known = |m: &&MonView| o.is_known() || m.knows_egg;
    if let Some(m) = o.monster.as_ref().filter(known) {
        prefix.push_str(&format!("{} ", m.name));
        if o.spe == 1 {
            bp.push_str(" (laid by you)");
        }
    }
}

/// The corpse's monster after the words so far, with a space: "a cursed newt ",
/// "3 newt ", "the Oracle's cursed " ("corpse" is the name's).
// C: objnam.c doname_base
fn corpse_prefix(o: &ObjView, prefix: &str) -> String {
    let cxn = Cxn {
        article: o.quan == 1,
        nocorpse: true,
        ..Cxn::default()
    };
    format!("{} ", corpse_xname(o, prefix, cxn, Locale::En))
}

/// C `add_erosion_words(obj, prefix)`: "very rusty ", "corroded ",
/// "rustproof ".
// C: objnam.c add_erosion_words
fn erosion_words(o: &ObjView) -> String {
    let crysknife = o.typ.kind == ObjKind::Crysknife;
    let d = o.damageable;
    let mut words = String::new();
    if !d.any() && !crysknife {
        return words;
    }
    let mut eroded = |level: u8, word: &str| {
        if level == 0 || crysknife {
            return;
        }
        words.push_str(match level {
            2 => "very ",
            3 => "thoroughly ",
            _ => "",
        });
        words.push_str(word);
    };
    eroded(
        o.oeroded,
        match () {
            _ if d.rustprone => "rusty ",
            _ if d.crackable => "cracked ",
            _ => "burnt ",
        },
    );
    let second = if d.corrodeable {
        "corroded "
    } else {
        "rotted "
    };
    eroded(o.oeroded2, second);
    if (o.rknown || o.override_id) && o.erodeproof {
        words.push_str(match () {
            _ if crysknife => "fixed ",
            _ if d.rustprone => "rustproof ",
            _ if d.corrodeable => "corrodeproof ",
            _ if d.flammable => "fireproof ",
            _ if d.crackable => "tempered ", // hardened
            _ => "rotproof ",
        });
    }
    words
}

/// C `erosion_matters(obj)`: rust makes a difference to it.
// C: objnam.c erosion_matters
pub fn erosion_matters(o: &ObjView) -> bool {
    match o.typ.class {
        ItemClass::Tool => o.weptool,
        ItemClass::Weapon | ItemClass::Armor | ItemClass::Ball | ItemClass::Chain => true,
        _ => false,
    }
}

/// The phrase of the slot the object fills, with "; slippery" for the gloves
/// of slippery fingers (objnam.c:1402).
pub(super) fn slot_words(o: &ObjView, locale: Locale) -> String {
    let phrase = Messages::worn_phrase(o.worn, o.quan, locale);
    match phrase.strip_suffix(')') {
        Some(open) if o.slippery => match locale {
            Locale::En => format!("{open}; slippery)"),
            Locale::Uk => format!("{open}; слизькі)"),
        },
        Some(open) => match shine_words(o, locale) {
            Some(shine) => format!("{open}, {shine})"),
            None => phrase,
        },
        None => phrase,
    }
}

/// "gleaming light blue" of a blade in hand that warns, "brightly lit" of an
/// artifact light in hand or worn.
// C: part of `doname_base` (objnam.c)
fn shine_words(o: &ObjView, locale: Locale) -> Option<String> {
    let in_hand = matches!(o.worn, WornPhrase::InHand { .. });
    match o.shine.as_ref()? {
        Shine::Warns(strength, color) if in_hand => {
            Some(Messages::glowing_note(*strength, color, locale))
        }
        Shine::Lit(light) if in_hand || o.typ.class == ItemClass::Armor => {
            Some(Messages::lit_note(*light, locale))
        }
        _ => None,
    }
}

fn worn_suffix(o: &ObjView) -> String {
    slot_words(o, Locale::En)
}

/// doname_base's price of an unpaid object or of a container with unpaid
/// contents (objnam.c:1654-1662): " (unpaid, 10 zorkmids)".
// C: objnam.c doname_base
pub(super) fn unpaid_suffix(o: &ObjView, locale: Locale) -> String {
    let Some((own, price, unit)) = &o.unpaid else {
        return String::new();
    };
    // separately formatted suffix avoids need for ConcatF3()
    let pricebuf = format!("{price} {unit}");
    let what = match (locale, own) {
        (Locale::En, true) => "unpaid",
        (Locale::En, false) => "contents",
        (Locale::Uk, true) => "не сплачено",
        (Locale::Uk, false) => "вміст",
    };
    format!(" ({what}, {pricebuf})")
}
