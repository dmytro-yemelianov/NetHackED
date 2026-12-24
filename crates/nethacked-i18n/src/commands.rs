//! Texts of the command layer: the key map's help lines, the item-prompt
//! words, the prompts and refusals of the command arms, the greetings and
//! the blind look.

mod underfoot;
use underfoot::command_help_uk_underfoot;

use crate::{t_align, Locale, Messages};
use nethacked_types::Alignment;

/// C `read_engr_at`: a period after the text unless it ends in `.`, `!` or `?`.
pub(crate) fn engraving_stop(text: &str) -> &'static str {
    let ends = text.chars().count() >= 2 && text.ends_with(['.', '!', '?']);
    if ends {
        ""
    } else {
        "."
    }
}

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
        "charge" => "зарядити",
        "eat" => "з'їсти",
        "use or apply" => "використати",
        "rub" => "потерти",
        "untrap with" => "застосувати проти пастки",
        "sacrifice" => "принести в жертву",
        "ready" => "підготувати до стрільби",
        "write with" => "використати для письма",
        "adjust" => "переставити",
        "split" => "розділити",
        "call" => "назвати (тип)",
        "name" => "назвати",
        _ => return underfoot::getobj_verb_uk_underfoot(verb),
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
        "enhance" => "покращити або переглянути навички зброї та заклять",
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
        "quit" => "вийти з гри без збереження",
        "quiver" => "обрати боєприпаси для сагайдака",
        "read" => "прочитати сувій або книгу заклять",
        "remove" => "зняти прикрасу (каблучку, амулет тощо)",
        "ride" => "сісти на осідланого скакуна або зійти з нього",
        "rub" => "потерти лампу або камінь",
        "save" => "зберегти гру й вийти",
        "search" => "шукати пастки й потайні двері",
        "seeall" => "показати все спорядження, яке ви використовуєте",
        "seeamulet" => "показати амулет, який ви носите",
        "seearmor" => "показати обладунок, який ви носите",
        "seerings" => "показати каблучки, які ви носите",
        "seetools" => "показати інструменти, які ви використовуєте",
        "seeweapon" => "показати зброю, яку ви тримаєте в руках",
        "swap" => "поміняти основну й запасну зброю",
        "takeoff" => "зняти один обладунок",
        "takeoffall" => "зняти весь обладунок",
        "throw" => "кинути щось",
        "twoweapon" => "увімкнути або вимкнути бій двома зброями",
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
        _ => return command_help_uk_underfoot(name).or_else(|| command_help_uk_m4(name)),
    })
}

/// [`command_help_uk`] for the M4 identification commands.
fn command_help_uk_m4(name: &str) -> Option<&'static str> {
    Some(match name {
        "adjust" => "змінити літери інвентаря",
        "annotate" => "дати назву цьому рівню",
        "overview" => "показати огляд дослідженого підземелля",
        "call" => "назвати монстра, окремий предмет або тип предметів",
        "inventtype" => "показати інвентар одного класу предметів",
        "known" => "показати, які типи предметів відкриті",
        "knownclass" => "показати відкриті типи одного класу предметів",
        "name" => "те саме, що call: назвати монстра, предмет або тип предметів",
        "chat" => "поговорити з кимось",
        "retravel" => "вирушити до раніше обраного місця",
        "run" => "префікс: бігти, доки не трапиться щось цікаве",
        "rush" => "префікс: мчати, доки не трапиться щось цікаве",
        "runwest" => "біг на захід (ліворуч)",
        "runnorthwest" => "біг на північний захід (ліворуч угору)",
        "runnorth" => "біг на північ (угору)",
        "runnortheast" => "біг на північний схід (праворуч угору)",
        "runeast" => "біг на схід (праворуч)",
        "runsoutheast" => "біг на південний схід (праворуч униз)",
        "runsouth" => "біг на південь (униз)",
        "runsouthwest" => "біг на південний захід (ліворуч униз)",
        "travel" => "вирушити до вказаного місця на карті",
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

    /// C `do_wear.c accessory_or_armor_on` (do_wear.c:2270): the ring-hand
    /// question of a humanoid hero ("ring-" and `body_part(FINGER)`).
    pub fn which_ring_finger(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Which ring-finger, Right or Left?",
            Locale::Uk => "На який палець надіти каблучку, правий (r) чи лівий (l)?",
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

    /// A C spell name (`force bolt`) in the locale, from `data/spells.uk.tsv`.
    pub fn spell_name(name: &str, locale: Locale) -> String {
        match locale {
            Locale::En => name.into(),
            Locale::Uk => crate::uk_from_table(crate::SPELLS_UK_TSV, name)
                .unwrap_or(name)
                .into(),
        }
    }

    /// C `save.c dosave`: the `y_n` before saving.
    pub fn really_save(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Really save?",
            Locale::Uk => "Справді зберегти?",
        }
    }

    /// C `save.c dosave`: the line once the answer is yes.
    pub fn saving(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Saving...",
            Locale::Uk => "Збереження...",
        }
    }

    /// C `save.c dosave`: `exit_nhwindows`' farewell after the save.
    pub fn be_seeing_you(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Be seeing you...",
            Locale::Uk => "До зустрічі...",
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

    /// C `allmain.c welcome(TRUE)`: "%s %s, welcome to NetHack!  You are a%s."
    /// with `align_str`, the gender adjective when C shows it (`female`), the
    /// race adjective and the role name.
    pub fn welcome_new_game(
        hello: &str,
        name: &str,
        align: Alignment,
        female: Option<bool>,
        race: &str,
        role: &str,
        locale: Locale,
    ) -> String {
        let align = t_align(align, locale).to_lowercase();
        match locale {
            Locale::En => {
                let sex = female.map_or("", |f| if f { " female" } else { " male" });
                format!(
                    "{hello} {name}, welcome to NetHack!  You are a {align}{sex} {race} {role}."
                )
            }
            Locale::Uk => {
                let sex = female.map_or("", |f| {
                    if f {
                        ", жінка"
                    } else {
                        ", чоловік"
                    }
                });
                format!(
                    "{hello}, {name}! Ласкаво просимо до NetHack!  \
                     Ви — {role} ({race}{sex}), світогляд: {align}."
                )
            }
        }
    }

    /// C `invent.c display_pickinv` with nothing carried.
    pub fn not_carrying_anything(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Not carrying anything.",
            Locale::Uk => "Ви нічого не несете.",
        }
    }

    /// C `invent.c look_here`, blind: You("try to feel what is %s%s.");
    /// `on` is C `surface`, `None` when the hero cannot reach the floor.
    pub fn try_to_feel(on: Option<&str>, locale: Locale) -> String {
        match (locale, on) {
            (Locale::En, Some(on)) => format!("You try to feel what is lying here on the {on}."),
            (Locale::En, None) => "You try to feel what is lying beneath you.".into(),
            (Locale::Uk, Some(on)) => {
                let on = crate::surface_uk(on);
                format!("Ви намагаєтеся намацати, що лежить тут на {on}.")
            }
            (Locale::Uk, None) => "Ви намагаєтеся намацати, що лежить під вами.".into(),
        }
    }

    /// C `look_here`, blind on an altar.
    pub fn try_to_feel_here(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You try to feel what is here.",
            Locale::Uk => "Ви намагаєтеся намацати, що тут є.",
        }
    }

    /// C `look_here`, blind on ice.
    pub fn try_to_feel_on_it(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You try to feel what is on it.",
            Locale::Uk => "Ви намагаєтеся намацати, що на ньому лежить.",
        }
    }

    /// C `look_here`, blind, when `can_reach_floor` fails.
    pub fn cant_reach_it(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "But you can't reach it!",
            Locale::Uk => "Але ви не можете до нього дотягнутися!",
        }
    }

    /// C `look_here`, blind, one object: You("%s here %s.") with "feel".
    pub fn you_feel_here(object: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You feel here {object}."),
            Locale::Uk => format!("Ви намацуєте тут: {object}."),
        }
    }

    /// C `look_here`, blind, window title for several objects.
    pub fn things_you_feel_here(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Things that you feel here:",
            Locale::Uk => "Ось що ви тут намацуєте:",
        }
    }

    /// C `look_here`, blind, no objects.
    pub fn feel_no_objects_here(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You feel no objects here.",
            Locale::Uk => "Ви не намацуєте тут жодних речей.",
        }
    }

    /// C `cmd.c get_count`: `Sprintf(qbuf, "Count: %ld", cnt)`.
    pub fn count_prompt(count: u32, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Count: {count}"),
            Locale::Uk => format!("Кількість: {count}"),
        }
    }

    /// C wintty.c `process_menu_window`: `tty_getlin("Search for:", ...)`.
    pub fn search_for(locale: Locale) -> String {
        match locale {
            Locale::En => "Search for:".to_string(),
            Locale::Uk => "Шукати:".to_string(),
        }
    }

    /// C `engrave.c read_engr_at`, blind: You("feel the words: \"%s\"%s").
    pub fn you_feel_the_words(text: &str, locale: Locale) -> String {
        let stop = engraving_stop(text);
        match locale {
            Locale::En => format!("You feel the words: \"{text}\"{stop}"),
            Locale::Uk => format!("Ви намацуєте слова: \"{text}\"{stop}"),
        }
    }
}
