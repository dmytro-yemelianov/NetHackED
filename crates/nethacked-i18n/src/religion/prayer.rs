//! The lines of a prayer that take no words from the world (pray.c).

use crate::{Locale, Messages};

/// A line of `dopray`, `prayer_done`, `fix_worst_trouble`, `pleased` or `gcrownu`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrayerLine {
    ShimmeringLight,
    FinishPrayer,
    DiabolicalLaughter,
    NothingElseHappens,
    VileCreature,
    WalkNoMore,
    FallingApart,
    MoreLimber,
    SlimeDisappears,
    BreatheAgain,
    Better,
    MuchBetter,
    SurroundingsChange,
    MuchSlimmer,
    ShapeUncertain,
    ChainDisappears,
    TigerInYourTank,
    GoodHealth,
    BackInKansas,
    PlayTheRightTune,
    PleasedWithProgress,
    UseItWisely,
    HandOfElbereth,
    EnvoyOfBalance,
    SwordShines,
    VorpalSword,
    BlackSword,
}

impl PrayerLine {
    /// The line, or the words of the god without their quotes.
    pub fn text(self, locale: Locale) -> &'static str {
        let (en, uk) = match self {
            Self::MoreLimber
            | Self::SlimeDisappears
            | Self::BreatheAgain
            | Self::Better
            | Self::MuchBetter
            | Self::SurroundingsChange
            | Self::MuchSlimmer
            | Self::ShapeUncertain
            | Self::ChainDisappears
            | Self::TigerInYourTank
            | Self::GoodHealth
            | Self::BackInKansas => self.mended(),
            Self::PlayTheRightTune
            | Self::PleasedWithProgress
            | Self::UseItWisely
            | Self::HandOfElbereth
            | Self::EnvoyOfBalance
            | Self::SwordShines
            | Self::VorpalSword
            | Self::BlackSword => self.favored(),
            _ => self.answered(),
        };
        match locale {
            Locale::En => en,
            Locale::Uk => uk,
        }
    }

    /// `dopray` and `prayer_done`.
    fn answered(self) -> (&'static str, &'static str) {
        match self {
            Self::ShimmeringLight => (
                "You are surrounded by a shimmering light.",
                "Вас оточує мерехтливе світло.",
            ),
            Self::FinishPrayer => ("You finish your prayer.", "Ви закінчуєте молитву."),
            Self::DiabolicalLaughter => (
                "diabolical laughter all around you...",
                "диявольський сміх довкола вас...",
            ),
            Self::NothingElseHappens => ("Nothing else happens.", "Більше нічого не стається."),
            Self::VileCreature => (
                "Vile creature, thou durst call upon me?",
                "Мерзенне створіння, ти смієш взивати до мене?",
            ),
            Self::WalkNoMore => (
                "Walk no more, perversion of nature!",
                "Не ходи більше, збоченню природи!",
            ),
            _ => (
                "You feel like you are falling apart.",
                "Ви почуваєтеся так, ніби розпадаєтеся.",
            ),
        }
    }

    /// `fix_worst_trouble`.
    fn mended(self) -> (&'static str, &'static str) {
        match self {
            Self::MoreLimber => ("You feel more limber.", "Ви відчуваєте себе гнучкішими."),
            Self::SlimeDisappears => ("The slime disappears.", "Слиз зникає."),
            Self::BreatheAgain => ("You can breathe again.", "Ви знову можете дихати."),
            Self::Better => ("You feel better.", "Вам краще."),
            Self::MuchBetter => ("You feel much better.", "Вам значно краще."),
            Self::SurroundingsChange => {
                ("Your surroundings change.", "Усе довкола вас змінюється.")
            }
            Self::MuchSlimmer => (
                "You feel much slimmer.",
                "Ви почуваєтеся значно стрункішими.",
            ),
            Self::ShapeUncertain => (
                "Your shape becomes uncertain.",
                "Ваші обриси стають непевними.",
            ),
            Self::ChainDisappears => ("Your chain disappears.", "Ваш ланцюг зникає."),
            Self::TigerInYourTank => ("There's a tiger in your tank.", "У вашому баку тигр."),
            Self::GoodHealth => (
                "You feel in good health again.",
                "Ви знову почуваєтеся здоровими.",
            ),
            _ => (
                "Looks like you are back in Kansas.",
                "Схоже, ви знову в Канзасі.",
            ),
        }
    }

    /// `pleased` and `gcrownu`.
    fn favored(self) -> (&'static str, &'static str) {
        match self {
            Self::PlayTheRightTune => (
                "To enter the castle, thou must play the right tune!",
                "Щоб увійти до замку, ти маєш заграти правильну мелодію!",
            ),
            Self::PleasedWithProgress => (
                "Thou hast pleased me with thy progress,",
                "Ти втішаєш мене своїм поступом,",
            ),
            Self::UseItWisely => (
                "Use it wisely in my name!",
                "Користуйся цим мудро в ім'я моє!",
            ),
            Self::HandOfElbereth => (
                "I crown thee...  The Hand of Elbereth!",
                "Вінчаю тебе...  Рука Елберет!",
            ),
            Self::EnvoyOfBalance => (
                "Thou shalt be my Envoy of Balance!",
                "Ти будеш моїм Посланцем Рівноваги!",
            ),
            Self::SwordShines => (
                "Your sword shines brightly for a moment.",
                "Ваш меч на мить яскраво сяє.",
            ),
            Self::VorpalSword => ("A sword", "Меч"),
            _ => ("A black sword", "Чорний меч"),
        }
    }
}

/// How content the god is (C `pleased`'s two bounds of the record).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Contentment {
    WellPleased,
    Pleased,
    Satisfied,
}

/// The gift of a god pleased with her progress.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProgressGift {
    Telepathy,
    Speed,
    Stealth,
    Protection,
}

impl Messages {
    /// C `verbalize(words)`: spoken words in their quotes.
    // C: pline.c verbalize
    pub fn verbalize(words: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("\"{words}\""),
            Locale::Uk => format!("«{words}»"),
        }
    }

    /// C `can_pray`: "You begin praying to Mitra."
    pub fn begin_praying(god: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You begin praying to {god}."),
            Locale::Uk => format!("Ви починаєте молитися: {god}."),
        }
    }

    /// C `can_pray` of a hero in a demon's form; no neutral god repels her, so C's word is "lawful".
    pub fn praying_is_repugnant(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "The very idea of praying to a lawful god is repugnant to you.",
            Locale::Uk => "Сама думка про молитву до законного божества вам огидна.",
        }
    }

    /// C `prayer_done` of a prayer to Moloch; a deaf hero intuits the laughter.
    pub fn diabolical_laughter(deaf: bool, locale: Locale) -> String {
        let what = PrayerLine::DiabolicalLaughter.text(locale);
        match (locale, deaf) {
            (Locale::En, false) => format!("You hear {what}"),
            (Locale::En, true) => format!("You intuit {what}"),
            (Locale::Uk, false) => format!("Ви чуєте {what}"),
            (Locale::Uk, true) => format!("Ви вгадуєте {what}"),
        }
    }

    /// C `prayer_done` in Gehennom.
    pub fn no_help_in_gehennom(god: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Since you are in Gehennom, {god} can't help you."),
            Locale::Uk => format!("Ви в Геєні, тож {god} не може вам допомогти."),
        }
    }

    /// C `pleased`'s first line.
    pub fn god_is_pleased(god: &str, how: Contentment, halluc: bool, locale: Locale) -> String {
        let (en, uk) = match (how, halluc) {
            (Contentment::WellPleased, true) => ("pleased as punch", "на сьомому небі"),
            (Contentment::WellPleased, false) => ("well-pleased", "дуже вдоволене"),
            (Contentment::Pleased, true) => ("ticklish", "боїться лоскоту"),
            (Contentment::Pleased, false) => ("pleased", "вдоволене"),
            (Contentment::Satisfied, true) => ("full", "наїлося"),
            (Contentment::Satisfied, false) => ("satisfied", "задоволене"),
        };
        match locale {
            Locale::En => format!("You feel that {god} is {en}."),
            Locale::Uk => format!("Ви відчуваєте, що божество {god} {uk}."),
        }
    }

    /// C `pleased` case 3: the god calls her; `human` is her form's.
    pub fn hark(human: bool, locale: Locale) -> &'static str {
        match (locale, human) {
            (Locale::En, true) => "Hark, mortal!",
            (Locale::En, false) => "Hark, creature!",
            (Locale::Uk, true) => "Слухай, смертна душе!",
            (Locale::Uk, false) => "Слухай, створіння!",
        }
    }

    /// C `pleased` case 3, the castle's tune; `you_hear` is `You_hear`'s opening.
    pub fn divine_music(you_hear: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{you_hear} a divine music..."),
            Locale::Uk => format!("{you_hear} божественну музику..."),
        }
    }

    /// C `pleased` case 3: the notes themselves.
    pub fn it_sounds_like(tune: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("It sounds like:  \"{tune}\"."),
            Locale::Uk => format!("Вона звучить так:  «{tune}»."),
        }
    }

    /// C `pleased` case 5.
    pub fn grant_gift(gift: ProgressGift, locale: Locale) -> String {
        let (en, uk) = match gift {
            ProgressGift::Telepathy => ("Telepathy", "Телепатії"),
            ProgressGift::Speed => ("Speed", "Швидкості"),
            ProgressGift::Stealth => ("Stealth", "Скрадливості"),
            ProgressGift::Protection => ("my protection", "мого захисту"),
        };
        match locale {
            Locale::En => format!("\"and thus I grant thee the gift of {en}!\""),
            Locale::Uk => format!("«і тому дарую тобі дар {uk}!»"),
        }
    }

    /// C `gcrownu` of a chaotic hero: whether her weapon steals souls.
    pub fn chosen_for_my_glory(souls: bool, locale: Locale) -> &'static str {
        match (locale, souls) {
            (Locale::En, true) => "Thou art chosen to steal souls for My Glory!",
            (Locale::En, false) => "Thou art chosen to take lives for My Glory!",
            (Locale::Uk, true) => "Тебе обрано красти душі в ім'я Моєї Слави!",
            (Locale::Uk, false) => "Тебе обрано забирати життя в ім'я Моєї Слави!",
        }
    }

    /// C `gcrownu`: Vorpal Blade in her hand; `what` is its `xname`.
    pub fn goes_snicker_snack(what: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Your {what} goes snicker-snack!"),
            Locale::Uk => format!("Ваш {what} робить чик-чирик!"),
        }
    }

    /// C `gcrownu`: Stormbringer in her hand.
    pub fn black_sword_hums(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Your black sword hums ominously!",
            Locale::Uk => "Ваш чорний меч зловісно гуде!",
        }
    }
}
