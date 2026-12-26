//! The lines of a trapped box: found, taken apart or gone off (trap.c; M6a
//! T4).

use nethacked_types::Locale;

use crate::Messages;

/// The trap that good luck stops (C `chest_trap`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum LuckyTrap {
    Dud,
    Grounded,
    FizzlesOut,
    NeedleMisses,
    GasBlowsAway,
}

/// The colour of the gas out of a box: C `rndcolor` or, blind, `blindgas`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GasLook {
    /// An index of `c_obj_colors` (color.h `CLR_*`); `NO_COLOR` is
    /// colorless.
    Color(u32),
    /// An index of `blindgas`.
    Felt(u32),
}

impl GasLook {
    pub(crate) fn text(self) -> (&'static str, &'static str) {
        use GasLook::{Color, Felt};
        match self {
            Color(0) => ("black", "чорного"),
            Color(1) => ("red", "червоного"),
            Color(2) => ("green", "зеленого"),
            Color(3) => ("brown", "коричневого"),
            Color(4) => ("blue", "синього"),
            Color(5) => ("magenta", "пурпурового"),
            Color(6) => ("cyan", "блакитного"),
            Color(7) => ("gray", "сірого"),
            Color(8) => ("colorless", "безбарвного"),
            Color(9) => ("orange", "помаранчевого"),
            Color(10) => ("bright green", "яскраво-зеленого"),
            Color(11) => ("yellow", "жовтого"),
            Color(12) => ("bright blue", "яскраво-синього"),
            Color(13) => ("bright magenta", "яскраво-пурпурового"),
            Color(14) => ("bright cyan", "яскраво-блакитного"),
            Color(_) => ("white", "білого"),
            Felt(0) => ("humid", "вологого"),
            Felt(1) => ("odorless", "непахучого"),
            Felt(2) => ("pungent", "різкого"),
            Felt(3) => ("chilling", "холодного"),
            Felt(4) => ("acrid", "їдкого"),
            Felt(_) => ("biting", "пекучого"),
        }
    }
}

/// The lines of a trapped box without a name in them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum ChestLine {
    TriggerATrap,
    Jolted,
    NotAffected,
    FrozenInPlace,
    Groovy,
}

impl Messages {
    /// The lines of [`ChestLine`].
    pub fn chest_line(line: ChestLine, locale: Locale) -> &'static str {
        let (en, uk) = match line {
            ChestLine::TriggerATrap => ("You trigger a trap!", "Ви зачіпаєте пастку!"),
            ChestLine::Jolted => (
                "You are jolted by a surge of electricity!",
                "Вас б'є сильний розряд струму!",
            ),
            ChestLine::NotAffected => (
                "You don't seem to be affected.",
                "На вас це, здається, не діє.",
            ),
            ChestLine::FrozenInPlace => (
                "Suddenly you are frozen in place!",
                "Раптом ви застигаєте на місці!",
            ),
            ChestLine::Groovy => ("What a groovy feeling!", "Яке кльове відчуття!"),
        };
        match locale {
            Locale::En => en,
            Locale::Uk => uk,
        }
    }

    /// C `chest_trap`: `pline("But luckily the %s!", msg)`.
    pub fn but_luckily(what: LuckyTrap, locale: Locale) -> &'static str {
        match (locale, what) {
            (Locale::En, LuckyTrap::Dud) => "But luckily the explosive charge is a dud!",
            (Locale::En, LuckyTrap::Grounded) => "But luckily the electric charge is grounded!",
            (Locale::En, LuckyTrap::FizzlesOut) => "But luckily the flame fizzles out!",
            (Locale::En, LuckyTrap::NeedleMisses) => "But luckily the poisoned needle misses!",
            (Locale::En, LuckyTrap::GasBlowsAway) => "But luckily the gas cloud blows away!",
            (Locale::Uk, LuckyTrap::Dud) => "Та на щастя, вибухівка не спрацьовує!",
            (Locale::Uk, LuckyTrap::Grounded) => "Та на щастя, електричний заряд іде в землю!",
            (Locale::Uk, LuckyTrap::FizzlesOut) => "Та на щастя, полум'я гасне!",
            (Locale::Uk, LuckyTrap::NeedleMisses) => "Та на щастя, отруйна голка вас минає!",
            (Locale::Uk, LuckyTrap::GasBlowsAway) => "Та на щастя, хмару газу здуває!",
        }
    }

    /// C `chest_trap`: the verb of `Tobjnam(obj, "explode")`.
    pub fn box_explodes(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "explode",
            Locale::Uk => "вибухає",
        }
    }

    /// C `chest_trap`: the explosion's cost, to a hero outside the shop.
    pub fn caused_damage_worth(loss: i64, unit: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You caused {loss} {unit} worth of damage!"),
            Locale::Uk => format!("Ви завдали збитків на {loss} {unit}!"),
        }
    }

    /// C `chest_trap`: the poison gas, out of the box by its name.
    pub fn noxious_gas_from(the_box: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("A cloud of noxious gas billows from {the_box}."),
            Locale::Uk => format!("Звідси валить хмара отруйного газу: {the_box}."),
        }
    }

    /// C `chest_trap`: the gas that stuns.
    pub fn gas_billows_from(look: GasLook, the_box: &str, locale: Locale) -> String {
        let (en, uk) = look.text();
        match locale {
            Locale::En => format!("A cloud of {en} gas billows from {the_box}."),
            Locale::Uk => format!("Звідси валить хмара {uk} газу: {the_box}."),
        }
    }

    /// C `chest_trap`: `You_feel("a needle prick your %s.")`.
    pub fn needle_pricks(part: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You feel a needle prick your {part}."),
            Locale::Uk => "Ви відчуваєте укол голки.".into(),
        }
    }

    /// C `chest_trap`: `You("%s%s...")`, by `stagger`; `dizzy` is whether
    /// she is blind, `None` for one who resists hallucination.
    pub fn stagger_from_gas(verb: &str, dizzy: Option<bool>, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let and = match dizzy {
                    None => "",
                    Some(true) => " and get dizzy",
                    Some(false) => " and your vision blurs",
                };
                format!("You {verb}{and}...")
            }
            Locale::Uk => match dizzy {
                None => "Ви хитаєтеся...".into(),
                Some(true) => "Ви хитаєтеся, і голова йде обертом...".into(),
                Some(false) => "Ви хитаєтеся, і в очах усе пливе...".into(),
            },
        }
    }

    /// C `untrap_box`: a trap found, or known before (`known`).
    pub fn trap_on_box(the_box: &str, known: bool, locale: Locale) -> String {
        match (locale, known) {
            (Locale::En, false) => format!("You find a trap on {the_box}!"),
            (Locale::En, true) => format!("There's a trap on {the_box}."),
            (Locale::Uk, false) => format!("Ви знаходите пастку: {the_box}!"),
            (Locale::Uk, true) => format!("Тут пастка: {the_box}."),
        }
    }

    /// C `untrap_box`: `You("know %s is not trapped.")`.
    pub fn know_box_not_trapped(the_box: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You know {the_box} is not trapped."),
            Locale::Uk => format!("Ви знаєте, що пастки тут немає: {the_box}."),
        }
    }

    /// C `untrap_box`: `You("find no traps on %s.")`.
    pub fn no_traps_on_box(the_box: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You find no traps on {the_box}."),
            Locale::Uk => format!("Ви не знаходите пасток: {the_box}."),
        }
    }

    /// C `disarm_box`: `pline("That %s was not trapped.")`.
    pub fn box_was_not_trapped(a_box: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("That {a_box} was not trapped."),
            Locale::Uk => format!("Пастки не було: {a_box}."),
        }
    }

    /// C `untrap_box` and `untrap`: `ynq("Disarm it?")`.
    pub fn disarm_it_question(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Disarm it?",
            Locale::Uk => "Знешкодити її?",
        }
    }

    /// C `untrap`'s question of a box: `safe_qbuf`'s prefix, suffix and last
    /// resort. `known` is a trap she knows of; C forgets its question mark.
    pub fn untrap_box_question(
        known: bool,
        locale: Locale,
    ) -> (&'static str, &'static str, &'static str) {
        match (locale, known) {
            (Locale::En, true) => ("Disarm this ", "", "a box"),
            (Locale::En, false) => ("There is ", " here.  Check it for traps?", "a box"),
            (Locale::Uk, true) => ("Знешкодити пастку: ", "?", "ящик"),
            (Locale::Uk, false) => ("Тут ", ".  Перевірити на пастки?", "ящик"),
        }
    }
}
