//! The words of the questions of magic (spell.c, apply.c, read.c, pray.c,
//! polyself.c, were.c, write.c, zap.c). The sim lane's (M7a).
use crate::Messages;
use nethacked_types::{Locale, Skill};

impl Messages {
    /// C `spelleffects`: the line before `getpos` of a skilled ball.
    pub fn cast_where(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Where do you want to cast the spell?",
            Locale::Uk => "Куди ви хочете спрямувати закляття?",
        }
    }

    /// C `jump`'s line before `getpos`.
    pub fn jump_where(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Where do you want to jump?",
            Locale::Uk => "Куди ви хочете стрибнути?",
        }
    }

    /// C `do_stinking_cloud`'s line before `getpos`.
    pub fn cloud_where(mention_stinking: bool, locale: Locale) -> &'static str {
        match (locale, mention_stinking) {
            (Locale::En, true) => "Where do you want to center the stinking cloud?",
            (Locale::En, false) => "Where do you want to center the cloud?",
            (Locale::Uk, true) => "Де має бути центр смердючої хмари?",
            (Locale::Uk, false) => "Де має бути центр хмари?",
        }
    }

    /// C `study_book` of a spell she remembers well.
    pub fn refresh_memory(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Refresh your memory anyway?",
            Locale::Uk => "Все одно освіжити пам'ять?",
        }
    }

    /// C `study_book` of a book above her; `very` is `read_ability < 12`.
    pub fn difficult_book(very: bool, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let very = if very { "very " } else { "" };
                format!("This spellbook is {very}difficult to comprehend.  Continue?")
            }
            Locale::Uk => {
                let very = if very { "дуже " } else { "" };
                format!("Цю книгу заклять {very}важко збагнути. Продовжити?")
            }
        }
    }

    /// C `dovspell`'s first menu.
    pub fn known_spells_title(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Currently known spells",
            Locale::Uk => "Відомі закляття",
        }
    }

    /// C `dovspell`'s menu of the spell to swap with `letter`.
    pub fn swap_spell_title(letter: char, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Reordering spells; swap '{letter}' with"),
            Locale::Uk => format!("Переставити закляття; поміняти '{letter}' з"),
        }
    }

    /// C `dospellmenu`'s last row of the view.
    pub fn sort_spells_row(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "[sort spells]",
            Locale::Uk => "[сортувати закляття]",
        }
    }

    /// C `dospellmenu`'s heading; four blanks stand for the letters.
    pub fn spell_menu_heading(locale: Locale) -> String {
        match locale {
            Locale::En => format!("    {:<20} Level {:<12} Fail Retention", "Name", "Category"),
            Locale::Uk => format!("    {:<20} Рівень {:<11} Невд. Пам'ять", "Назва", "Школа"),
        }
    }

    /// C `spelltypemnemonic`.
    pub fn spell_type(skill: Skill, locale: Locale) -> &'static str {
        let (en, uk) = match skill {
            Skill::AttackSpell => ("attack", "напад"),
            Skill::HealingSpell => ("healing", "зцілення"),
            Skill::DivinationSpell => ("divination", "віщування"),
            Skill::EnchantmentSpell => ("enchantment", "чари"),
            Skill::ClericSpell => ("clerical", "жрецька"),
            Skill::EscapeSpell => ("escape", "утеча"),
            Skill::MatterSpell => ("matter", "матерія"),
            _ => ("", ""),
        };
        match locale {
            Locale::En => en,
            Locale::Uk => uk,
        }
    }

    /// C `spellretention` of a spell she forgot.
    pub fn spell_gone(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "(gone)",
            Locale::Uk => "(забуто)",
        }
    }

    /// C `spellsortmenu`'s title.
    pub fn sort_spells_title(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "View known spells list sorted",
            Locale::Uk => "Показувати відомі закляття впорядкованими",
        }
    }

    /// C `spl_sortchoices`.
    pub fn sort_spells_choices(locale: Locale) -> [&'static str; 9] {
        match locale {
            Locale::En => [
                "by casting letter",
                "alphabetically",
                "by level, low to high",
                "by level, high to low",
                "by skill group, alphabetized within each group",
                "by skill group, low to high level within group",
                "by skill group, high to low level within group",
                "maintain current ordering",
                "reassign casting letters to retain current order",
            ],
            Locale::Uk => [
                "за літерою",
                "за абеткою",
                "за рівнем, від низького",
                "за рівнем, від високого",
                "за школою, за абеткою",
                "за школою, за рівнем від низького",
                "за школою, за рівнем від високого",
                "залишити поточний порядок",
                "переназначити літери, щоб зберегти поточний порядок",
            ],
        }
    }

    /// C `polyself`'s `getlin`.
    pub fn become_what(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Become what kind of monster? [type the name]",
            Locale::Uk => "На яку істоту перетворитися? [введіть назву]",
        }
    }

    /// C `polyself` under polymorph control; `kind` is `an(pmname)`.
    pub fn become_kind(kind: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Become {kind}?"),
            Locale::Uk => format!("Перетворитися: {kind}?"),
        }
    }

    /// C `you_were`; `beast` is `an(name)`.
    pub fn change_into(beast: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Do you want to change into {beast}?"),
            Locale::Uk => format!("Хочете перетворитися: {beast}?"),
        }
    }

    /// C `you_unwere`.
    pub fn remain_beast(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Remain in beast form?",
            Locale::Uk => "Залишитися в подобі звіра?",
        }
    }

    /// C `dowrite`'s `getlin`; `spellbook` picks `typeword`.
    pub fn write_what(spellbook: bool, locale: Locale) -> String {
        match (locale, spellbook) {
            (Locale::En, false) => "What type of scroll do you want to write?".into(),
            (Locale::En, true) => "What type of spellbook do you want to write?".into(),
            (Locale::Uk, false) => "Який сувій ви хочете написати?".into(),
            (Locale::Uk, true) => "Яку книгу заклять ви хочете написати?".into(),
        }
    }

    /// C `doengrave`'s question of the engraving that is there.
    pub fn add_to_engraving(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Do you want to add to the current engraving?",
            Locale::Uk => "Дописати до того, що тут уже написано?",
        }
    }

    /// C `do_break_wand`'s confirmation; `wand` is `yname`.
    pub fn break_wand(wand: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Are you really sure you want to break {wand}?"),
            Locale::Uk => format!("Ви справді хочете зламати: {wand}?"),
        }
    }

    /// C `floorfood("sacrifice", 1)`: before and after the name of the corpses, `one` or more.
    pub fn sacrifice_it(one: bool, locale: Locale) -> [&'static str; 2] {
        match (locale, one) {
            (Locale::En, true) => ["There is ", " here; sacrifice it?"],
            (Locale::En, false) => ["There are ", " here; sacrifice one?"],
            (Locale::Uk, _) => ["Тут ", "; принести в жертву?"],
        }
    }

    /// C `wish_history_menu`'s title (a debug build's menu).
    pub fn earlier_wishes(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Wish what?",
            Locale::Uk => "Чого побажати?",
        }
    }
}
