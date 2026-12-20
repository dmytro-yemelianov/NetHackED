//! The `yname` and `aobjnam` families, the simple names and `safe_qbuf` (E3).
//! English agrees and takes articles as C; Ukrainian has no article and no
//! "your" (the gender of the noun is not known), and a verb is the caller's.

use nethacked_types::Locale;

use super::corpse::{cxname, minimal_xname, short_oname, width, NameFn};
use super::view::{ObjKind, ObjView};
use super::xname::{obj_is_pname, xname};
use crate::grammar::{an, cap_the, makeplural, otense, the};
use crate::{capitalize_first, t_item};

/// What the forms read of an object besides its [`ObjView`]: who has it, and
/// which artifact it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Whose {
    /// C `carried(obj)`: in the hero's inventory.
    pub carried: bool,
    /// C `obj->oartifact >= ART_ORB_OF_DETECTION`: a quest artifact.
    pub quest_artifact: bool,
    /// C `obj->oartifact == ART_EYES_OF_THE_OVERWORLD`.
    pub overworld_eyes: bool,
}

/// C `is_plural(obj)`: more than one, or "the Eyes of the Overworld" once
/// they are called so.
// C: obj.h is_plural
pub fn is_plural(o: &ObjView, whose: Whose) -> bool {
    // not modelled: undiscovered_artifact, the list of artifacts (M7); wholly
    // identified stands for it, as in the view
    o.quan != 1 || (whose.overworld_eyes && obj_is_pname(o))
}

/// `name`, then C `otense(obj, verb)`. In Ukrainian the verb is the caller's
/// own (the locale's word, in the form of the line) and follows the name as
/// it is; none is dropped, and no English verb is made of it.
fn with_verb(
    name: String,
    o: &ObjView,
    whose: Whose,
    verb: Option<&str>,
    locale: Locale,
) -> String {
    match (verb, locale) {
        (None, _) => name,
        (Some(verb), Locale::En) => format!("{name} {}", otense(is_plural(o, whose), verb)),
        (Some(verb), Locale::Uk) => format!("{name} {verb}"),
    }
}

/// C `shk_your(buf, obj)`: "your " or "the ", "Izchak's " or "the goblin's "
/// (the view's owner), or nothing before a corpse that has its owner's name.
// C: shk.c shk_your
pub fn shk_your(o: &ObjView, whose: Whose) -> String {
    match o.monster.as_ref().filter(|_| o.typ.kind == ObjKind::Corpse) {
        Some(m) if m.pname => String::new(), // "Medusa's corpse"
        Some(m) if m.unique => "the ".into(),
        _ => match &o.owner {
            Some(owner) => format!("{owner} "),
            None if whose.carried => "your ".into(),
            None => "the ".into(),
        },
    }
}

/// `name` after C's `shk_your`. Most artifacts the hero carries go without
/// "your", but not a unique object or a quest artifact "foo of bar".
fn owned(name: String, o: &ObjView, whose: Whose, locale: Locale) -> String {
    let bare = whose.carried && obj_is_pname(o) && !whose.quest_artifact;
    if bare || locale == Locale::Uk {
        return name;
    }
    format!("{}{name}", shk_your(o, whose))
}

/// C `aobjnam(otmp, verb)`: the count unless it is 1, `cxname` and the verb:
/// "3 daggers are".
// C: objnam.c aobjnam
pub fn aobjnam(o: &ObjView, whose: Whose, verb: Option<&str>, locale: Locale) -> String {
    let name = cxname(o, locale);
    let bp = match locale {
        _ if o.quan == 1 => name,
        Locale::En => format!("{} {name}", o.quan),
        Locale::Uk => format!("{name} ({} шт.)", o.quan),
    };
    with_verb(bp, o, whose, verb, locale)
}

/// C `yobjnam(obj, verb)`: "your 3 daggers are".
// C: objnam.c yobjnam
pub fn yobjnam(o: &ObjView, whose: Whose, verb: Option<&str>, locale: Locale) -> String {
    owned(aobjnam(o, whose, verb, locale), o, whose, locale)
}

/// C `Yobjnam2(obj, verb)`: "Your 3 daggers are".
// C: objnam.c Yobjnam2
pub fn yobjnam2(o: &ObjView, whose: Whose, verb: Option<&str>, locale: Locale) -> String {
    capitalize_first(&yobjnam(o, whose, verb, locale))
}

/// C `Tobjnam(otmp, verb)`: "The daggers are": no count, and `xname`.
// C: objnam.c Tobjnam
pub fn tobjnam(o: &ObjView, whose: Whose, verb: Option<&str>, locale: Locale) -> String {
    let name = xname(o, locale);
    let bp = match locale {
        Locale::En => cap_the(&name),
        Locale::Uk => capitalize_first(&name),
    };
    with_verb(bp, o, whose, verb, locale)
}

/// C `yname(obj)`: "your daggers", "the daggers", "Excalibur".
// C: objnam.c yname
pub fn yname(o: &ObjView, whose: Whose, locale: Locale) -> String {
    owned(cxname(o, locale), o, whose, locale)
}

/// C `Yname2(obj)`: "Your daggers".
// C: objnam.c Yname2
pub fn yname2(o: &ObjView, whose: Whose, locale: Locale) -> String {
    capitalize_first(&yname(o, whose, locale))
}

/// C `ysimple_name(obj)`: "your potion", by `minimal_xname`.
// C: objnam.c ysimple_name
pub fn ysimple_name(o: &ObjView, whose: Whose, locale: Locale) -> String {
    let name = minimal_xname(o, locale);
    match locale {
        Locale::En => format!("{}{name}", shk_your(o, whose)),
        Locale::Uk => name,
    }
}

/// C `Ysimple_name2(obj)`: "Your potion".
// C: objnam.c Ysimple_name2
pub fn ysimple_name2(o: &ObjView, whose: Whose, locale: Locale) -> String {
    capitalize_first(&ysimple_name(o, whose, locale))
}

/// C `simpleonames(obj)`: "scroll" or "scrolls".
// C: objnam.c simpleonames
pub fn simpleonames(o: &ObjView, locale: Locale) -> String {
    let name = minimal_xname(o, locale);
    match locale {
        Locale::En if o.quan != 1 => makeplural(&name),
        _ => name,
    }
}

/// C `ansimpleoname(obj)`: "a scroll" or "scrolls"; "a silver bell" or "the
/// Bell of Opening".
// C: objnam.c ansimpleoname
pub fn ansimpleoname(o: &ObjView, locale: Locale) -> String {
    let name = simpleonames(o, locale);
    if locale == Locale::Uk {
        return name;
    }
    let t = &o.typ;
    // the imitation passes for the Amulet of Yendor: C takes that type's
    // oc_unique and OBJ_NAME, which is the look of both
    let unique = match t.kind {
        ObjKind::FakeAmuletOfYendor => t.descr.as_deref(),
        _ if t.unique => t.actual.as_deref(),
        _ => None,
    };
    if unique == Some(name.as_str()) {
        the(&name)
    } else if o.quan == 1 {
        an(&name)
    } else {
        name
    }
}

/// C `thesimpleoname(obj)`: "the scroll" or "the scrolls".
// C: objnam.c thesimpleoname
pub fn thesimpleoname(o: &ObjView, locale: Locale) -> String {
    let name = simpleonames(o, locale);
    match locale {
        Locale::En => the(&name),
        Locale::Uk => name,
    }
}

/// C `actualoname(obj)`: `minimal_xname` as if the type were discovered:
/// "spellbook of light".
// C: objnam.c actualoname
pub fn actualoname(o: &ObjView, locale: Locale) -> String {
    let o = ObjView {
        override_id: true,
        ..o.clone()
    };
    minimal_xname(&o, locale)
}

/// C `bare_artifactname(obj)`: an artifact's own name, whatever is known of
/// it ("the Orb of Fate"); any other object by `xname`.
// C: objnam.c bare_artifactname
pub fn bare_artifactname(o: &ObjView, locale: Locale) -> String {
    match o.oname.as_deref() {
        // C artiname(obj->oartifact)
        Some(name) if o.artifact => match (locale, name.strip_prefix("The ")) {
            (Locale::Uk, _) => t_item(name, locale),
            (Locale::En, Some(rest)) => format!("the {rest}"),
            (Locale::En, None) => name.to_string(),
        },
        _ => xname(o, locale),
    }
}

/// C `singular(otmp, func)`: the name by `func` of one of the stack. Where C
/// passes `xname`, pass [`cxname`]: C puts `cxname` in its place for a corpse
/// (objnam.c:2097), and the two are the same for anything else.
// C: objnam.c singular
pub fn singular(o: &ObjView, func: NameFn<'_>, locale: Locale) -> String {
    func(&o.singular(), locale)
}

/// C `QBUFSZ - 1`: the longest question.
const LENLIMIT: usize = 128 - 1;

/// C `safe_qbuf(qbuf, qprefix, qsuffix, obj, func, altfunc, lastR)`: a
/// question about an object in at most 127 characters. The name is the one
/// [`short_oname`] finds room for, else `last_r`; a missing prefix or suffix
/// is "".
// C: objnam.c safe_qbuf
pub fn safe_qbuf(
    qprefix: &str,
    qsuffix: &str,
    o: &ObjView,
    func: NameFn<'_>,
    altfunc: Option<NameFn<'_>>,
    last_r: &str,
    locale: Locale,
) -> String {
    // not modelled: impossible("safe_qbuf: prefix too long (%u characters)."),
    // and the suffix's and filler's, debug lines
    let cut = |s: &str| s.chars().take(LENLIMIT).collect::<String>();
    let qbuf = cut(qprefix);
    let len = width(&qbuf) + width(qsuffix);
    if len + width(last_r) > LENLIMIT {
        // too long: no name, and the end is cut off
        return cut(&format!("{qbuf}{last_r}{qsuffix}"));
    }
    let bufp = short_oname(o, func, altfunc, LENLIMIT - len, locale);
    let name = if len + width(&bufp) <= LENLIMIT {
        bufp.as_str()
    } else {
        last_r // use last resort
    };
    format!("{qbuf}{name}{qsuffix}")
}
