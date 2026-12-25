//! The lines of a foocubus's seduction (card C2): C mhitu.c `doseduce` and
//! `mayberem`.

use nethacked_types::Locale;

use crate::{capitalize_first, Messages};

/// The English or the Ukrainian line.
fn tr(locale: Locale, en: String, uk: String) -> String {
    match locale {
        Locale::En => en,
        Locale::Uk => uk,
    }
}

/// A line of the night with no argument (mhitu.c:2183-2246).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NightLine {
    Drained,
    DownInTheDumps,
    SensesDulled,
    OutOfShape,
    CuriousFeeling,
    Exhausted,
    FullPotential,
    DoItAgain,
    Educational,
    RestoredToHealth,
}

/// Why the seducer wants a piece off (mayberem, mhitu.c:2337-2349).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TakeOffWhy {
    /// The suit.
    Closer,
    /// The cloak or the shield.
    InTheWay,
    /// The boots.
    RubFeet,
    /// The gloves.
    TooClumsy,
    /// The shirt.
    Massage,
    /// The helmet: her fingers through your hair.
    Hair,
}

/// What `mayberem` calls the hero (mhitu.c:2333).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Endearment {
    Lover,
    Dear,
    Sweetheart,
}

impl Messages {
    /// A line of the night with no argument.
    pub fn night_line(line: NightLine, locale: Locale) -> &'static str {
        let (en, uk) = match line {
            NightLine::Drained => (
                "You feel drained of energy.",
                "Ви відчуваєте, що з вас висмоктали енергію.",
            ),
            NightLine::DownInTheDumps => {
                ("You are down in the dumps.", "Ви зовсім занепали духом.")
            }
            NightLine::SensesDulled => ("Your senses are dulled.", "Ваші чуття притупилися."),
            NightLine::OutOfShape => (
                "You feel out of shape.",
                "Ви відчуваєте, що втратили форму.",
            ),
            NightLine::CuriousFeeling => {
                ("You have a curious feeling...", "У вас дивне відчуття...")
            }
            NightLine::Exhausted => ("You feel exhausted.", "Ви відчуваєте виснаження."),
            NightLine::FullPotential => (
                "You feel raised to your full potential.",
                "Ви відчуваєте, що розкрили весь свій потенціал.",
            ),
            NightLine::DoItAgain => (
                "You feel good enough to do it again.",
                "Ви почуваєтеся досить добре, щоб повторити.",
            ),
            NightLine::Educational => (
                "That was a very educational experience.",
                "Це був дуже повчальний досвід.",
            ),
            NightLine::RestoredToHealth => (
                "You feel restored to health!",
                "Ви відчуваєте, що здоров'я повернулося!",
            ),
        };
        match locale {
            Locale::En => en,
            Locale::Uk => uk,
        }
    }

    /// C `doseduce` (mhitu.c:1995): "%s acts as though %s has got a
    /// %sheadache." with "severe " for a cancelled seducer.
    pub fn acts_headache(who: &str, he: &str, severe: bool, locale: Locale) -> String {
        let who = capitalize_first(who);
        let (en, uk) = if severe {
            ("severe ", "сильно ")
        } else {
            ("", "")
        };
        tr(
            locale,
            format!("{who} acts as though {he} has got a {en}headache."),
            format!("{who} поводиться так, ніби в нього {uk}болить голова."),
        )
    }

    /// C `doseduce` (mhitu.c:2011): the seducer's name when she is not
    /// seen, "She" or "He".
    pub fn seducer_pronoun(fem: bool, locale: Locale) -> &'static str {
        match (locale, fem) {
            (Locale::En, true) => "She",
            (Locale::En, false) => "He",
            (Locale::Uk, true) => "Вона",
            (Locale::Uk, false) => "Він",
        }
    }

    /// C `doseduce` (mhitu.c:2001): "%s seems dismayed at your lack of
    /// response."
    pub fn dismayed_at_you(who: &str, locale: Locale) -> String {
        let who = capitalize_first(who);
        tr(
            locale,
            format!("{who} seems dismayed at your lack of response."),
            format!("{who}, здається, засмучений вашою байдужістю."),
        )
    }

    /// C `doseduce` (mhitu.c:2006, :2008): "Someone caresses you...", or
    /// "You feel very attracted to %s." when it is seen.
    pub fn caresses_you(who: Option<&str>, locale: Locale) -> String {
        match who {
            None => tr(
                locale,
                "Someone caresses you...".into(),
                "Хтось пестить вас...".into(),
            ),
            Some(who) => tr(
                locale,
                format!("You feel very attracted to {who}."),
                format!("Вас дуже вабить {who}."),
            ),
        }
    }

    /// C `doseduce` (mhitu.c:2033, 2064): her question about a ring, as
    /// `safe_qbuf`'s prefix and suffix around its name, and the name of last
    /// resort. The Ukrainian question names the ring after a feminine noun,
    /// so that the ring's own gender never has to agree with it.
    pub fn ring_looks_pretty(
        wear: bool,
        locale: Locale,
    ) -> (&'static str, &'static str, &'static str) {
        match (locale, wear) {
            (Locale::En, false) => ("\"That ", " looks pretty.  May I have it?\"", "ring"),
            (Locale::En, true) => (
                "\"That ",
                " looks pretty.  Would you wear it for me?\"",
                "ring",
            ),
            (Locale::Uk, false) => ("\"Яка гарна річ: ", ".  Можна мені її?\"", "каблучка"),
            (Locale::Uk, true) => (
                "\"Яка гарна річ: ",
                ".  Чи вдягнете ви її для мене?\"",
                "каблучка",
            ),
        }
    }

    /// C `doseduce` (mhitu.c:2041): "%s decides she'd like %s, and takes it."
    pub fn takes_the_ring(who: &str, ring: &str, locale: Locale) -> String {
        tr(
            locale,
            format!("{who} decides she'd like {ring}, and takes it."),
            format!("{who} вирішує, що {ring} їй до вподоби, і забирає."),
        )
    }

    /// C `doseduce` (mhitu.c:2076-2077): "%s decides you'd look prettier
    /// wearing %s," then "and puts it on your finger."
    pub fn prettier_wearing(who: &str, ring: &str, locale: Locale) -> [String; 2] {
        [
            tr(
                locale,
                format!("{who} decides you'd look prettier wearing {ring},"),
                format!("{who} вирішує, що вам личитиме {ring},"),
            ),
            tr(
                locale,
                "and puts it on your finger.".into(),
                "і надягає його вам на палець.".into(),
            ),
        ]
    }

    /// C `doseduce` (mhitu.c:2081, :2085): "%s puts %s on your right %s." or
    /// left.
    pub fn puts_ring_on(who: &str, ring: &str, right: bool, hand: &str, locale: Locale) -> String {
        let (en, uk) = if right {
            ("right", "праву")
        } else {
            ("left", "ліву")
        };
        tr(
            locale,
            format!("{who} puts {ring} on your {en} {hand}."),
            format!("{who} надягає {ring} вам на {uk} руку."),
        )
    }

    /// C `doseduce` (mhitu.c:2093, :2102): "%s replaces %s with %s."
    pub fn replaces_ring(who: &str, old: &str, ring: &str, locale: Locale) -> String {
        tr(
            locale,
            format!("{who} replaces {old} with {ring}."),
            format!("{who} замінює {old} на {ring}."),
        )
    }

    /// C `doseduce` (mhitu.c:2114): "%s %s%s." of the murmur.
    pub fn murmurs(who: &str, deaf: bool, naked: bool, locale: Locale) -> String {
        let (en, uk) = match (deaf, naked) {
            (true, _) => (
                "seems to murmur into your ear",
                "ніби щось шепоче вам на вухо",
            ),
            (false, true) => (
                "murmurs sweet nothings into your ear",
                "шепоче вам на вухо солодкі дурниці",
            ),
            (false, false) => ("murmurs in your ear", "шепоче вам на вухо"),
        };
        let (en2, uk2) = if naked {
            ("", "")
        } else {
            (
                ", while helping you undress",
                ", допомагаючи вам роздягтися",
            )
        };
        tr(
            locale,
            format!("{who} {en}{en2}."),
            format!("{who} {uk}{uk2}."),
        )
    }

    /// C `doseduce` (mhitu.c:2141), spoken: "You're such a %s; I wish..."
    pub fn such_a_pity(female: bool, locale: Locale) -> String {
        let (en, uk) = if female {
            ("sweet lady", "мила пані")
        } else {
            ("nice guy", "славний хлопець")
        };
        tr(
            locale,
            format!("\"You're such a {en}; I wish...\""),
            format!("\"Ви така {uk}; якби ж то...\""),
        )
    }

    /// C `doseduce` on 29 February, spoken: `gloves` she has to give.
    // C: mhitu.c doseduce
    pub fn you_owe_me(gloves: Option<&str>, locale: Locale) -> String {
        let (en, uk) = match gloves {
            Some(g) => (
                format!("{g} and eleven more pairs of gloves"),
                format!("{g} і ще одинадцять пар рукавичок"),
            ),
            None => (
                "twelve pairs of gloves".into(),
                "дванадцять пар рукавичок".into(),
            ),
        };
        tr(
            locale,
            format!("\"Well, then you owe me {en}!\""),
            format!("\"Що ж, тоді з вас {uk}!\""),
        )
    }

    /// C `doseduce` (mhitu.c:2157): "%s appears to sigh."
    pub fn appears_to_sigh(who: &str, locale: Locale) -> String {
        let who = capitalize_first(who);
        tr(
            locale,
            format!("{who} appears to sigh."),
            format!("{who}, здається, зітхає."),
        )
    }

    /// C `doseduce` (mhitu.c:2169): "Time stands still while you and %s lie
    /// in each other's arms..."
    pub fn time_stands_still(who: &str, locale: Locale) -> String {
        tr(
            locale,
            format!("Time stands still while you and {who} lie in each other's arms..."),
            format!("Час зупиняється, поки ви з {who} лежите в обіймах одне одного..."),
        )
    }

    /// C `doseduce` (mhitu.c:2180, :2226): "%s seems to have enjoyed it more
    /// than you...", or "You seem to have enjoyed it more than %s...".
    pub fn enjoyed_more(who: &str, you_more: bool, locale: Locale) -> String {
        match you_more {
            false => {
                let who = capitalize_first(who);
                tr(
                    locale,
                    format!("{who} seems to have enjoyed it more than you..."),
                    format!("{who}, здається, отримав більше задоволення, ніж ви..."),
                )
            }
            true => tr(
                locale,
                format!("You seem to have enjoyed it more than {who}..."),
                format!("Здається, ви отримали більше задоволення, ніж {who}..."),
            ),
        }
    }

    /// C `doseduce` (mhitu.c:2240): "You will always remember %s..."
    pub fn always_remember(who: &str, locale: Locale) -> String {
        tr(
            locale,
            format!("You will always remember {who}..."),
            format!("Ви завжди пам'ятатимете {who}..."),
        )
    }

    /// C `doseduce` (mhitu.c:2266): "%s demands that you pay %s, but you
    /// refuse..."
    pub fn demands_pay(who: &str, him: &str, locale: Locale) -> String {
        let who = capitalize_first(who);
        tr(
            locale,
            format!("{who} demands that you pay {him}, but you refuse..."),
            format!("{who} вимагає плати, але ви відмовляєтеся..."),
        )
    }

    /// C `doseduce` (mhitu.c:2269): "%s tries to take your gold, but
    /// fails..." of a leprechaun hero.
    pub fn fails_to_take_gold(who: &str, locale: Locale) -> String {
        let who = capitalize_first(who);
        tr(
            locale,
            format!("{who} tries to take your gold, but fails..."),
            format!("{who} намагається забрати ваше золото, але марно..."),
        )
    }

    /// C `doseduce` (mhitu.c:2286, :2288): "\"It's on the house!\"", or for
    /// a deaf hero "No charge."
    pub fn on_the_house(deaf: bool, locale: Locale) -> &'static str {
        match (locale, deaf) {
            (Locale::En, false) => "\"It's on the house!\"",
            (Locale::En, true) => "No charge.",
            (Locale::Uk, false) => "\"За рахунок закладу!\"",
            (Locale::Uk, true) => "Безкоштовно.",
        }
    }

    /// C `doseduce` (mhitu.c:2291): "%s takes %ld %s for services rendered!"
    pub fn takes_for_services(who: &str, cost: i64, cur: &str, locale: Locale) -> String {
        let who = capitalize_first(who);
        tr(
            locale,
            format!("{who} takes {cost} {cur} for services rendered!"),
            format!("{who} бере {cost} {cur} за надані послуги!"),
        )
    }

    /// C `mayberem` (mhitu.c:2324): "%s takes off your %s."
    pub fn takes_off_your(who: &str, what: &str, locale: Locale) -> String {
        tr(
            locale,
            format!("{who} takes off your {what}."),
            format!("{who} знімає з вас {what}."),
        )
    }

    /// C `mayberem` (mhitu.c:2332): "\"Shall I remove your %s, %s?\""
    pub fn shall_i_remove(what: &str, dear: Endearment, locale: Locale) -> String {
        let (en, uk) = match dear {
            Endearment::Lover => ("lover", "коханий"),
            Endearment::Dear => ("dear", "любий"),
            Endearment::Sweetheart => ("sweetheart", "серденько"),
        };
        tr(
            locale,
            format!("\"Shall I remove your {what}, {en}?\""),
            format!("\"Зняти з тебе {what}, {uk}?\""),
        )
    }

    /// C `mayberem` (mhitu.c:2337), spoken: "Take off your %s; %s."
    pub fn take_off_your(what: &str, why: TakeOffWhy, hair: &str, locale: Locale) -> String {
        let (en, uk) = match why {
            TakeOffWhy::Closer => (
                "let's get a little closer".to_string(),
                "станьмо трохи ближчими".to_string(),
            ),
            TakeOffWhy::InTheWay => ("it's in the way".into(), "воно заважає".into()),
            TakeOffWhy::RubFeet => (
                "let me rub your feet".into(),
                "дай я розітру тобі ноги".into(),
            ),
            TakeOffWhy::TooClumsy => ("they're too clumsy".into(), "вони надто незграбні".into()),
            TakeOffWhy::Massage => (
                "let me massage you".into(),
                "дай я зроблю тобі масаж".into(),
            ),
            TakeOffWhy::Hair => (
                format!("let me run my fingers through your {hair}"),
                "дай я пропущу пальці крізь твоє волосся".into(),
            ),
        };
        tr(
            locale,
            format!("\"Take off your {what}; {en}.\""),
            format!("\"Зніми {what}; {uk}.\""),
        )
    }
}
