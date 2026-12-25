//! What a monster does or says when the hero chats (card C1: sounds.c `domonnoise`, its
//! `pline_msg`, which follows `Monnam`, and its `verbl_msg`, which `verbalize` quotes). The
//! animal sounds are `AnimalNoise` (pets).

use nethacked_data::shop_tables::{ARREST_MSG, LAUGH_MSG, VAMPMSG};
use nethacked_types::Locale;

use crate::monnam::{monnam_cap, MonsterView};
use crate::Messages;

/// `domonnoise`'s `pline_msg`: what the monster does, after its name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum MonDoes {
    WhispersMoon,
    Groans,
    Shrieks,
    ImitatesYou,
    /// `laugh_msg[i]`.
    Laughs(usize),
    Mumbles,
    Grunts,
    Gurgles,
    ComplainsMutton,
    FeeFie,
    ThreatensYou,
    WantsNothing,
    Moans,
    AsksPotion,
    CursesOrcs,
    TalksMining,
    TalksSpellcraft,
    DiscussesHunting,
    ComplainsConditions,
    AsksOneRing,
    SpelunkerToday,
    DiscussesExploration,
    ComesOnToYou,
    CajolesYou,
    MuttersCantrip,
    ReadsSandman,
}

impl MonDoes {
    fn words(self, locale: Locale) -> &'static str {
        let (en, uk) = self.pair();
        match locale {
            Locale::En => en,
            Locale::Uk => uk,
        }
    }

    /// The noises, a threat, and a humanoid that wants nothing to do with the hero.
    fn pair(self) -> (&'static str, &'static str) {
        use MonDoes::*;
        match self {
            WhispersMoon => (
                "whispers inaudibly.  All you can make out is \"moon\".",
                "нечутно шепоче.  Усе, що вдається розібрати: \"місяць\".",
            ),
            Groans => ("groans.", "стогне."),
            Shrieks => ("shrieks.", "верещить."),
            ImitatesYou => ("imitates you.", "передражнює вас."),
            Laughs(i) => (
                LAUGH_MSG[i],
                ["хихикає.", "посміюється.", "хмикає.", "сміється."][i],
            ),
            Mumbles => ("mumbles incomprehensibly.", "незрозуміло бурмоче."),
            Grunts => ("grunts.", "рохкає."),
            Gurgles => ("gurgles.", "булькоче."),
            ComplainsMutton => (
                "complains about a diet of mutton.",
                "скаржиться на баранячу дієту.",
            ),
            FeeFie => (
                "shouts \"Fee Fie Foe Foo!\" and guffaws.",
                "вигукує \"Фі-фай-фо-фам!\" і регоче.",
            ),
            ThreatensYou => ("threatens you.", "погрожує вам."),
            WantsNothing => (
                "wants nothing to do with you.",
                "не хоче мати з вами нічого спільного.",
            ),
            _ => self.talk_pair(),
        }
    }

    /// What a peaceful humanoid, a seducer, a spellcaster and Death do.
    fn talk_pair(self) -> (&'static str, &'static str) {
        use MonDoes::*;
        match self {
            Moans => ("moans.", "охає."),
            AsksPotion => ("asks for a potion of healing.", "просить зілля зцілення."),
            CursesOrcs => ("curses orcs.", "проклинає орків."),
            TalksMining => ("talks about mining.", "розповідає про гірничу справу."),
            TalksSpellcraft => ("talks about spellcraft.", "розповідає про чаклунство."),
            DiscussesHunting => ("discusses hunting.", "міркує про полювання."),
            ComplainsConditions => (
                "complains about unpleasant dungeon conditions.",
                "скаржиться на неприємні умови в підземеллі.",
            ),
            AsksOneRing => (
                "asks you about the One Ring.",
                "розпитує вас про Єдиний Перстень.",
            ),
            SpelunkerToday => (
                "describes a recent article in \"Spelunker Today\" magazine.",
                "переказує свіжу статтю з журналу \"Spelunker Today\".",
            ),
            DiscussesExploration => (
                "discusses dungeon exploration.",
                "міркує про дослідження підземель.",
            ),
            ComesOnToYou => ("comes on to you.", "заграває з вами."),
            CajolesYou => ("cajoles you.", "умовляє вас."),
            MuttersCantrip => ("seems to mutter a cantrip.", "ніби бурмоче замовляння."),
            _ => (
                "is busy reading a copy of Sandman #8.",
                "захоплено читає примірник Sandman #8.",
            ),
        }
    }
}

/// `domonnoise`'s `verbl_msg`: what the monster says aloud.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum MonSays {
    /// A tame vampire to a kindred hero, by night or by day.
    GoodTimeMaster {
        night: bool,
    },
    /// A tame vampire's craving: `child` of the night, at midnight or by night.
    Craving {
        child: bool,
        midnight: bool,
        night: bool,
    },
    GoodFeeding {
        female: bool,
    },
    NiceToHearYou,
    OnlyPotions,
    HuntingGround,
    SilverSheen {
        young: bool,
    },
    /// `vampmsg[0]` with the hero's blood.
    SuckYourBlood(&'static str),
    /// `vampmsg[1]` with `an()` of what she is.
    ComeAfter(String),
    /// "15 minutes could save you 15 %s." with `currency(15)`.
    FifteenMinutes(String),
    OutOfWishes,
    ImFree,
    TeachYou,
    GetMeOut,
    Huh,
    What,
    Eh,
    CantSee,
    Trapped,
    Hungry,
    PhaseOne,
    PhaseThree,
    ManyEnter,
    Aloha,
    HelloSailor,
    JustTheFacts {
        female: bool,
    },
    /// `arrest_msg[i]`.
    Arrest(usize),
    NotTooLate,
    AllDoomed,
    HateThisJob,
    WeaponAway,
    DocCooperate,
    Undress,
    TakeOffShirt,
    Relax,
    DropGold,
    FollowMe,
    /// `soldier_foe_msg[i]`.
    SoldierFoe(usize),
    /// `soldier_pax_msg[i]`.
    SoldierPax(usize),
    War,
}

impl MonSays {
    fn words(&self, locale: Locale) -> String {
        use MonSays::*;
        let en = locale == Locale::En;
        let pick = |e: &str, u: &str| if en { e.to_string() } else { u.to_string() };
        match self {
            GoodTimeMaster { night: true } => {
                pick("Good evening to you Master!", "Доброго вечора, Господарю!")
            }
            GoodTimeMaster { night: false } => pick(
                "Good day to you Master.  Why do we not rest?",
                "Доброго дня, Господарю.  Чому б нам не відпочити?",
            ),
            Craving {
                child,
                midnight,
                night,
            } => craving(*child, *midnight, *night, en),
            GoodFeeding { female: true } => {
                pick("Good feeding sister!", "Смачної трапези, сестро!")
            }
            GoodFeeding { female: false } => {
                pick("Good feeding brother!", "Смачної трапези, брате!")
            }
            NiceToHearYou => pick(
                "How nice to hear you, child of the night!",
                "Як приємно тебе чути, дитя ночі!",
            ),
            OnlyPotions => pick("I only drink... potions.", "Я п'ю лише... зілля."),
            HuntingGround => pick(
                "This is my hunting ground that you dare to prowl!",
                "Це мої мисливські угіддя, якими ти смієш никати!",
            ),
            SilverSheen { young } => silver_sheen(*young, en),
            SuckYourBlood(blood) if en => VAMPMSG[0].replace("%s", blood),
            SuckYourBlood(_) => "Я хочу випити твою кров!".into(),
            ComeAfter(who) if en => VAMPMSG[1].replace("%s", who),
            ComeAfter(_) => "Я прийду по тебе без жалю!".into(),
            FifteenMinutes(cur) if en => format!("15 minutes could save you 15 {cur}."),
            FifteenMinutes(cur) => format!("15 хвилин можуть заощадити вам 15 {cur}."),
            Arrest(i) if en => ARREST_MSG[*i].into(),
            Arrest(i) => arrest_uk(*i).into(),
            SoldierFoe(i) => soldier(*i, false, en).into(),
            SoldierPax(i) => soldier(*i, true, en).into(),
            other => short_line(other, en).into(),
        }
    }
}

fn craving(child: bool, midnight: bool, night: bool, en: bool) -> String {
    let head = match (child, en) {
        (false, _) => "",
        (true, true) => "Child of the night, ",
        (true, false) => "Дитя ночі, ",
    };
    let tail = match (midnight, night, en) {
        (true, _, true) => "I can stand this craving no longer!",
        (false, true, true) => "I beg you, help me satisfy this growing craving!",
        (false, false, true) => "I find myself growing a little weary.",
        (true, _, false) => "я більше не можу терпіти цієї жаги!",
        (false, true, false) => "благаю, допоможи мені вгамувати цю зростаючу жагу!",
        (false, false, false) => "мене охоплює легка втома.",
    };
    let line = format!("{head}{tail}");
    if child || en {
        line
    } else {
        crate::capitalize_first(&line)
    }
}

fn silver_sheen(young: bool, en: bool) -> String {
    match (young, en) {
        (false, true) => "Fool!  Your silver sheen does not frighten me!".into(),
        (true, true) => "Young Fool!  Your silver sheen does not frighten me!".into(),
        (false, false) => "Дурню!  Твій срібний полиск мене не лякає!".into(),
        (true, false) => "Молодий дурню!  Твій срібний полиск мене не лякає!".into(),
    }
}

fn arrest_uk(i: usize) -> &'static str {
    match i {
        0 => "Усе, що ви скажете, може бути використане проти вас.",
        1 => "Ви заарештовані!",
        _ => "Стійте в ім'я Закону!",
    }
}

fn soldier(i: usize, pax: bool, en: bool) -> &'static str {
    match (pax, i, en) {
        (false, 0, true) => "Resistance is useless!",
        (false, 1, true) => "You're dog meat!",
        (false, _, true) => "Surrender!",
        (true, 0, true) => "What lousy pay we're getting here!",
        (true, 1, true) => "The food's not fit for Orcs!",
        (true, _, true) => "My feet hurt, I've been on them all day!",
        (false, 0, false) => "Опір марний!",
        (false, 1, false) => "Ти собаче м'ясо!",
        (false, _, false) => "Здавайся!",
        (true, 0, false) => "Яка ж тут мізерна платня!",
        (true, 1, false) => "Цю їжу й орки не їли б!",
        (true, _, false) => "Ноги болять, я на них цілий день!",
    }
}

/// The lines of `MonSays` that take no argument.
fn short_line(s: &MonSays, en: bool) -> &'static str {
    use MonSays::*;
    let (e, u) = match s {
        OutOfWishes => (
            "Sorry, I'm all out of wishes.",
            "Вибач, бажання в мене скінчилися.",
        ),
        ImFree => ("I'm free!", "Я вільний!"),
        TeachYou => (
            "This will teach you not to disturb me!",
            "Це навчить тебе не турбувати мене!",
        ),
        GetMeOut => ("Get me out of here.", "Витягни мене звідси."),
        Huh => ("Huh?", "Га?"),
        What => ("What?", "Що?"),
        Eh => ("Eh?", "Е?"),
        CantSee => ("I can't see!", "Я нічого не бачу!"),
        Trapped => ("I'm trapped!", "Я в пастці!"),
        Hungry => ("I'm hungry.", "Їсти хочу."),
        PhaseOne => (
            "Phase one, collect underpants.",
            "Фаза перша: зібрати труси.",
        ),
        PhaseThree => ("Phase three, profit!", "Фаза третя: прибуток!"),
        ManyEnter => (
            "Many enter the dungeon, and few return to the sunlit lands.",
            "Багато хто входить у підземелля, і мало хто повертається до осяяних сонцем земель.",
        ),
        Aloha => ("Aloha.", "Алоха."),
        HelloSailor => ("Hello, sailor.", "Привіт, морячку."),
        JustTheFacts { female: true } => ("Just the facts, Ma'am.", "Лише факти, пані."),
        JustTheFacts { female: false } => ("Just the facts, Sir.", "Лише факти, пане."),
        NotTooLate => ("It's not too late.", "Ще не пізно."),
        AllDoomed => ("We're all doomed.", "Ми всі приречені."),
        _ => care_line(s),
    };
    if en {
        e
    } else {
        u
    }
}

/// The lines of a nurse, a guard and a Rider.
fn care_line(s: &MonSays) -> (&'static str, &'static str) {
    use MonSays::*;
    match s {
        HateThisJob => ("I hate this job!", "Ненавиджу цю роботу!"),
        WeaponAway => (
            "Put that weapon away before you hurt someone!",
            "Сховайте зброю, поки нікого не поранили!",
        ),
        DocCooperate => (
            "Doc, I can't help you unless you cooperate.",
            "Докторе, я не зможу вам допомогти, якщо ви не співпрацюватимете.",
        ),
        Undress => (
            "Please undress so I can examine you.",
            "Роздягніться, будь ласка, щоб я могла вас оглянути.",
        ),
        TakeOffShirt => (
            "Take off your shirt, please.",
            "Зніміть сорочку, будь ласка.",
        ),
        Relax => (
            "Relax, this won't hurt a bit.",
            "Розслабтеся, це зовсім не боляче.",
        ),
        DropGold => (
            "Please drop that gold and follow me.",
            "Будь ласка, киньте це золото і йдіть за мною.",
        ),
        FollowMe => ("Please follow me.", "Будь ласка, йдіть за мною."),
        _ => (
            "Who do you think you are, War?",
            "Ти що, думаєш, що ти Війна?",
        ),
    }
}

impl Messages {
    /// sounds.c:1225: "%s %s", `Monnam` and what it does.
    pub fn mon_does(mon: &MonsterView, does: MonDoes, locale: Locale) -> String {
        format!("{} {}", monnam_cap(mon, locale), does.words(locale))
    }

    /// sounds.c:1230-1242: `verbalize1`, the line in double quotes; Death speaks in capital
    /// letters without them.
    pub fn mon_says(says: &MonSays, death: bool, locale: Locale) -> String {
        let words = says.words(locale);
        if death {
            words.to_uppercase()
        } else {
            format!("\"{words}\"")
        }
    }
}
