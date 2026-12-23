//! The names of corpses and the other uses of `xname` (N3): for a death, at
//! a glance, within a volley and cut to a length.

use nethacked_types::{Buc, ItemClass, Locale};

use super::forms::bare_artifactname;
use super::view::{ObjKind, ObjView, TypeView};
use super::xname::{obj_is_pname, the_unique_obj, xname};
use crate::ending::ordin;
use crate::grammar::{an, s_suffix, the};
use crate::t_item;

/// One of C's naming functions, as C passes it to another one
/// (`char *(*func)(OBJ_P)`): `&xname`, `&cxname`, `&doname`.
pub type NameFn<'a> = &'a dyn Fn(&ObjView, Locale) -> String;

/// C's `CXN_*` flags of [`corpse_xname`] (hack.h:61-66); none is `CXN_NORMAL`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Cxn {
    /// `CXN_SINGULAR`: one of the stack.
    pub singular: bool,
    /// `CXN_NO_PFX`: no "the" before a unique monster.
    pub no_pfx: bool,
    /// `CXN_PFX_THE`: "the newt corpse".
    pub pfx_the: bool,
    /// `CXN_ARTICLE`: "a newt corpse".
    pub article: bool,
    /// `CXN_NOCORPSE`: without " corpse".
    pub nocorpse: bool,
}

/// C `corpse_xname(otmp, adjective, cxn_flags)`: a corpse by its monster,
/// "a cursed newt corpse"; also a glob. No adjective is "".
// C: objnam.c corpse_xname
pub fn corpse_xname(o: &ObjView, adjective: &str, cxn: Cxn, locale: Locale) -> String {
    match locale {
        Locale::En => corpse_xname_en(o, adjective, cxn),
        Locale::Uk => corpse_xname_uk(o, adjective, cxn),
    }
}

fn corpse_xname_en(o: &ObjView, adjective: &str, cxn: Cxn) -> String {
    let glob = o.typ.kind == ObjKind::Glob;
    let mut no_prefix = cxn.no_pfx;
    let mut the_prefix = cxn.pfx_the;
    let mut possessive = false;
    let mnam = match &o.monster {
        // "glob of <monster>"
        _ if glob => o.typ.actual.clone().unwrap_or_default(),
        None => "thing".to_string(),
        Some(m) if m.unique || m.pname => {
            possessive = true;
            // no article before a personal name like "Medusa"; always "the"
            // before another unique one like "Oracle"
            no_prefix |= m.pname;
            the_prefix |= !no_prefix;
            s_suffix(&m.name)
        }
        Some(m) => m.name.clone(),
    };
    the_prefix &= !no_prefix;
    let mut any_prefix = cxn.article && !no_prefix && !the_prefix;

    let the_word = if the_prefix { "the " } else { "" };
    let mut nambuf = match (adjective, possessive) {
        ("", _) => format!("{the_word}{mnam}"),
        (_, true) => format!("{the_word}{mnam} {adjective}"),
        (_, false) => format!("{the_word}{adjective} {mnam}"),
    };
    if !adjective.is_empty() {
        // C mungspaces
        nambuf = nambuf.split_whitespace().collect::<Vec<_>>().join(" ");
        // doname puts a count there: no article then
        any_prefix &= !adjective.starts_with(|c: char| c.is_ascii_digit());
    }
    if !glob && !cxn.nocorpse {
        nambuf.push_str(" corpse");
        if o.quan > 1 && !cxn.singular {
            nambuf.push('s');
            any_prefix = false; // avoid "a newt corpses"
        }
    }
    if any_prefix {
        nambuf = an(&nambuf);
    }
    nambuf
}

/// "труп (тритон)": neither an article nor a plural, as `xname` in Ukrainian.
fn corpse_xname_uk(o: &ObjView, adjective: &str, cxn: Cxn) -> String {
    let name = match &o.monster {
        _ if o.typ.kind == ObjKind::Glob => {
            t_item(o.typ.actual.as_deref().unwrap_or_default(), Locale::Uk)
        }
        Some(m) if cxn.nocorpse => crate::t_monster(&m.name, Locale::Uk),
        Some(m) => t_item(&format!("{} corpse", m.name), Locale::Uk),
        None => t_item("corpse", Locale::Uk),
    };
    match adjective.trim() {
        "" => name,
        adjective => format!("{adjective} {name}"),
    }
}

/// C `cxname(obj)`: `xname`, but a corpse has its monster.
// C: objnam.c cxname
pub fn cxname(o: &ObjView, locale: Locale) -> String {
    match o.typ.kind {
        ObjKind::Corpse => corpse_xname(o, "", Cxn::default(), locale),
        _ => xname(o, locale),
    }
}

/// C `cxname_singular(obj)`: `cxname` of one of the stack.
// C: objnam.c cxname_singular
pub fn cxname_singular(o: &ObjView, locale: Locale) -> String {
    cxname(&o.singular(), locale)
}

/// C `killer_xname(obj)`: the object as the reason of a death, with its
/// article. The type is identified; what the hero called it, the blessing
/// (but holy and unholy water), the poison and the object's own name are left
/// out. English: the sim keeps C's text, `Messages::killer_name` shows it.
// C: objnam.c killer_xname
pub fn killer_xname(o: &ObjView) -> String {
    const EN: Locale = Locale::En;
    if o.artifact {
        return bare_artifactname(o, EN);
    }
    let water = o.typ.kind == ObjKind::Water;
    let o = ObjView {
        typ: TypeView {
            name_known: true,
            uname: None, // avoid "foo called bar"
            ..o.typ.clone()
        },
        known: true,
        dknown: true,
        bknown: water,
        cknown: false,
        rknown: false,
        greased: false,
        buc: if water { o.buc } else { Buc::Uncursed },
        poisoned: false,
        oname: None,
        ..o.clone()
    };
    let buf = match o.typ.kind {
        ObjKind::Corpse => corpse_xname(&o, "", Cxn::default(), EN),
        // no chosen fruit name, which can look like another object
        ObjKind::SlimeMold if o.quan == 1 => "deadly slime mold".to_string(),
        ObjKind::SlimeMold => "deadly slime molds".to_string(),
        _ => xname(&o, EN),
    };
    let lower = buf.to_ascii_lowercase();
    if o.quan != 1 || lower.contains("'s ") || lower.contains("s' ") {
        buf
    } else if obj_is_pname(&o) || the_unique_obj(&o) {
        the(&buf)
    } else {
        an(&buf)
    }
}

/// C `minimal_xname(obj)`: the least that names the object: "potion",
/// "brown potion" or "potion of object detection"; one of it, without its
/// own name, the hero's name for the type, its monster or its state. `o` has
/// the `dknown` of now: C names a copy of the object from a distance, so
/// nothing is observed.
// C: objnam.c minimal_xname
pub fn minimal_xname(o: &ObjView, locale: Locale) -> String {
    let t = &o.typ;
    let amulet = t.class == ItemClass::Amulet;
    let bareobj = ObjView {
        typ: TypeView {
            uname: None,
            // no true name while the look is not known
            name_known: o.nn() && o.is_dknown(),
            // C's `cg.zeroobj` is not `globby`: no size word
            kind: match t.kind {
                ObjKind::Glob => ObjKind::Plain,
                kind => kind,
            },
            ..t.clone()
        },
        dknown: o.is_dknown(),
        // off, but for the Amulet of Yendor and its imitation
        known: if amulet { o.known } else { !t.uses_known },
        // a chosen fruit
        spe: if t.kind == ObjKind::SlimeMold {
            o.spe
        } else {
            0
        },
        gameover: o.gameover,
        override_id: o.override_id,
        cleric: o.cleric,
        samurai: o.samurai,
        oc_weight: o.oc_weight,
        armor_simple: o.armor_simple,
        // C cg.zeroobj; o_id 0 leaves out the text of a shirt
        o_id: 0,
        bknown: false,
        rknown: false,
        cknown: false,
        lknown: false,
        identified: false,
        ..ObjView::default()
    };
    let name = xname(&bareobj, locale);
    match name.strip_prefix("uncursed ") {
        Some(rest) => rest.to_string(),
        None => name,
    }
}

/// C `mshot_xname(obj)`: "the 2nd arrow" for the second missile of a volley
/// (`shot`: C `m_shot.i`, when `m_shot.n > 1` and `m_shot.o` is its type),
/// else `xname`.
// C: objnam.c mshot_xname
pub fn mshot_xname(o: &ObjView, shot: Option<u32>, locale: Locale) -> String {
    let onm = xname(o, locale);
    match (shot, locale) {
        (Some(i), Locale::En) => format!("the {i}{} {onm}", ordin(i64::from(i))),
        (Some(i), Locale::Uk) => format!("{i}-й {onm}"),
        (None, _) => onm,
    }
}

/// The length C's `strlen` gives an English name; a Ukrainian letter is one
/// place of the prompt too.
pub(super) fn width(s: &str) -> usize {
    s.chars().count()
}

/// C's `char unamebuf[12]`: the first 8 characters and "..." of a name of 12
/// or more; `None` for one that stays whole.
fn shortened(name: Option<&str>) -> Option<String> {
    const SIZE: usize = 12;
    let name = name.filter(|n| width(n) >= SIZE)?;
    let head: String = name.chars().take(SIZE - 4).collect();
    Some(format!("{head}..."))
}

/// C `short_oname(obj, func, altfunc, lenlimit)`: the name by `func` in at
/// most `lenlimit` characters, if leaving things out gets it there: first the
/// hero's name for the type is cut, then the object's own name, then both,
/// then the blessing, proofing, grease and erosion go, and `altfunc` is the
/// last try.
// C: objnam.c short_oname
pub fn short_oname(
    o: &ObjView,
    func: NameFn<'_>,
    altfunc: Option<NameFn<'_>>,
    lenlimit: usize,
    locale: Locale,
) -> String {
    let fits = |s: &String| width(s) <= lenlimit;
    let outbuf = func(o, locale);
    if fits(&outbuf) {
        return outbuf;
    }
    let mut o = o.clone();
    let save_uname = o.typ.uname.clone();
    let unamebuf = shortened(save_uname.as_deref());
    if unamebuf.is_some() {
        o.typ.uname = unamebuf.clone();
        let outbuf = func(&o, locale);
        o.typ.uname = save_uname;
        if fits(&outbuf) {
            return outbuf;
        }
    }
    let save_oname = o.oname.clone();
    let onamebuf = shortened(save_oname.as_deref());
    if onamebuf.is_some() {
        o.oname = onamebuf.clone();
        let outbuf = func(&o, locale);
        o.oname = save_oname;
        if fits(&outbuf) {
            return outbuf;
        }
    }
    // both stay cut from here on, but a single long name is whole again
    if unamebuf.is_some() && onamebuf.is_some() {
        (o.typ.uname, o.oname) = (unamebuf, onamebuf);
        let outbuf = func(&o, locale);
        if fits(&outbuf) {
            return outbuf;
        }
    }
    // still long: strip what lengthens the name
    (o.bknown, o.rknown, o.greased) = (false, false, false);
    (o.oeroded, o.oeroded2) = (0, 0);
    // C's not_fully_identified reads bknown
    o.identified &= o.typ.class == ItemClass::Coin || o.typ.kind == ObjKind::Mail;
    let outbuf = func(&o, locale);
    match altfunc {
        Some(altfunc) if !fits(&outbuf) => altfunc(&o, locale),
        _ => outbuf,
    }
}
