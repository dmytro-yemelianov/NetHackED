//! The texts of reading: C `read.c` `doread` and the scrolls that show
//! themselves, `spell.c` `study_book` and `learn`.

use nethacked_types::Locale;

use crate::Messages;

/// What a blind hero cannot read: C `doread`'s `what`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unreadable {
    /// "words": a novel.
    Novel,
    /// "mystic runes": any other spellbook.
    Spellbook,
    /// "formula on the scroll": a scroll the hero has not seen.
    Scroll,
}

/// C's `silently ? "cogitate" : "pronounce"`.
fn utters(silently: bool, locale: Locale) -> &'static str {
    match (locale, silently) {
        (Locale::En, true) => "cogitate",
        (Locale::En, false) => "pronounce",
        (Locale::Uk, true) => "подумки повторюєте",
        (Locale::Uk, false) => "промовляєте",
    }
}

impl Messages {
    /// C `doread` (read.c:573): "Being blind, you cannot read the %s.".
    pub fn blind_cannot_read(what: Unreadable, locale: Locale) -> &'static str {
        match (locale, what) {
            (Locale::En, Unreadable::Novel) => "Being blind, you cannot read the words.",
            (Locale::En, Unreadable::Spellbook) => "Being blind, you cannot read the mystic runes.",
            (Locale::En, Unreadable::Scroll) => {
                "Being blind, you cannot read the formula on the scroll."
            }
            (Locale::Uk, Unreadable::Novel) => "Ви сліпі й не можете прочитати слів.",
            (Locale::Uk, Unreadable::Spellbook) => "Ви сліпі й не можете прочитати містичних рун.",
            (Locale::Uk, Unreadable::Scroll) => "Ви сліпі й не можете прочитати формули на сувої.",
        }
    }

    /// C `doread` (read.c:620-626): the scroll is read; `stays` is C's
    /// `nodisappear`, a scroll whose effect says what becomes of it.
    pub fn scroll_is_read(blind: bool, stays: bool, silently: bool, locale: Locale) -> String {
        let verb = utters(silently, locale);
        match (locale, blind, stays) {
            (Locale::En, true, true) => format!("You {verb} the formula on the scroll."),
            (Locale::En, true, false) => {
                format!("As you {verb} the formula on it, the scroll disappears.")
            }
            (Locale::En, false, true) => "You read the scroll.".into(),
            (Locale::En, false, false) => "As you read the scroll, it disappears.".into(),
            (Locale::Uk, true, true) => format!("Ви {verb} формулу на сувої."),
            (Locale::Uk, true, false) => {
                format!("Поки ви {verb} формулу на ньому, сувій зникає.")
            }
            (Locale::Uk, false, true) => "Ви читаєте сувій.".into(),
            (Locale::Uk, false, false) => "Поки ви читаєте сувій, він зникає.".into(),
        }
    }

    /// C `doread` (read.c:629-633): a confused reader.
    pub fn confused_reading(halluc: bool, silently: bool, locale: Locale) -> &'static str {
        match (locale, halluc, silently) {
            (Locale::En, true, _) => "Being so trippy, you screw up...",
            (Locale::En, false, true) => "Being confused, you misunderstand the magic words...",
            (Locale::En, false, false) => "Being confused, you mispronounce the magic words...",
            (Locale::Uk, true, _) => "Вас так несе, що ви все плутаєте...",
            (Locale::Uk, false, true) => "Ви спантеличені й хибно розумієте магічні слова...",
            (Locale::Uk, false, false) => "Ви спантеличені й хибно вимовляєте магічні слова...",
        }
    }

    /// C `seffect_blank_paper` (read.c).
    pub fn scroll_is_blank(blind: bool, locale: Locale) -> &'static str {
        match (locale, blind) {
            (Locale::En, true) => "You don't remember there being any magic words on this scroll.",
            (Locale::En, false) => "This scroll seems to be blank.",
            (Locale::Uk, true) => "Ви не пригадуєте на цьому сувої жодних магічних слів.",
            (Locale::Uk, false) => "Цей сувій, здається, порожній.",
        }
    }

    /// C `seffect_remove_curse` (read.c:1499).
    pub fn remove_curse_feels(halluc: bool, confused: bool, locale: Locale) -> &'static str {
        match (locale, halluc, confused) {
            (Locale::En, false, false) => "You feel like someone is helping you.",
            (Locale::En, false, true) => "You feel like you need some help.",
            (Locale::En, true, false) => "You feel in touch with the Universal Oneness.",
            (Locale::En, true, true) => "You feel the power of the Force against you!",
            (Locale::Uk, false, false) => "Вам здається, ніби хтось вам допомагає.",
            (Locale::Uk, false, true) => "Вам здається, ніби вам потрібна допомога.",
            (Locale::Uk, true, false) => "Ви відчуваєте єдність зі Всесвітом.",
            (Locale::Uk, true, true) => "Ви відчуваєте, що Сила проти вас!",
        }
    }

    /// C `seffect_remove_curse` (read.c:1506) of a cursed scroll.
    pub fn scroll_disintegrates(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "The scroll disintegrates.",
            Locale::Uk => "Сувій розсипається.",
        }
    }

    /// C `teleds` (teleport.c:546): the hero arrives; `same` is where she was.
    pub fn you_materialize(same: bool, locale: Locale) -> &'static str {
        match (locale, same) {
            (Locale::En, true) => "You materialize in the same location!",
            (Locale::En, false) => "You materialize in a different location!",
            (Locale::Uk, true) => "Ви матеріалізуєтеся на тому самому місці!",
            (Locale::Uk, false) => "Ви матеріалізуєтеся в іншому місці!",
        }
    }

    /// C `study_book` (spell.c).
    pub fn spellbook_is_blank(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "This spellbook is all blank.",
            Locale::Uk => "Ця книга заклять зовсім порожня.",
        }
    }

    /// C `study_book` (spell.c): "You begin to %s the runes."; `recite`
    /// for the Book of the Dead.
    pub fn you_begin_the_runes(recite: bool, locale: Locale) -> &'static str {
        match (locale, recite) {
            (Locale::En, true) => "You begin to recite the runes.",
            (Locale::En, false) => "You begin to memorize the runes.",
            (Locale::Uk, true) => "Ви починаєте проголошувати руни.",
            (Locale::Uk, false) => "Ви починаєте запам'ятовувати руни.",
        }
    }

    /// C `study_book` (spell.c) of a book that was too hard.
    pub fn spellbook_crumbles(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "The spellbook crumbles to dust!",
            Locale::Uk => "Книга заклять розсипається на порох!",
        }
    }

    /// C `cursed_book` (spell.c), before `tele`.
    pub fn you_feel_a_wrench(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You feel a wrenching sensation.",
            Locale::Uk => "Вас ніби щось вириває з місця.",
        }
    }

    /// C `make_blinded` (potion.c) of a hero who loses her sight.
    pub fn darkness_falls(halluc: bool, locale: Locale) -> &'static str {
        match (locale, halluc) {
            (Locale::En, true) => "Oh, bummer!  Everything is dark!  Help!",
            (Locale::En, false) => "A cloud of darkness falls upon you.",
            (Locale::Uk, true) => "Ой, облом!  Усюди темно!  Рятуйте!",
            (Locale::Uk, false) => "На вас опускається хмара темряви.",
        }
    }

    /// C `take_gold` (sit.c); `lost`: the hero had some.
    pub fn gold_is_taken(lost: bool, locale: Locale) -> &'static str {
        match (locale, lost) {
            (Locale::En, true) => "You notice you have no gold!",
            (Locale::En, false) => "You feel a strange sensation.",
            (Locale::Uk, true) => "Ви помічаєте, що у вас немає золота!",
            (Locale::Uk, false) => "Вас охоплює дивне відчуття.",
        }
    }

    /// C `cursed_book` (spell.c), before the confusion.
    pub fn runes_too_much(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "These runes were just too much to comprehend.",
            Locale::Uk => "Ці руни виявилися незбагненними.",
        }
    }

    /// C `cursed_book` (spell.c).
    pub fn book_has_contact_poison(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "The book was coated with contact poison!",
            Locale::Uk => "Книгу було вкрито контактною отрутою!",
        }
    }

    /// C `cursed_book` (spell.c): the book `explodes`; `unharmed` by
    /// Antimagic.
    // not modelled: the face of another form (M7)
    pub fn book_radiates(unharmed: bool, locale: Locale) -> &'static str {
        match (locale, unharmed) {
            (Locale::En, true) => "The book radiates explosive energy, but you are unharmed!",
            (Locale::En, false) => {
                "As you read the book, it radiates explosive energy in your face!"
            }
            (Locale::Uk, true) => "Книга випромінює вибухову енергію, але вам це не шкодить!",
            (Locale::Uk, false) => {
                "Поки ви читаєте книгу, вона випромінює вибухову енергію вам в обличчя!"
            }
        }
    }

    /// C `study_book` (spell.c) of a spell still fresh in memory.
    pub fn you_know_spell_well(spell: &str, locale: Locale) -> String {
        let spell = Self::spell_name(spell, locale);
        match locale {
            Locale::En => format!("You know \"{spell}\" quite well already."),
            Locale::Uk => format!("Ви вже добре знаєте «{spell}»."),
        }
    }

    /// C `learn`'s `splname` (spell.c): the spell of a book whose type is
    /// `known`, or of one that only now shows what it is.
    fn splname(spell: &str, known: bool, locale: Locale) -> String {
        let spell = Self::spell_name(spell, locale);
        match (locale, known) {
            (Locale::En, true) => format!("\"{spell}\""),
            (Locale::En, false) => format!("the \"{spell}\" spell"),
            (Locale::Uk, true) => format!("«{spell}»"),
            (Locale::Uk, false) => format!("закляття «{spell}»"),
        }
    }

    /// C `learn` (spell.c): a new spell, with its letter unless it is
    /// the first.
    pub fn you_learn_spell(
        spell: &str,
        known: bool,
        letter: Option<char>,
        locale: Locale,
    ) -> String {
        let spell = Self::splname(spell, known, locale);
        match (locale, letter) {
            (Locale::En, None) => format!("You learn {spell}."),
            (Locale::En, Some(c)) => format!("You add {spell} to your repertoire, as '{c}'."),
            (Locale::Uk, None) => format!("Ви вивчаєте {spell}."),
            (Locale::Uk, Some(c)) => format!("Ви додаєте {spell} до свого репертуару, як '{c}'."),
        }
    }

    /// C `learn` (spell.c): a spell known before.
    pub fn your_knowledge_of_spell(
        spell: &str,
        known: bool,
        keener: bool,
        locale: Locale,
    ) -> String {
        let spell = Self::splname(spell, known, locale);
        match (locale, keener) {
            (Locale::En, true) => format!("Your knowledge of {spell} is keener."),
            (Locale::En, false) => format!("Your knowledge of {spell} is restored."),
            (Locale::Uk, true) => format!("Ви тепер краще знаєте {spell}."),
            (Locale::Uk, false) => format!("Ви знову знаєте {spell}."),
        }
    }

    /// C `deadbook` (spell.c).
    pub fn you_turn_the_dead_pages(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You turn the pages of the Book of the Dead...",
            Locale::Uk => "Ви гортаєте сторінки Книги мертвих...",
        }
    }
}
