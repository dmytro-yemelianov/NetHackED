//! Texts of the inventory list and of `#adjust` (C `invent.c`), and of the
//! menus that ask what to pick up (`pickup.c`).

use nethacked_types::Locale;

use crate::Messages;

/// What `#adjust` did to the stack it names (C `adj_type`, invent.c:5181).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Adjusted {
    Moving,
    Swapping,
    Collecting,
    Merging,
    Splitting,
    SplittingAndMerging,
}

impl Messages {
    /// The title of `,`'s menu (pickup.c:774).
    pub fn pick_up_what(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Pick up what?",
            Locale::Uk => "Що підібрати?",
        }
    }

    /// The title of `,`'s menu after a count (pickup.c:766).
    pub fn pick_count_of_what(count: u32, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Pick {count} of what?"),
            Locale::Uk => format!("Чого підібрати {count}?"),
        }
    }

    /// The row of `query_category`'s menu for the one object just picked up
    /// (pickup.c:1438); `name` is its `doname`.
    pub fn just_picked_up(name: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Just picked up: {name}"),
            Locale::Uk => format!("Щойно підібрано: {name}"),
        }
    }

    /// The title of the list that `?` shows at `#adjust`'s second prompt
    /// (invent.c:3508).
    pub fn inventory_letters_used(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Inventory letters used:",
            Locale::Uk => "Зайняті літери інвентаря:",
        }
    }

    /// C `doorganize` (invent.c:4989): the pack is `empty`, or has only gold.
    pub fn nothing_to_adjust(empty: bool, locale: Locale) -> &'static str {
        match (locale, empty) {
            (Locale::En, true) => "You aren't carrying anything to adjust.",
            (Locale::En, false) => "You aren't carrying anything adjustable.",
            (Locale::Uk, true) => "Ви не несете нічого, що можна переставити.",
            (Locale::Uk, false) => "Серед ваших речей немає тієї, яку можна переставити.",
        }
    }

    /// C `adjust_split` (invent.c:5022), for a stack of three or more.
    pub fn split_off_how_many(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Split off how many?",
            Locale::Uk => "Скільки відокремити?",
        }
    }

    /// C `adjust_split` (invent.c:5053).
    pub fn split_at_least_one(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Amount to split from current stack must be at least 1.",
            Locale::Uk => "Від цієї купки треба відокремити щонайменше 1.",
        }
    }

    /// C `adjust_split` (invent.c:5055); `quan` is the whole stack.
    pub fn split_less_than(quan: u32, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Amount to split from current stack must be less than {quan}."),
            Locale::Uk => format!("Від цієї купки треба відокремити менше ніж {quan}."),
        }
    }

    /// `#adjust`'s second prompt (invent.c:5137-5142), with the letters of
    /// the engine's `adjust_letters`; `split` is the count split off.
    pub fn adjust_prompt(split: Option<u32>, letters: &str, locale: Locale) -> String {
        match (locale, split) {
            (Locale::En, None) => {
                format!("Adjust letter to what [{letters}] (? see used letters)?")
            }
            (Locale::En, Some(n)) => {
                format!("Split {n} to what [{letters}] (? see used letters)?")
            }
            (Locale::Uk, None) => {
                format!("На яку літеру змінити [{letters}] (? показує зайняті)?")
            }
            (Locale::Uk, Some(n)) => {
                format!("Під яку літеру відокремити {n} [{letters}] (? показує зайняті)?")
            }
        }
    }

    /// C `doorganize_core` (invent.c:5164).
    pub fn only_gold_in_its_slot(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Only gold coins may be moved into the '$' slot.",
            Locale::Uk => "Під літерою '$' можуть бути лише золоті монети.",
        }
    }

    /// C `doorganize_core` (invent.c:5176), before it asks again.
    pub fn select_an_inventory_slot(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Select an inventory slot letter.",
            Locale::Uk => "Оберіть літеру інвентаря.",
        }
    }

    /// C `doorganize_core` (invent.c:5249), when a split is undone.
    pub fn pack_is_too_full(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Your pack is too full.",
            Locale::Uk => "Ваш наплічник надто повний.",
        }
    }

    /// C `doorganize_core`'s word before the inventory line.
    pub fn adjusted(how: Adjusted, locale: Locale) -> &'static str {
        let (en, uk) = match how {
            Adjusted::Moving => ("Moving:", "Переставлено:"),
            Adjusted::Swapping => ("Swapping:", "Поміняно місцями:"),
            Adjusted::Collecting => ("Collecting:", "Зібрано разом:"),
            Adjusted::Merging => ("Merging:", "Об'єднано:"),
            Adjusted::Splitting => ("Splitting:", "Відокремлено:"),
            Adjusted::SplittingAndMerging => {
                ("Splitting and merging:", "Відокремлено й об'єднано:")
            }
        };
        match locale {
            Locale::En => en,
            Locale::Uk => uk,
        }
    }
}
