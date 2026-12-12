//! The forms of an object's name in the weapons texts: `yname`, `Yname2`,
//! the verb forms of `otense` and `prinv`'s line, on the names of
//! [`crate::objnam`].

use nethacked_types::Locale;

use crate::objnam::{doname, xname, ObjKind, ObjView};
use crate::{capitalize_first, Messages};

/// C `cxname(obj)`: `xname`, with the species of a corpse.
// not modelled: "Medusa's corpse", corpse_xname's possessive (card N3)
fn cxname(o: &ObjView, locale: Locale) -> String {
    let name = xname(o, locale);
    match (&o.monster, locale) {
        (Some(m), Locale::En) if o.typ.kind == ObjKind::Corpse => format!("{} {name}", m.name),
        (Some(m), Locale::Uk) if o.typ.kind == ObjKind::Corpse => {
            format!("{name} ({})", crate::t_monster(&m.name, locale))
        }
        _ => name,
    }
}

/// C `otense(obj, verb)`: the verb agreeing with the object's count.
pub fn otense(quan: u32, verb: &str) -> String {
    if quan != 1 {
        return verb.to_string();
    }
    match verb {
        "are" => "is".into(),
        "have" => "has".into(),
        _ if ["s", "x", "z", "ch", "sh", "o"]
            .iter()
            .any(|e| verb.ends_with(e)) =>
        {
            format!("{verb}es")
        }
        _ if verb.ends_with('y') && !verb.ends_with("ey") && !verb.ends_with("ay") => {
            format!("{}ies", &verb[..verb.len() - 1])
        }
        _ => format!("{verb}s"),
    }
}

/// C `The(str)`: "The dagger", keeping the "the " of "the 1st arrow".
// not modelled: no article before a proper name (objnam.c:2171; card F1)
pub(super) fn cap_the(s: &str) -> String {
    let name = s.strip_prefix("the ").unwrap_or(s);
    format!("The {name}")
}

/// C `Yname2(obj)`: "Your long sword".
pub fn yname2(o: &ObjView, locale: Locale) -> String {
    match locale {
        Locale::En => format!("Your {}", cxname(o, locale)),
        Locale::Uk => capitalize_first(&cxname(o, locale)),
    }
}

/// C `aobjnam(obj, NULL)`: the count before a stack's name, "3 daggers".
pub fn aobjnam(o: &ObjView, locale: Locale) -> String {
    match locale {
        Locale::En if o.quan != 1 => format!("{} {}", o.quan, cxname(o, locale)),
        _ => cxname(o, locale),
    }
}

/// C `Yobjnam2(obj, verb)`: "Your long sword is", "Your 3 daggers are".
pub fn yobjnam2(o: &ObjView, verb: &str, locale: Locale) -> String {
    match locale {
        Locale::En => format!("Your {} {}", aobjnam(o, locale), otense(o.quan, verb)),
        Locale::Uk => format!("{} {}", yname2(o, locale), otense(o.quan, verb)),
    }
}

impl Messages {
    /// C `prinv(prefix, obj, 0)`: "b - a +0 dagger (weapon in right hand).",
    /// after `prefix` ("You ready:") when there is one.
    pub fn prinv(prefix: Option<&str>, letter: char, o: &ObjView, locale: Locale) -> String {
        let line = format!("{letter} - {}.", doname(o, locale));
        match prefix {
            Some(p) => format!("{p} {line}"),
            None => line,
        }
    }
}
