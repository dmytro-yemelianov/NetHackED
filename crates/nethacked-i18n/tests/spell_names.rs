//! Every spell a book teaches has a Ukrainian name, so a later extraction
//! cannot add a book whose spell reads in English.

use nethacked_data::{get_item_archetype, item_skill_id, ItemKindId};
use nethacked_i18n::{Locale, Messages};
use nethacked_types::ItemClass;

#[test]
fn every_spellbook_that_teaches_has_a_ukrainian_spell_name() {
    let mut taught = 0;
    for kind in ItemKindId::all() {
        let arch = get_item_archetype(kind);
        // A book of a spell has a skill; the blank paper and the novels do not.
        if arch.class != ItemClass::Spellbook || item_skill_id(kind).is_none() {
            continue;
        }
        let spell = arch.name.strip_prefix("spellbook of ").unwrap_or(arch.name);
        let uk = Messages::spell_name(spell, Locale::Uk);
        assert_ne!(uk, spell, "no Ukrainian name for the spell '{spell}'");
        assert_eq!(Messages::spell_name(spell, Locale::En), spell);
        taught += 1;
    }
    assert!(taught >= 40, "only {taught} spells found");
}

#[test]
fn fruit_juice_is_said_in_ukrainian() {
    let said = Messages::tastes_like_juice(false, false, false, Locale::Uk);
    assert_eq!(said, "На смак як сік слизовика.");
}
