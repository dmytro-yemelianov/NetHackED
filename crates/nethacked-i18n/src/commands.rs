//! Texts of the command layer: the key map's help lines, the item-prompt
//! words, and the prompts and refusals of the command arms.

use crate::{Locale, Messages};

/// Ukrainian C `getobj` words, infinitives after "Що ви хочете".
pub(crate) fn getobj_verb_uk(verb: &str) -> Option<&'static str> {
    Some(match verb {
        "zap" => "задіяти",
        "drop" => "викинути",
        "wield" => "взяти в руки",
        "wear" => "вдягнути",
        "put on" => "надіти",
        "take off" | "remove" => "зняти",
        "drink" => "випити",
        "read" => "прочитати",
        "eat" => "з'їсти",
        "use or apply" => "використати",
        "rub" => "потерти",
        "sacrifice" => "принести в жертву",
        "ready" => "підготувати до стрільби",
        "write with" => "використати для письма",
        _ => return None,
    })
}

/// Ukrainian C `extcmdlist[]` descriptions, by command name.
fn command_help_uk(name: &str) -> Option<&'static str> {
    Some(match name {
        "apply" => "застосувати (використати) інструмент (кайло, ключ, лампу...)",
        "cast" => "вимовити закляття",
        "close" => "зачинити двері",
        "down" => "спуститися сходами",
        "drop" => "викинути предмет",
        "eat" => "з'їсти щось",
        "engrave" => "написати щось на підлозі",
        "fire" => "вистрілити боєприпасом із сагайдака",
        "glance" => "показати, чому відповідає символ на мапі",
        "inventory" => "показати ваш інвентар",
        "kick" => "копнути щось",
        "look" => "подивитися, що тут є",
        "offer" => "принести жертву богам",
        "open" => "відчинити двері",
        "pay" => "оплатити рахунок у крамниці",
        "pickup" => "підібрати речі на цьому місці",
        "pray" => "помолитися богам про допомогу",
        "prevmsg" => "переглянути останні повідомлення гри",
        "puton" => "надіти прикрасу (каблучку, амулет тощо)",
        "quaff" => "випити щось",
        "quiver" => "обрати боєприпаси для сагайдака",
        "read" => "прочитати сувій або книгу заклять",
        "remove" => "зняти прикрасу (каблучку, амулет тощо)",
        "ride" => "сісти на осідланого скакуна або зійти з нього",
        "rub" => "потерти лампу або камінь",
        "save" => "зберегти гру й вийти",
        "search" => "шукати пастки й потайні двері",
        "takeoff" => "зняти один обладунок",
        "untrap" => "знешкодити пастку",
        "up" => "піднятися сходами",
        "wait" => "перечекати один хід, нічого не роблячи",
        "wear" => "вдягнути обладунок",
        "whatis" => "показати, чому відповідає символ",
        "wield" => "взяти зброю в руки",
        "zap" => "задіяти жезл",
        "movewest" => "рух на захід (ліворуч)",
        "movenorthwest" => "рух на північний захід (ліворуч угору)",
        "movenorth" => "рух на північ (угору)",
        "movenortheast" => "рух на північний схід (праворуч угору)",
        "moveeast" => "рух на схід (праворуч)",
        "movesoutheast" => "рух на південний схід (праворуч униз)",
        "movesouth" => "рух на південь (униз)",
        "movesouthwest" => "рух на південний захід (ліворуч униз)",
        _ => return None,
    })
}

impl Messages {
    /// The C `extcmdlist[]` description of command `name` in the locale;
    /// `en` is C's text. A command with no translation keeps C's text.
    pub fn command_help(name: &str, en: &str, locale: Locale) -> String {
        match locale {
            Locale::En => en.into(),
            Locale::Uk => command_help_uk(name).unwrap_or(en).into(),
        }
    }

    /// tty `getline.c tty_get_ext_cmd`: "%s%.60s: unknown extended command."
    /// after the `#` prefix.
    pub fn unknown_extended_command(name: &str, locale: Locale) -> String {
        let name: String = name.chars().take(60).collect();
        match locale {
            Locale::En => format!("#{name}: unknown extended command."),
            Locale::Uk => format!("#{name}: невідома розширена команда."),
        }
    }

    /// C `do_wear.c already_wearing(c_that_)`.
    pub fn already_wearing_that(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You are already wearing that!",
            Locale::Uk => "Ви вже це носите!",
        }
    }

    /// C `do_wear.c armor_or_accessory_off`.
    pub fn not_wearing_that(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You are not wearing that.",
            Locale::Uk => "Ви цього не носите.",
        }
    }

    /// C `do_wear.c dotakeoff` with nothing worn.
    pub fn not_wearing_armor(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Not wearing any armor or accessories.",
            Locale::Uk => "На вас немає ні обладунків, ні прикрас.",
        }
    }

    /// C `do_wear.c doremring` with nothing worn.
    pub fn not_wearing_accessories(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Not wearing any accessories or armor.",
            Locale::Uk => "На вас немає ні прикрас, ні обладунків.",
        }
    }

    /// C `eat.c doeat` for an inedible pick.
    pub fn cannot_eat_that(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You cannot eat that!",
            Locale::Uk => "Ви не можете це з'їсти!",
        }
    }

    /// C `wield.c doquiver_core` with an empty inventory.
    pub fn nothing_to_ready(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You have nothing to ready for firing.",
            Locale::Uk => "У вас немає нічого, що можна підготувати до стрільби.",
        }
    }

    /// C `wield.c doquiver_core` `-` with nothing quivered.
    pub fn no_ammo_readied_already(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You already have no ammunition readied!",
            Locale::Uk => "У вас і так не підготовлено жодних боєприпасів!",
        }
    }

    /// C `wield.c ready_weapon(NULL)` with nothing wielded: You("are already
    /// %s.", empty_handed()); `gloves` is C `uarmg`.
    pub fn already_empty_handed(gloves: bool, locale: Locale) -> &'static str {
        match (locale, gloves) {
            (Locale::En, true) => "You are already empty handed.",
            (Locale::En, false) => "You are already bare handed.",
            (Locale::Uk, true) => "Ваші руки в рукавицях і так порожні.",
            (Locale::Uk, false) => "Ваші руки і так порожні.",
        }
    }

    /// C `invent.c mime_action`: `-` where hands are no choice. C takes one
    /// side of "use or apply" with `rn2(2)`; the command layer draws no RNG
    /// and takes the first. No verb here has C's " on the " or "dip" forms.
    pub fn mime(verb: &str, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let word = verb.split(" or ").next().unwrap_or(verb);
                format!("You mime {} something.", crate::ing_suffix(word))
            }
            Locale::Uk => {
                let v = Self::getobj_verb(verb, locale);
                format!("Ви вдаєте, ніби хочете {v} щось.")
            }
        }
    }

    /// C `pray.c dosacrifice` off an altar.
    pub fn not_on_altar(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You are not on an altar.",
            Locale::Uk => "Ви не стоїте на вівтарі.",
        }
    }

    /// C `pray.c dopray` (`prayconfirm`).
    pub fn pray_confirm(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Are you sure you want to pray?",
            Locale::Uk => "Ви впевнені, що хочете помолитися?",
        }
    }

    /// C `spell.c getspell` with no known spell.
    pub fn no_spells_known(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You don't know any spells right now.",
            Locale::Uk => "Зараз ви не знаєте жодного закляття.",
        }
    }

    /// C `spell.c getspell` menu title.
    pub fn choose_spell(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Choose which spell to cast",
            Locale::Uk => "Оберіть закляття",
        }
    }

    /// C `steed.c mount_steed` with no monster there.
    pub fn nobody_there(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "I see nobody there.",
            Locale::Uk => "Я нікого там не бачу.",
        }
    }

    /// C `engrave.c doengrave` question for writing in the dust.
    pub fn write_in_dust(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "What do you want to write in the dust here?",
            Locale::Uk => "Що ви хочете написати в пилу тут?",
        }
    }

    /// A C spell name (`force bolt`) in the locale.
    pub fn spell_name(name: &str, locale: Locale) -> String {
        let uk = match name {
            "force bolt" => "силовий удар",
            "magic missile" => "магічна стріла",
            "healing" => "зцілення",
            "extra healing" => "сильне зцілення",
            _ => name,
        };
        match locale {
            Locale::En => name.into(),
            Locale::Uk => uk.into(),
        }
    }

    /// C `save.c dosave`: the `y_n` before saving.
    pub fn really_save(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Really save?",
            Locale::Uk => "Справді зберегти?",
        }
    }

    /// Bytes that are not a save of this format (C `version.c
    /// check_version`: "Version mismatch for file").
    pub fn save_unreadable(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Version mismatch for the save file.",
            Locale::Uk => "Версія файла збереження не збігається.",
        }
    }

    /// A save made under a rule pack the caller did not supply.
    pub fn save_needs_pack(pack: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("The save file needs the rule pack \"{pack}\"."),
            Locale::Uk => format!("Для файла збереження потрібен набір правил «{pack}»."),
        }
    }

    /// C `role.c Hello(NULL)`: the greeting word of the hero's role.
    pub fn hello(role: &str, locale: Locale) -> &'static str {
        match (role, locale) {
            ("Knight", Locale::En) => "Salutations",
            ("Knight", Locale::Uk) => "Вітання",
            ("Samurai", _) => "Konnichi wa",
            ("Tourist", _) => "Aloha",
            ("Valkyrie", _) => "Velkommen",
            (_, Locale::En) => "Hello",
            (_, Locale::Uk) => "Вітаю",
        }
    }

    /// C `allmain.c welcome(FALSE)`: "%s %s, the%s, welcome back to NetHack!"
    /// with the race word and the role name.
    pub fn welcome_back(hello: &str, name: &str, race: &str, role: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{hello} {name}, the {race} {role}, welcome back to NetHack!"),
            Locale::Uk => format!("{hello}, {name} — {role} ({race})! З поверненням до NetHack!"),
        }
    }
}
