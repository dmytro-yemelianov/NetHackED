//! What detection says (C `detect.c`): gold, food, objects, monsters, traps,
//! furniture and `#terrain`. The crystal ball is in `ball.rs`.

use nethacked_types::{ItemClass, Locale};

use crate::Messages;

/// What `browse_map` names, "Move cursor to %s:".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrowseGoal {
    Gold,
    Food,
    Object,
    Monster,
    Trap,
    Location,
}

impl BrowseGoal {
    pub fn text(self, locale: Locale) -> &'static str {
        let (en, uk) = match self {
            Self::Gold => ("gold", "золото"),
            Self::Food => ("food", "їжу"),
            Self::Object => ("object", "предмет"),
            Self::Monster => ("monster of interest", "цікавого монстра"),
            Self::Trap => ("trap of interest", "цікаву пастку"),
            Self::Location => ("location", "місце"),
        };
        pick(locale, en, uk)
    }
}

/// What the hero feels when `gold_detect` finds none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GoldLack<'a> {
    /// A gold golem; `currency(2)`.
    LikeAMillion(&'a str),
    /// She has gold herself.
    Worried,
    /// Her steed carries it; its name.
    Interested(&'a str),
    Poor,
}

/// How `food_detect` tells of what is near.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FoodSense {
    /// Nothing is there, but the map showed some.
    Lack,
    Smell,
}

fn pick(locale: Locale, en: &'static str, uk: &'static str) -> &'static str {
    match locale {
        Locale::En => en,
        Locale::Uk => uk,
    }
}

/// `body_part(NOSE)`: each a masculine noun.
fn nose_uk(nose: &str) -> &'static str {
    match nose {
        "nose" => "ніс",
        "trunk" => "хобот",
        "bill" => "дзьоб",
        _ => "орган нюху",
    }
}

/// `makeplural(body_part(TOE))`.
fn toes_uk(toes: &str) -> &'static str {
    match toes {
        "toes" => "пальці ніг",
        "claws" | "rear claw tips" => "кігті",
        "rear hoof tips" => "копита",
        "tentacles" => "щупальця",
        _ => "кінцівки",
    }
}

/// `makeplural(body_part(FOOT))`, instrumental.
fn feet_uk(feet: &str) -> &'static str {
    match feet {
        "feet" => "ногами",
        "claws" | "rear claws" | "rear paws" => "лапами",
        "rear hooves" => "копитами",
        "tentacles" => "щупальцями",
        _ => "кінцівками",
    }
}

/// `def_oc_syms[class].name`, "objects" of all classes, "something"; the
/// genitive.
fn stuff_uk(class: Option<ItemClass>) -> &'static str {
    use ItemClass as C;
    match class {
        None => "предметів",
        Some(C::Illegal) => "недійсних предметів",
        Some(C::Weapon) => "зброї",
        Some(C::Armor) => "обладунків",
        Some(C::Ring) => "каблучок",
        Some(C::Amulet) => "амулетів",
        Some(C::Tool) => "інструментів",
        Some(C::Food) => "їжі",
        Some(C::Potion) => "зілля",
        Some(C::Scroll) => "сувоїв",
        Some(C::Spellbook) => "книг заклять",
        Some(C::Wand) => "жезлів",
        Some(C::Coin) => "монет",
        Some(C::Gem) => "каміння",
        Some(C::Rock) => "великих каменів",
        Some(C::Ball) => "залізних ядер",
        Some(C::Chain) => "ланцюгів",
        Some(C::Venom) => "отрути",
    }
}

impl Messages {
    /// C `gold_detect` (detect.c:420): the line of `strange_feeling`.
    pub fn gold_lack(why: &GoldLack<'_>, locale: Locale) -> String {
        match (locale, why) {
            (Locale::En, GoldLack::LikeAMillion(money)) => {
                format!("You feel like a million {money}!")
            }
            (Locale::En, GoldLack::Worried) => {
                "You feel worried about your future financial situation.".into()
            }
            (Locale::En, GoldLack::Interested(steed)) => format!(
                "You feel interested in {} financial situation.",
                crate::grammar::s_suffix(steed)
            ),
            (Locale::En, GoldLack::Poor) => "You feel materially poor.".into(),
            (Locale::Uk, GoldLack::LikeAMillion(money)) => {
                format!("Ви почуваєтеся на мільйон: {money}!")
            }
            (Locale::Uk, GoldLack::Worried) => "Вас непокоїть ваше фінансове майбутнє.".into(),
            (Locale::Uk, GoldLack::Interested(steed)) => {
                format!("Вас цікавить фінансове становище: {steed}.")
            }
            (Locale::Uk, GoldLack::Poor) => "Ви почуваєтеся бідними.".into(),
        }
    }

    /// C `gold_detect` (detect.c:419), gold only where she stands.
    pub fn gold_between_your(feet: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You notice some gold between your {feet}."),
            Locale::Uk => format!("Ви помічаєте золото між своїми {}.", feet_uk(feet)),
        }
    }

    /// C `gold_detect`, after "You feel ".
    pub fn greedy_and_sense_gold(feel: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{feel} very greedy, and sense gold!"),
            Locale::Uk => format!("{feel} велику жадібність і чуєте золото!"),
        }
    }

    /// C `display_trap_map`, after "You feel ": the gold of a cursed scroll,
    /// or the traps.
    pub fn feel_traps(feel: &str, cursed_src: bool, locale: Locale) -> String {
        let what = match cursed_src {
            true => pick(locale, "very greedy", "велику жадібність"),
            false => pick(locale, "entrapped", "себе в пастці"),
        };
        format!("{feel} {what}.")
    }

    /// C `trap_detect`: traps only where she stands, or none.
    pub fn toes_itch(toes: &str, stop: bool, locale: Locale) -> String {
        match (locale, stop) {
            (Locale::En, true) => format!("Your {toes} stop itching."),
            (Locale::En, false) => format!("Your {toes} itch."),
            (Locale::Uk, true) => format!("Ваші {} перестають свербіти.", toes_uk(toes)),
            (Locale::Uk, false) => format!("Ваші {} сверблять.", toes_uk(toes)),
        }
    }

    /// C `food_detect`: what it sensed; `confused` detects potions, which she
    /// takes for "something".
    pub fn food_nearby(how: FoodSense, confused: bool, locale: Locale) -> String {
        let what = pick(locale, "food", "їжу");
        let what = if confused { something(locale) } else { what };
        match (locale, how) {
            (Locale::En, FoodSense::Lack) => format!("You sense a lack of {what} nearby."),
            (Locale::En, FoodSense::Smell) => format!("You smell {what} nearby."),
            (Locale::Uk, FoodSense::Lack) => {
                let what = if confused { "чогось" } else { "їжі" };
                format!("Ви відчуваєте, що {what} поблизу бракує.")
            }
            (Locale::Uk, FoodSense::Smell) => format!("Ви чуєте запах поблизу: {what}."),
        }
    }

    /// C `food_detect` of a blessed source: "Your nose starts to tingle."
    pub fn nose_starts_to_tingle(nose: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Your {nose} starts to tingle."),
            Locale::Uk => format!("Ваш {} починає поколювати.", nose_uk(nose)),
        }
    }

    /// C `food_detect` that found nothing.
    pub fn nose_twitches(nose: &str, then_tingles: bool, locale: Locale) -> String {
        match locale {
            Locale::En => format!(
                "Your {nose} twitches{}.",
                if then_tingles {
                    " then starts to tingle"
                } else {
                    ""
                }
            ),
            Locale::Uk => format!(
                "Ваш {} смикається{}.",
                nose_uk(nose),
                if then_tingles {
                    ", а потім починає поколювати"
                } else {
                    ""
                }
            ),
        }
    }

    /// C `food_detect` that found some: `tingle` of a blessed source is
    /// whether it only goes on.
    pub fn nose_smells(nose: &str, tingle: Option<bool>, confused: bool, locale: Locale) -> String {
        let what = pick(locale, "food", "їжа");
        let what = if confused { something(locale) } else { what };
        match (locale, tingle) {
            (Locale::En, Some(on)) => format!(
                "Your {nose} {} to tingle and you smell {what}.",
                if on { "continues" } else { "starts" }
            ),
            (Locale::En, None) => format!("Your {nose} tingles and you smell {what}."),
            (Locale::Uk, Some(true)) => {
                format!(
                    "Ваш {} далі поколює, і ви чуєте запах: {what}.",
                    nose_uk(nose)
                )
            }
            (Locale::Uk, _) => {
                format!("Ваш {} поколює, і ви чуєте запах: {what}.", nose_uk(nose))
            }
        }
    }

    /// C `object_detect`, objects only where she stands. `stuff` is `None`
    /// when she cannot tell what it is.
    pub fn sense_objects_nearby(stuff: Option<Option<ItemClass>>, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You sense {} nearby.", stuff_en(stuff)),
            Locale::Uk => match stuff {
                Some(class) => format!("Ви відчуваєте присутність {} поблизу.", stuff_uk(class)),
                None => "Ви відчуваєте щось поблизу.".into(),
            },
        }
    }

    /// C `object_detect` (detect.c:813).
    pub fn detect_objects(
        presence: bool,
        stuff: Option<Option<ItemClass>>,
        locale: Locale,
    ) -> String {
        match locale {
            Locale::En => format!(
                "You detect the {} of {}.",
                if presence { "presence" } else { "absence" },
                stuff_en(stuff)
            ),
            Locale::Uk => format!(
                "Ви виявляєте {} {}.",
                if presence {
                    "присутність"
                } else {
                    "відсутність"
                },
                stuff.map_or("чогось", stuff_uk)
            ),
        }
    }

    /// C `monster_detect` of a cursed source, which woke some.
    pub fn monsters_sense_you(locale: Locale) -> &'static str {
        pick(
            locale,
            "Monsters sense the presence of you.",
            "Монстри відчувають вашу присутність.",
        )
    }

    /// C `furniture_detect`: nothing on the level, or nothing new.
    pub fn no_furniture_shown(none: bool, locale: Locale) -> &'static str {
        match none {
            true => pick(
                locale,
                "There seems to be nothing of interest on this level.",
                "Здається, на цьому рівні немає нічого цікавого.",
            ),
            false => pick(
                locale,
                "Your map already shows all relevant locations.",
                "Ваша мапа вже показує всі потрібні місця.",
            ),
        }
    }

    /// C `reveal_terrain` of a hero whose senses are confused.
    pub fn too_disoriented(locale: Locale) -> &'static str {
        pick(
            locale,
            "You are too disoriented for this.",
            "Ви надто збиті з пантелику для цього.",
        )
    }

    /// C `reveal_terrain`: what the map shows now.
    // not modelled: the monsters and the whole map of the explore mode (M8)
    pub fn showing_terrain(traps: bool, objects: bool, locale: Locale) -> &'static str {
        match (traps, objects) {
            (false, false) => pick(
                locale,
                "Showing known terrain only...",
                "Показано лише відому місцевість...",
            ),
            (true, false) => pick(
                locale,
                "Showing known terrain and traps only...",
                "Показано лише відому місцевість і пастки...",
            ),
            (false, true) => pick(
                locale,
                "Showing known terrain and objects only...",
                "Показано лише відому місцевість і предмети...",
            ),
            (true, true) => pick(
                locale,
                "Showing known terrain, traps, and objects only...",
                "Показано лише відому місцевість, пастки й предмети...",
            ),
        }
    }
}

/// C `something`.
fn something(locale: Locale) -> &'static str {
    pick(locale, "something", "щось")
}

/// `stuff` of C `object_detect`.
fn stuff_en(stuff: Option<Option<ItemClass>>) -> &'static str {
    let Some(class) = stuff else {
        return "something";
    };
    let Some(class) = class else {
        return "objects";
    };
    let mut rows = nethacked_data::symbols::OBJECT_CLASS_SYMS.iter();
    rows.find(|row| row.class == class)
        .map_or("objects", |row| row.name)
}
