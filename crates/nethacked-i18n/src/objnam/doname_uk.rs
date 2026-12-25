//! The Ukrainian `doname`: the same facts as C's, after the name. The name's
//! gender is not known here, so a state is a neuter word in parentheses.

use nethacked_types::{Buc, ItemClass, Locale};

use super::doname::{charges, is_empty, shown_buc, slot_words, unpaid_suffix};
use super::view::{MonView, ObjKind, ObjView};
use super::worn::{bound_words, WornPhrase};
use super::xname::xname;
use crate::t_monster;

pub(super) fn doname_uk(o: &ObjView) -> String {
    let mut s = xname(o, Locale::Uk);
    if matches!(o.typ.kind, ObjKind::Corpse) {
        if let Some(m) = &o.monster {
            s = format!("{s} ({})", t_monster(&m.name, Locale::Uk));
        }
    }
    if shows_spe(o) {
        s = format!("{s} {:+}", o.spe);
    }
    if o.quan != 1 {
        s = format!("{s} ({} шт.)", o.quan);
    }
    let marks = marks(o);
    if !marks.is_empty() {
        s = format!("{s} ({})", marks.join(", "));
    }
    if shows_charges(o) {
        s.push_str(&charges(o));
    }
    s.push_str(o.bound.map_or("", |b| bound_words(b, Locale::Uk)));
    s + &slot_words(o, Locale::Uk) + &unpaid_suffix(o, Locale::Uk)
}

/// The enchantment stands before the name of a weapon or armor, and of a
/// charged ring (objnam.c:1423, 1497).
fn shows_spe(o: &ObjView) -> bool {
    let ring = o.typ.class == ItemClass::Ring || o.typ.kind == ObjKind::MeatRing;
    let arms = matches!(o.typ.class, ItemClass::Weapon | ItemClass::Armor) || o.weptool;
    o.is_known() && (arms || (ring && o.typ.charged))
}

/// A wand's or a charged tool's "(0:5)".
fn shows_charges(o: &ObjView) -> bool {
    let special = matches!(
        o.typ.kind,
        ObjKind::Candelabrum | ObjKind::Lamp | ObjKind::Candle
    );
    let tool = o.typ.class == ItemClass::Tool && !o.weptool && o.typ.charged;
    o.typ.class == ItemClass::Wand || (tool && !special && o.worn != WornPhrase::BeingWorn)
}

fn marks(o: &ObjView) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut mark = |on: bool, word: &str| {
        if on {
            out.push(word.to_string());
        }
    };
    mark(is_empty(o), "порожнє");
    let buc = shown_buc(o);
    mark(buc == Some(Buc::Blessed), "благословенне");
    mark(buc == Some(Buc::Cursed), "прокляте");
    mark(buc == Some(Buc::Uncursed), "непрокляте");
    let is_box = o.typ.kind == ObjKind::Box;
    mark(is_box && o.trapped && o.tknown && o.dknown, "з пасткою");
    let lock = is_box && (o.lknown || o.override_id);
    mark(lock && o.broken, "зламаний замок");
    mark(lock && !o.broken && o.locked, "замкнене");
    mark(lock && !o.broken && !o.locked, "незамкнене");
    mark(o.greased, "змащене");
    let food = o.typ.class == ItemClass::Food;
    mark(food && o.eaten, "надкушене");
    let light = matches!(o.typ.kind, ObjKind::Lamp | ObjKind::Candle);
    mark(light && o.partly_used, "почате");
    mark((light || o.typ.kind == ObjKind::Oil) && o.lit, "горить");
    if o.typ.kind == ObjKind::Candelabrum {
        mark(true, &format!("свічок: {} із 7", o.spe));
        mark(o.lit, "горить");
    }
    if o.typ.kind == ObjKind::Egg {
        let known = |m: &&MonView| o.is_known() || m.knows_egg;
        if let Some(m) = o.monster.as_ref().filter(known) {
            mark(true, &t_monster(&m.name, Locale::Uk));
            mark(o.spe == 1, "знесене вами");
        }
    }
    let contents = (o.cknown || o.override_id) && o.contents > 0;
    mark(contents, &format!("речей усередині: {}", o.contents));
    out.extend(erosion_uk(o));
    out
}

/// C `add_erosion_words` in Ukrainian.
fn erosion_uk(o: &ObjView) -> Vec<String> {
    let d = o.damageable;
    let crysknife = o.typ.kind == ObjKind::Crysknife;
    let erodes = super::doname::erosion_matters(o) && d.any();
    let mut out = Vec::new();
    let level = |n: u8, word: &str| match n {
        2 => format!("дуже {word}"),
        3 => format!("геть {word}"),
        _ => word.to_string(),
    };
    if erodes && !crysknife && o.oeroded > 0 {
        let word = match () {
            _ if d.rustprone => "іржаве",
            _ if d.crackable => "тріснуте",
            _ => "обгоріле",
        };
        out.push(level(o.oeroded, word));
    }
    if erodes && !crysknife && o.oeroded2 > 0 {
        let word = if d.corrodeable {
            "роз'їдене"
        } else {
            "гниле"
        };
        out.push(level(o.oeroded2, word));
    }
    if (erodes || crysknife) && (o.rknown || o.override_id) && o.erodeproof {
        let word = match () {
            _ if crysknife => "закріплене",
            _ if d.rustprone => "захищене від іржі",
            _ if d.corrodeable => "захищене від корозії",
            _ if d.flammable => "захищене від вогню",
            _ if d.crackable => "загартоване",
            _ => "захищене від гниття",
        };
        out.push(word.to_string());
    }
    out
}
