//! The `yname` and `aobjnam` families, the simple names and `safe_qbuf` (E3).

use nethacked_types::Locale;

use super::view::ObjView;
use super::xname::xname;
use crate::t_item;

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
