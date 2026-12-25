//! What is written on a garment or a wrapper and what a Hawaiian shirt shows
//! (C `read.c`), as `xname_flags` tells it once the game is over and as the
//! hero reads it.

use nethacked_types::generated::grammar::{
    APRON_MSGS, CANDY_WRAPPERS, HAWAIIAN_MOTIFS, SHIRT_MSGS,
};
use nethacked_types::Locale;

use super::view::{ObjKind, ObjView};
use crate::{an, makeplural, Messages};

/// C `hawaiian_motifs[]` in Ukrainian: one and many.
const MOTIFS_UK: [(&str, &str); 16] = [
    ("фламінго", "фламінго"),
    ("папуга", "папуги"),
    ("тукан", "тукани"),
    ("райський птах", "райські птахи"),
    ("морська черепаха", "морські черепахи"),
    ("тропічна рибка", "тропічні рибки"),
    ("медуза", "медузи"),
    ("гігантський вугор", "гігантські вугри"),
    ("водяна німфа", "водяні німфи"),
    ("плюмерія", "плюмерії"),
    ("орхідея", "орхідеї"),
    ("квітка гібіскуса", "квітки гібіскуса"),
    ("пальма", "пальми"),
    ("танцівниця хула", "танцівниці хула"),
    ("вітрильник", "вітрильники"),
    ("укулеле", "укулеле"),
];

/// C `hawaiian_bgs[]`: solid colors, then adjectives.
// C: read.c hawaiian_design
const HAWAIIAN_BGS: [(&str, &str); 11] = [
    ("purple", "фіолетовому"),
    ("yellow", "жовтому"),
    ("red", "червоному"),
    ("blue", "синьому"),
    ("orange", "помаранчевому"),
    ("black", "чорному"),
    ("green", "зеленому"),
    ("abstract", "абстрактному"),
    ("geometric", "геометричному"),
    ("patterned", "візерунчастому"),
    ("naturalistic", "натуралістичному"),
];

/// The end-of-game text of `xname_flags` (objnam.c:971-1001): ` with text
/// "Kiss the cook"`, ` labeled "Apollo"`, ` with a parrot motif`, or nothing.
/// An object without a number, or one named from a distance, shows none.
// C: objnam.c xname_flags
pub(super) fn gameover_text(o: &ObjView, locale: Locale) -> String {
    if !o.gameover || o.o_id == 0 {
        return String::new();
    }
    let label = o.typ.kind == ObjKind::CandyBar;
    let text = match o.typ.kind {
        ObjKind::TShirt | ObjKind::AlchemySmock => o.written.as_str(),
        ObjKind::CandyBar => candy_wrapper_text(o),
        ObjKind::HawaiianShirt => {
            let motif = hawaiian_motif(o.o_id, o.ubirthday);
            return match locale {
                Locale::En => format!(" with {} motif", an(HAWAIIAN_MOTIFS[motif])),
                Locale::Uk => format!(" з мотивом «{}»", MOTIFS_UK[motif].0),
            };
        }
        _ => return String::new(),
    };
    match (locale, label) {
        _ if text.is_empty() => String::new(),
        (Locale::En, false) => format!(" with text \"{text}\""),
        (Locale::En, true) => format!(" labeled \"{text}\""),
        (Locale::Uk, _) => format!(" з написом «{text}»"),
    }
}

/// C `tshirt_text(tshirt, buf)` before `erode_obj_text`.
// C: read.c tshirt_text
pub fn tshirt_text(o_id: u32) -> &'static str {
    SHIRT_MSGS[o_id as usize % SHIRT_MSGS.len()]
}

/// C `apron_text(apron, buf)` before `erode_obj_text`.
// C: read.c apron_text
pub fn apron_text(o_id: u32) -> &'static str {
    APRON_MSGS[o_id as usize % APRON_MSGS.len()]
}

/// C `hawaiian_motif(shirt, buf)`: the row of `hawaiian_motifs[]`. "a
/// tourist's starting shirt always has the same o_id; we need some additional
/// randomness or else its design will never differ".
// C: read.c hawaiian_motif
fn hawaiian_motif(o_id: u32, ubirthday: u32) -> usize {
    (o_id ^ ubirthday) as usize % HAWAIIAN_MOTIFS.len()
}

/// C `hawaiian_design(shirt, buf)`: "parrots on a blue background".
// C: read.c hawaiian_design
fn hawaiian_design(o_id: u32, ubirthday: u32, locale: Locale) -> String {
    let motif = hawaiian_motif(o_id, ubirthday);
    let bg = HAWAIIAN_BGS[(o_id ^ !ubirthday) as usize % HAWAIIAN_BGS.len()];
    match locale {
        Locale::En => {
            let motifs = makeplural(HAWAIIAN_MOTIFS[motif]);
            format!("{motifs} on {} background", an(bg.0))
        }
        Locale::Uk => format!("{} на {} тлі", MOTIFS_UK[motif].1, bg.1),
    }
}

impl Messages {
    /// C `doread` (read.c:365): what the shirt shows.
    pub fn shirt_design(o_id: u32, ubirthday: u32, locale: Locale) -> String {
        let design = hawaiian_design(o_id, ubirthday, locale);
        match locale {
            Locale::En => format!("The design features {design}."),
            Locale::Uk => format!("На малюнку {design}."),
        }
    }

    /// C `doread` (read.c:355): `suit` with its owner covers the shirt.
    pub fn shirt_is_obscured(unpaid: bool, suit: &str, locale: Locale) -> String {
        match (locale, unpaid) {
            (Locale::En, true) => format!("That shirt is obscured by {suit}."),
            (Locale::En, false) => format!("Your shirt is obscured by {suit}."),
            (Locale::Uk, true) => format!("Цю сорочку закриває {suit}."),
            (Locale::Uk, false) => format!("Вашу сорочку закриває {suit}."),
        }
    }

    /// C `doread`: the line before what is written on an object.
    pub fn it_reads(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "It reads:",
            Locale::Uk => "Тут написано:",
        }
    }

    /// C `doread`: a blind hero's `find_any_braille`.
    pub fn no_braille_writing(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You can't feel any Braille writing.",
            Locale::Uk => "Ви не намацуєте жодного напису шрифтом Брайля.",
        }
    }
}

/// C `candy_wrapper_text(obj)`: the first wrapper is blank.
// C: read.c candy_wrapper_text
fn candy_wrapper_text(o: &ObjView) -> &'static str {
    let spe = usize::try_from(o.spe).unwrap_or(0);
    CANDY_WRAPPERS[spe % CANDY_WRAPPERS.len()]
}
