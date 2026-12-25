//! What a god gives for a sacrifice or a prayer: an artifact (pray.c `bestow_artifact`) and a
//! spell (`give_spell`).

use nethacked_arena::ItemId;
use nethacked_data::ItemKindId as K;
use nethacked_i18n::Messages;
use nethacked_types::Buc;
use nethacked_types::{ONAME_GIFT, ONAME_KNOW_ARTI};

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::spell::{spell_skilltype, SpellKnowledge};
use crate::weapon::weapon_type;
use crate::world::{say, SimulationWorld};

/// C `ONAME_GIFT | ONAME_KNOW_ARTI`.
// C: hack.h
const GIFT_KNOWN: u32 = ONAME_GIFT | ONAME_KNOW_ARTI;

impl SimulationWorld {
    /// C `bestow_artifact(max_giftvalue)`: whether an artifact lies at her feet now.
    // not modelled: wizard mode's "Gift an artifact?" and the livelog (M8)
    // C: pray.c bestow_artifact
    pub(super) fn bestow_artifact(
        &mut self,
        max_giftvalue: u8,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        self.register_existing_artifacts();
        let nartifacts = self.arena.artiexist.len() as i32; // nartifact_exist()
                                                            // you were already in pretty good standing; the chance goes down as
                                                            // the number of artifacts goes up
        if self.hero_level() <= 2 || self.player_luck < 0 {
            return false;
        }
        if self.rn2((6 + 2 * self.gods.ugifts * nartifacts) as u32) != 0 {
            return false;
        }
        let altar = self.level.get_tile(self.hero_coord()).altar_of();
        let god = altar.map_or(self.hero_alignment(), |(align, _)| align);
        let Some(otmp) = self.mk_artifact_aligned(god, max_giftvalue, true) else {
            return false;
        };
        self.artifact_appears(otmp, events);
        let words = Messages::use_my_gift_wisely(self.locale);
        self.godvoice(self.hero_alignment(), Some(words), events);
        self.gods.ugifts += 1;
        self.gods.ublesscnt = self.rnz(300 + 50 * nartifacts);
        self.exercise(Attr::Wis, true, events);
        // make sure we can use this weapon
        let skill = weapon_type(self.weapon_obj(otmp).as_ref());
        self.unrestrict_weapon_skill(skill.map_or(0, |s| s as i32), events);
        if !self.hallucination() && !self.blind() {
            self.observe_object(otmp);
            if let Some(otyp) = self.otyp(otmp) {
                self.makeknown(otyp);
            }
            if let Some(m) = self.get_artifact(otmp) {
                self.discover_artifact(m, events);
            }
        }
        true
    }

    /// The gift, mended of what is wrong with it, at her feet.
    // C: part of `bestow_artifact` (pray.c)
    fn artifact_appears(&mut self, otmp: ItemId, events: &mut Vec<GameEvent>) {
        self.artifact_origin(otmp, GIFT_KNOWN, events);
        let item = &mut self.arena.items[otmp];
        item.enchantment = item.enchantment.max(0);
        if item.buc == Buc::Cursed {
            self.uncurse(otmp);
        }
        self.arena.items[otmp].proofed = true;
        let named = self.bare_artifactname_observe(otmp);
        let simple = (!self.hallucination()).then(|| self.ansimpleoname(otmp));
        let what = Messages::divine_gift(simple.as_deref(), &named, self.locale);
        self.at_your_feet(&what, events);
        self.dropy(otmp, events);
    }

    /// C `give_spell()`: a book she could use, or one time in four its spell without the book.
    // C: pray.c give_spell
    pub(crate) fn give_spell(&mut self, events: &mut Vec<GameEvent>) {
        let place = self.birthplace();
        let otmp = self.mkobj_no_novel(true, place);
        // not yet known spells and forgotten spells are given preference over
        // usable ones, and so are those of a skill she can gain
        for _ in 0..self.hero_level() {
            if self.wants_book(otmp) {
                break;
            }
            let otyp = self.rnd_spellbook();
            self.set_otyp(otmp, otyp);
        }
        let otyp = self.otyp(otmp).unwrap_or(K::SPE_BLANK_PAPER);
        let blank = otyp == K::SPE_BLANK_PAPER;
        // 25% chance of learning the spell directly instead of receiving the
        // book for it, unless it's already well known
        if !blank && self.rn2(4) == 0 && self.known_spell(otyp) != SpellKnowledge::Fresh {
            self.divine_knowledge(otyp, events);
            self.obfree(otmp); // discard the book
            return;
        }
        self.observe_object(otmp);
        // discovering blank paper will make it less likely to be given again;
        // small chance to arbitrarily discover some other book type
        if blank || self.rn2(100) == 0 {
            self.makeknown(otyp);
        }
        self.bless(otmp);
        let what = self.ansimpleoname(otmp); // the line capitalizes it (C upstart)
        self.at_your_feet(&what, events);
        self.place_object(otmp, self.hero_coord());
    }

    /// Whether `give_spell` is content with the book `otmp`: a spell forgotten or not yet known,
    /// of a skill that is not restricted; blank paper if she does not know it for what it is, or
    /// has a marker to write on it.
    // C: part of `give_spell` (pray.c)
    fn wants_book(&self, otmp: ItemId) -> bool {
        match self.otyp(otmp) {
            Some(K::SPE_BLANK_PAPER) | None => {
                !self.oc_name_known(K::SPE_BLANK_PAPER) || self.carrying(K::MAGIC_MARKER).is_some()
            }
            Some(otyp) => {
                let known = self.known_spell(otyp);
                let new = matches!(known, SpellKnowledge::Unknown | SpellKnowledge::Forgotten);
                let skill = spell_skilltype(otyp);
                new && skill.is_some_and(|s| !self.hero.skills.restricted(s))
            }
        }
    }

    // C: part of `give_spell` (pray.c)
    fn divine_knowledge(&mut self, otyp: K, events: &mut Vec<GameEvent>) {
        let before = self.known_spell(otyp);
        let Some(letter) = self.force_learn_spell(otyp) else {
            return;
        };
        let loc = self.locale;
        let spell = Messages::spell_name(self.spell_name(otyp), loc);
        let line = match before {
            SpellKnowledge::Unknown => Messages::divine_knowledge(&spell, letter, loc),
            _ => {
                let forgotten = before == SpellKnowledge::Forgotten;
                Messages::spell_knowledge_renewed(&spell, letter, forgotten, loc)
            }
        };
        say(events, &line);
    }
}
