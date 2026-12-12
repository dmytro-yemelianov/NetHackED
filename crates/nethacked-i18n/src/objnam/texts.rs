//! What is written on a garment or a wrapper (C `read.c`), as `xname_flags`
//! shows it once the game is over.

use nethacked_types::generated::grammar::{APRON_MSGS, CANDY_WRAPPERS, SHIRT_MSGS};
use nethacked_types::Locale;

use super::view::{ObjKind, ObjView};

/// The end-of-game text of `xname_flags` (objnam.c:971-1001): ` with text
/// "Kiss the cook"`, ` labeled "Apollo"`, or nothing. An object without a
/// number, or one named from a distance, shows none.
// C: objnam.c xname_flags
pub(super) fn gameover_text(o: &ObjView, locale: Locale) -> String {
    if !o.gameover || o.o_id == 0 {
        return String::new();
    }
    let (text, label) = match o.typ.kind {
        ObjKind::TShirt => (tshirt_text(o), false),
        ObjKind::AlchemySmock => (apron_text(o), false),
        ObjKind::CandyBar => (candy_wrapper_text(o), true),
        // not modelled: " with %s motif" of a Hawaiian shirt: hawaiian_motif
        // takes o_id ^ ubirthday, and the engine has no start time (M7)
        _ => return String::new(),
    };
    match (locale, label) {
        _ if text.is_empty() => String::new(),
        (Locale::En, false) => format!(" with text \"{text}\""),
        (Locale::En, true) => format!(" labeled \"{text}\""),
        (Locale::Uk, _) => format!(" з написом «{text}»"),
    }
}

// not modelled: erode_obj_text, the letters an eroded garment lost: wipeout_text
// takes o_id ^ ubirthday and rubouts[] (engrave.c:66), which is not extracted
// (M7); the text is shown whole

/// C `tshirt_text(tshirt, buf)`.
// C: read.c tshirt_text
fn tshirt_text(o: &ObjView) -> &'static str {
    SHIRT_MSGS[o.o_id as usize % SHIRT_MSGS.len()]
}

/// C `apron_text(apron, buf)`.
// C: read.c apron_text
fn apron_text(o: &ObjView) -> &'static str {
    APRON_MSGS[o.o_id as usize % APRON_MSGS.len()]
}

/// C `candy_wrapper_text(obj)`: the first wrapper is blank.
// C: read.c candy_wrapper_text
fn candy_wrapper_text(o: &ObjView) -> &'static str {
    let spe = usize::try_from(o.spe).unwrap_or(0);
    CANDY_WRAPPERS[spe % CANDY_WRAPPERS.len()]
}
