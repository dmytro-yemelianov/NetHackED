//! The lines of a spellbook's study (C spell.c `study_book`, `learn`,
//! `confused_book`, `book_cursed`).

use nethacked_types::Locale;

use crate::Messages;

impl Messages {
    /// `study_book`: "You continue your efforts to %s."
    pub fn continue_your_efforts(novel: bool, locale: Locale) -> &'static str {
        match (locale, novel) {
            (Locale::En, true) => "You continue your efforts to read the novel.",
            (Locale::En, false) => "You continue your efforts to memorize the spell.",
            (Locale::Uk, true) => "Ви далі намагаєтеся читати роман.",
            (Locale::Uk, false) => "Ви далі намагаєтеся запам'ятати закляття.",
        }
    }

    /// `study_book`: a dull book; `eyes` is her `body_part`, one or several.
    pub fn book_is_so_dull(eyes: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("This book is so dull that you can't keep your {eyes} open."),
            Locale::Uk => "Ця книга така нудна, що у вас злипаються очі.".into(),
        }
    }

    /// `confused_book`, before the book is torn.
    pub fn confused_difficulties(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Being confused you have difficulties in controlling your actions.",
            Locale::Uk => "Ви спантеличені, і вам важко керувати своїми рухами.",
        }
    }

    /// `confused_book`, as the book is torn.
    pub fn tear_the_spellbook(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You accidentally tear the spellbook to pieces.",
            Locale::Uk => "Ви ненароком розриваєте книгу заклять на шматки.",
        }
    }

    /// `confused_book`; `next`: she had begun the book.
    pub fn reading_a_line_over(next: bool, locale: Locale) -> &'static str {
        match (locale, next) {
            (Locale::En, true) => "You find yourself reading the next line over and over again.",
            (Locale::En, false) => "You find yourself reading the first line over and over again.",
            (Locale::Uk, true) => "Ви помічаєте, що знову й знову читаєте наступний рядок.",
            (Locale::Uk, false) => "Ви помічаєте, що знову й знову читаєте перший рядок.",
        }
    }

    /// `book_cursed`; `slams` is `Tobjnam(book, "slam")`.
    pub fn book_slams_shut(slams: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{slams} shut!"),
            Locale::Uk => "Книга з грюкотом закривається!".into(),
        }
    }

    /// `learn`; `even_once`: she does not know the spell.
    pub fn book_too_faint(even_once: bool, locale: Locale) -> &'static str {
        match (locale, even_once) {
            (Locale::En, true) => "This spellbook is too faint to read even once.",
            (Locale::En, false) => "This spellbook is too faint to be read any more.",
            (Locale::Uk, true) => "Ця книга заклять надто вицвіла, щоб прочитати її бодай раз.",
            (Locale::Uk, false) => "Ця книга заклять надто вицвіла, щоб читати її далі.",
        }
    }
}
