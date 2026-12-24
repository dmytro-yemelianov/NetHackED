//! The lines of the hero's spells (C spell.c, timeout.c, zap.c).

use nethacked_types::Locale;

use super::pick;
use crate::Messages;

/// Why a spell is not cast, or what its caster is told before it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CasterLine {
    NoSpells,
    Stunned,
    NoChant,
    ArmsNotFree,
    Twisted,
    Nightmares,
    Strain,
    Difficulty,
    Faint,
    Fading,
    Hungry,
    Weak,
    Fails,
    NoEnergy,
    NoEnergyYet,
    NoEnergyAnymore,
}

/// Where a skilled caster's ball does not go, and what else becomes of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThrowLine {
    ThisWeather,
    WaitForSun,
    TooFar,
    CutShort,
    NoLock,
}

impl CasterLine {
    /// The lines of a spell she half remembers.
    fn of_memory(self) -> Option<(&'static str, &'static str)> {
        use CasterLine as C;
        Some(match self {
            C::Twisted => (
                "Your knowledge of this spell is twisted.",
                "Ваше знання цього закляття спотворене.",
            ),
            C::Nightmares => (
                "It invokes nightmarish images in your mind...",
                "Воно викликає у вашій уяві жахливі образи...",
            ),
            C::Strain => (
                "You strain to recall the spell.",
                "Ви насилу пригадуєте закляття.",
            ),
            C::Difficulty => (
                "You have difficulty remembering the spell.",
                "Вам важко пригадати закляття.",
            ),
            C::Faint => (
                "Your knowledge of this spell is growing faint.",
                "Ваше знання цього закляття слабшає.",
            ),
            C::Fading => (
                "Your recall of this spell is gradually fading.",
                "Ваша пам'ять про це закляття поволі згасає.",
            ),
            _ => return None,
        })
    }

    fn of_body(self) -> (&'static str, &'static str) {
        use CasterLine as C;
        match self {
            C::NoSpells => (
                "You don't know any spells right now.",
                "Зараз ви не знаєте жодного закляття.",
            ),
            C::Stunned => (
                "You are too impaired to cast a spell.",
                "Ви надто приголомшені, щоб чаклувати.",
            ),
            C::NoChant => (
                "You are unable to chant the incantation.",
                "Ви не можете проказати заклинання.",
            ),
            C::ArmsNotFree => (
                "Your arms are not free to cast!",
                "Ваші руки не вільні для чаклування!",
            ),
            C::Hungry => (
                "You are too hungry to cast that spell.",
                "Ви надто голодні для цього закляття.",
            ),
            C::Weak => (
                "You lack the strength to cast spells.",
                "Вам бракує сили чаклувати.",
            ),
            C::NoEnergy => (
                "You don't have enough energy to cast that spell.",
                "Вам бракує енергії для цього закляття.",
            ),
            C::NoEnergyYet => (
                "You don't have enough energy to cast that spell yet.",
                "Вам поки що бракує енергії для цього закляття.",
            ),
            C::NoEnergyAnymore => (
                "You don't have enough energy to cast that spell anymore.",
                "Вам уже бракує енергії для цього закляття.",
            ),
            _ => (
                "You fail to cast the spell correctly.",
                "Вам не вдається правильно сплести закляття.",
            ),
        }
    }
}

impl Messages {
    /// `getspell`, `rejectcasting` and `spelleffects_check`.
    pub fn caster_line(what: CasterLine, locale: Locale) -> &'static str {
        let (en, uk) = what.of_memory().unwrap_or_else(|| what.of_body());
        pick(locale, en, uk)
    }

    /// `throwspell`.
    pub fn throw_line(what: ThrowLine, locale: Locale) -> &'static str {
        use ThrowLine as T;
        let (en, uk) = match what {
            T::ThisWeather => (
                "You're joking!  In this weather?",
                "Ви жартуєте!  У таку погоду?",
            ),
            T::WaitForSun => (
                "You had better wait for the sun to come out.",
                "Вам краще зачекати, поки вигляне сонце.",
            ),
            T::TooFar => (
                "The spell dissipates over the distance!",
                "Закляття розсіюється на такій відстані!",
            ),
            T::CutShort => ("The spell is cut short!", "Закляття обривається!"),
            T::NoLock => (
                "Your mind fails to lock onto that location!",
                "Ваш розум не може зосередитися на цьому місці!",
            ),
        };
        pick(locale, en, uk)
    }

    /// `spelleffects_check`: the Amulet takes a part of the energy.
    pub fn amulet_drains(feel: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{feel} the amulet draining your energy away."),
            Locale::Uk => "Ви відчуваєте, як амулет висмоктує вашу енергію.".into(),
        }
    }

    /// `cast_chain_lightning`: "%s resists.", of `mon` at the head of a line.
    pub fn resists_shock(mon: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{mon} resists."),
            Locale::Uk => format!("{mon} чинить опір."),
        }
    }

    /// `spelleffects`: no direction was given.
    pub fn energy_is_released(locale: Locale) -> &'static str {
        pick(
            locale,
            "The magical energy is released!",
            "Магічна енергія вивільняється!",
        )
    }

    /// `spelleffects`: the spell of cure sickness, for one who was `sick`.
    pub fn not_ill(sick: bool, locale: Locale) -> &'static str {
        match sick {
            true => pick(locale, "You are no longer ill.", "Ви більше не хворі."),
            false => pick(locale, "You are not ill.", "Ви не хворі."),
        }
    }

    /// `spelleffects`: the slime that the spell of cure sickness ends.
    pub fn slime_disappears(locale: Locale) -> &'static str {
        pick(locale, "The slime disappears!", "Слиз зникає!")
    }

    /// `spelleffects`: a cornuthaum on the caster's `head` blocks clairvoyance.
    pub fn sense_pointy_hat(head: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You sense a pointy hat on top of your {head}."),
            Locale::Uk => "Ви відчуваєте гостроверхий капелюх у себе на голові.".into(),
        }
    }

    /// `seffect_identify` of the spell, for a hero who carries nothing.
    pub fn nothing_to_identify(locale: Locale) -> &'static str {
        pick(
            locale,
            "You're not carrying anything to be identified.",
            "У вас немає нічого, що можна розпізнати.",
        )
    }

    /// `cast_chain_lightning`: the lightning hurts `mon`, whom C names.
    pub fn you_shock(mon: &str, exclam: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You shock {mon}{exclam}"),
            Locale::Uk => format!("Ваша блискавка вражає ціль: {mon}{exclam}"),
        }
    }

    /// `cast_protection`: "The %s around you begins to shimmer with a golden
    /// haze.", with C's word for what is `around` her.
    pub fn haze_shimmers(around: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("The {around} around you begins to shimmer with a golden haze."),
            Locale::Uk => "Усе довкола вас починає мерехтіти золотистим серпанком.".into(),
        }
    }

    /// `cast_protection`: she had the haze already.
    pub fn haze_thickens(locale: Locale) -> &'static str {
        pick(
            locale,
            "The golden haze around you becomes more dense.",
            "Золотистий серпанок довкола вас густішає.",
        )
    }

    /// `cast_protection`: no gain.
    pub fn skin_feels_warm(locale: Locale) -> &'static str {
        pick(
            locale,
            "Your skin feels warm for a moment.",
            "На мить вашій шкірі стає тепло.",
        )
    }

    /// `pick_familiar_pm`.
    pub fn no_familiar(locale: Locale) -> &'static str {
        pick(
            locale,
            "There seems to be nothing available for a familiar.",
            "Схоже, немає нікого, хто міг би стати вашим помічником.",
        )
    }

    /// `nh_timeout`: the spell of protection loses a point; `left`: some is left.
    pub fn haze_dissipates(left: bool, locale: Locale) -> &'static str {
        match left {
            true => pick(
                locale,
                "The golden haze around you becomes less dense.",
                "Золотистий серпанок довкола вас рідшає.",
            ),
            false => pick(
                locale,
                "The golden haze around you disappears.",
                "Золотистий серпанок довкола вас зникає.",
            ),
        }
    }
}
