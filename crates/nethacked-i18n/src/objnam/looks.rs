//! The Ukrainian looks of unidentified objects (`OBJ_DESCR`). A look is
//! keyed by the class: "silver" is "срібний" for a wand, "срібна" for a ring.
//! The tables are `data/looks/<class>.uk.tsv`.

use nethacked_types::ItemClass;

static AMULET: &str = include_str!("../../data/looks/amulet.uk.tsv");
static ARMOR: &str = include_str!("../../data/looks/armor.uk.tsv");
static GEM: &str = include_str!("../../data/looks/gem.uk.tsv");
static POTION: &str = include_str!("../../data/looks/potion.uk.tsv");
static RING: &str = include_str!("../../data/looks/ring.uk.tsv");
static SCROLL: &str = include_str!("../../data/looks/scroll.uk.tsv");
static SPELLBOOK: &str = include_str!("../../data/looks/spellbook.uk.tsv");
static TOOL: &str = include_str!("../../data/looks/tool.uk.tsv");
static VENOM: &str = include_str!("../../data/looks/venom.uk.tsv");
static WAND: &str = include_str!("../../data/looks/wand.uk.tsv");
static WEAPON: &str = include_str!("../../data/looks/weapon.uk.tsv");

fn table(class: ItemClass) -> Option<&'static str> {
    Some(match class {
        ItemClass::Amulet => AMULET,
        ItemClass::Armor => ARMOR,
        ItemClass::Gem => GEM,
        ItemClass::Potion => POTION,
        ItemClass::Ring => RING,
        ItemClass::Scroll => SCROLL,
        ItemClass::Spellbook => SPELLBOOK,
        ItemClass::Tool => TOOL,
        ItemClass::Venom => VENOM,
        ItemClass::Wand => WAND,
        ItemClass::Weapon => WEAPON,
        _ => return None,
    })
}

/// The Ukrainian word of C's look `look` on an object of `class`, as the
/// table has it: an adjective in the gender of the class word, a phrase
/// with a leading `~` that follows the class word, or a whole name for a
/// class without a class word. `None` for a look the tables lack.
pub fn look_uk(class: ItemClass, look: &str) -> Option<&'static str> {
    table(class)?
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.split_once('\t'))
        .find(|(en, _)| *en == look)
        .map(|(_, uk)| uk)
}

/// The look as one thing to put in parentheses or after a colon: "димчасте",
/// "із чорного оніксу". A look with no word is C's.
pub fn look_text_uk(class: ItemClass, look: &str) -> String {
    match look_uk(class, look) {
        Some(uk) => uk.trim_start_matches('~').to_string(),
        None => crate::t_item(look, nethacked_types::Locale::Uk),
    }
}

/// The class word with its look agreed: "димчасте зілля", "каблучка із
/// чорного оніксу". A look with no word shows C's in parentheses.
pub(super) fn with_class_word(class: ItemClass, word: &str, look: &str) -> String {
    match look_uk(class, look) {
        Some(uk) => match uk.strip_prefix('~') {
            Some(after) => format!("{word} {after}"),
            None => format!("{uk} {word}"),
        },
        None => format!("{word} ({look})"),
    }
}
