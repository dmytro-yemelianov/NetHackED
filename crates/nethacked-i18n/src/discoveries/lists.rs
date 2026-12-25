//! The texts of the `\` and `` ` `` lists (C `o_init.c` `dodiscovered`,
//! `doclassdisco`, `choose_disco_sort`; D1).

use nethacked_types::generated::grammar::DISCO_ORDERS_DESCR;
use nethacked_types::{Alignment, ItemClass, Locale};

use crate::objnam::look_text_uk;
use crate::Messages;

/// A row of `doclassdisco`'s class menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiscoClass {
    /// C's 'u' (or 'r'): the unique items.
    Relics,
    /// C's 'a': the artifacts she knows of.
    Artifacts,
    Class(ItemClass),
}

/// C's `disco_order_let[]` (o_init.c:599).
const DISCO_ORDER_LET: [char; 4] = ['o', 's', 'c', 'a'];

/// [`DISCO_ORDERS_DESCR`] in Ukrainian.
const DISCO_ORDERS_UK: [&str; 4] = [
    "за порядком відкриття в кожному класі",
    "у порядку sortloot (за класами з деякими підгрупами)",
    "за абеткою в кожному класі",
    "за абеткою в усіх класах разом",
];

impl Messages {
    /// C `disco_order_let[]` with `disco_orders_descr[]`: the rows of the
    /// order menu and the second half of the list's title.
    pub fn disco_orders(locale: Locale) -> [(char, String); 4] {
        std::array::from_fn(|i| {
            let descr = match locale {
                Locale::En => DISCO_ORDERS_DESCR[i],
                Locale::Uk => DISCO_ORDERS_UK[i],
            };
            (DISCO_ORDER_LET[i], descr.to_string())
        })
    }

    /// The title of `choose_disco_sort`'s menu (o_init.c:644).
    pub fn ordering_of_discoveries(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Ordering of discoveries",
            Locale::Uk => "Порядок відкриттів",
        }
    }

    /// The lines under that menu when it is asked for one class
    /// (o_init.c:637-642); C puts an empty line before them.
    pub fn disco_order_notes(locale: Locale) -> [&'static str; 3] {
        match locale {
            Locale::En => [
                "Note: full alphabetical and alphabetical within class",
                "      are equivalent for single class discovery, but",
                "      will matter for future use of total discoveries.",
            ],
            Locale::Uk => [
                "Увага: обидва порядки за абеткою однакові для списку",
                "       одного класу, але вибір збережеться й для",
                "       повного списку відкриттів.",
            ],
        }
    }

    /// `dodiscovered`'s title (o_init.c:788).
    pub fn discoveries_title(descr: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Discoveries, {descr}"),
            Locale::Uk => format!("Відкриття, {descr}"),
        }
    }

    /// The title of the unique items in `doclassdisco` (o_init.c:1050):
    /// `dodiscovered` spells it with another capital.
    pub fn relics_title(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Unique items or relics",
            Locale::Uk => "Унікальні речі або реліквії",
        }
    }

    /// The heading over the artifacts.
    // C: artifact.c disp_artifact_discoveries
    pub fn artifacts_heading(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Artifacts",
            Locale::Uk => "Артефакти",
        }
    }

    /// The alignment of an artifact in the list of the known ones.
    // C: artifact.c disp_artifact_discoveries
    pub fn artifact_alignment(alignment: Alignment, locale: Locale) -> &'static str {
        match (alignment, locale) {
            (Alignment::Chaotic, Locale::En) => "chaotic",
            (Alignment::Neutral, Locale::En) => "neutral",
            (Alignment::Lawful, Locale::En) => "lawful",
            (Alignment::Unaligned, Locale::En) => "non-aligned",
            (Alignment::Chaotic, Locale::Uk) => "хаос:",
            (Alignment::Neutral, Locale::Uk) => "нейтральність:",
            (Alignment::Lawful, Locale::Uk) => "порядок:",
            (Alignment::Unaligned, Locale::Uk) => "без світогляду:",
        }
    }

    /// The heading over the unique items in `dodiscovered` (o_init.c:807).
    pub fn unique_items_or_relics(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Unique items or Relics",
            Locale::Uk => "Унікальні речі або реліквії",
        }
    }

    /// The heading between the relics and one alphabetical list
    /// (o_init.c:865).
    pub fn discovered_items(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Discovered items",
            Locale::Uk => "Відкриті речі",
        }
    }

    /// `dodiscovered` and `rename_disco` with nothing to show (o_init.c:857,
    /// :1181).
    pub fn havent_discovered_anything(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You haven't discovered anything yet...",
            Locale::Uk => "Ви ще нічого не відкрили...",
        }
    }

    /// `doclassdisco` without a single class to offer (o_init.c:993).
    pub fn havent_discovered_any_items(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You haven't discovered any items yet.",
            Locale::Uk => "Ви ще не відкрили жодної речі.",
        }
    }

    /// `doclassdisco` when `class` has nothing to show (o_init.c:1062,
    /// :1106).
    pub fn havent_discovered_any(class: DiscoClass, locale: Locale) -> String {
        let name = Messages::disco_class(class, locale);
        match locale {
            Locale::En => format!("You haven't discovered any {name} yet."),
            Locale::Uk => format!("Серед ваших відкриттів ще немає такого: {name}."),
        }
    }

    /// The question over `doclassdisco`'s class menu (o_init.c:894).
    pub fn view_discoveries_for(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "View discoveries for which sort of objects?",
            Locale::Uk => "Відкриття яких речей показати?",
        }
    }

    /// A row of `doclassdisco`'s class menu: the class's heading in small
    /// letters.
    // C: o_init.c oclass_to_name
    pub fn disco_class(class: DiscoClass, locale: Locale) -> String {
        match (class, locale) {
            (DiscoClass::Relics, Locale::En) => "unique items or relics".into(),
            (DiscoClass::Relics, Locale::Uk) => "унікальні речі або реліквії".into(),
            (DiscoClass::Artifacts, Locale::En) => "artifacts".into(),
            (DiscoClass::Artifacts, Locale::Uk) => "артефакти".into(),
            (DiscoClass::Class(class), _) => Messages::class_name(class, locale).to_lowercase(),
        }
    }

    /// The title of the list of one class (o_init.c:1084); `order` is
    /// `flags.discosort`.
    pub fn discovered_in_order(class: ItemClass, order: char, locale: Locale) -> String {
        let name = Messages::class_name(class, locale);
        match locale {
            Locale::En => {
                let order = match order {
                    'o' => "order of discovery",
                    's' => "'sortloot' order",
                    _ => "alphabetical order",
                };
                format!("Discovered {name} in {order}")
            }
            Locale::Uk => {
                let order = match order {
                    'o' => "за порядком відкриття",
                    's' => "у порядку sortloot",
                    _ => "за абеткою",
                };
                format!("Відкрито: {name}, {order}")
            }
        }
    }

    /// `name`, a Samurai's name for a type, with the name everyone else has
    /// for it: "wakizashi [short sword] called foo".
    // C: part of `disco_typename` (o_init.c)
    pub fn with_actual_name(name: &str, actual: &str, locale: Locale) -> String {
        let called = match locale {
            Locale::En => " called",
            Locale::Uk => " під назвою",
        };
        let at = name.find(called).or_else(|| name.find(" ("));
        let (before, after) = name.split_at(at.unwrap_or(name.len()));
        format!("{before} [{actual}]{after}")
    }

    /// A relic by its look; C adds the word to the Book of the Dead's, whose
    /// look alone ("papyrus") does not say what it is.
    // C: part of `disco_fmt_uniq` (o_init.c)
    pub fn relic_by_look(look: &str, class: ItemClass, locale: Locale) -> String {
        let book = class == ItemClass::Spellbook;
        match (book, locale) {
            (false, Locale::En) => look.into(),
            (true, Locale::En) => format!("{look} spellbook"),
            (false, Locale::Uk) => look_text_uk(class, look),
            (true, Locale::Uk) => format!("книга заклять ({})", look_text_uk(class, look)),
        }
    }
}
