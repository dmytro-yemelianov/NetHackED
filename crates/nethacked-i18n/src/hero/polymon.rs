//! The lines of a new form and of the armor that does not fit it
//! (C polyself.c `polymon`, `break_armor`, `drop_weapon`).
use crate::equipment::surface_to_uk;
use crate::equipment::wear::wear_word_uk;
use crate::grammar::an;
use crate::{capitalize_first, t_monster, Messages};
use nethacked_types::Locale;

/// A line of `polymon`, `break_armor` or `drop_weapon`; the words are C's
/// own simple names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormLine<'a> {
    /// The kind is genocided.
    Ish(&'a str),
    TurnToStone,
    NoLongerPetrifying,
    NoLongerSick,
    SlimeBurnsAway,
    /// The named engulfer cannot hold an unsolid hero.
    CannotContain(&'a str),
    LosesGrip(&'a str),
    RockNoLongerTraps,
    BallNoLongerBound,
    LavaSoothes(&'a str),
    SlipOutOfChain,
    SlipFreeOfBall,
    NoLongerStuck {
        web: bool,
    },
    OrientOnWeb,
    BreakOut,
    CloakTears(&'a str),
    KnotPulled(&'a str),
    ClaspBreaks(&'a str),
    ShirtRips,
    ArmorFalls,
    CloakFalls(&'a str),
    ShrinkOutOf(&'a str),
    SeepThroughShirt,
    TooSmallForShirt,
    /// One horn or more pierce the named helmet.
    HornsPierce(bool, &'a str),
    HelmetFalls(&'a str, &'a str),
    DropGloves {
        weapon: bool,
    },
    ShieldLost,
    BootsFallAway,
    BootsOff {
        slide: bool,
    },
    EyewearFalls(&'a str),
    MustDrop {
        drop: bool,
        which: &'a str,
    },
}

fn en(line: FormLine<'_>) -> String {
    use FormLine::*;
    match line {
        Ish(kind) => format!("You feel rather {kind}-ish."),
        TurnToStone => "You turn to stone!".into(),
        NoLongerPetrifying => "You no longer seem to be petrifying.".into(),
        NoLongerSick => "You no longer feel sick.".into(),
        SlimeBurnsAway => "The slime burns away!".into(),
        CannotContain(who) => format!("{who} can no longer contain you."),
        LosesGrip(who) => format!("{who} loses its grip on you."),
        RockNoLongerTraps => "The rock seems to no longer trap you.".into(),
        BallNoLongerBound => "The buried ball is no longer bound to you.".into(),
        LavaSoothes(lava) => format!("The {lava} now feels soothing."),
        SlipOutOfChain => "You slip out of the iron chain.".into(),
        SlipFreeOfBall => "You slip free of the buried ball and chain.".into(),
        NoLongerStuck { web } => {
            let trap = if web { "web" } else { "bear trap" };
            format!("You are no longer stuck in the {trap}.")
        }
        OrientOnWeb => "You orient yourself on the web.".into(),
        BreakOut => "You break out of your armor!".into(),
        CloakTears(cloak) => format!("Your {cloak} tears apart!"),
        KnotPulled(cloak) => format!("The knot on your {cloak} is pulled apart!"),
        ClaspBreaks(cloak) => format!("The clasp on your {cloak} breaks open!"),
        ShirtRips => "Your shirt rips to shreds!".into(),
        ArmorFalls => "Your armor falls around you!".into(),
        CloakFalls(cloak) => format!("Your {cloak} falls, unsupported!"),
        ShrinkOutOf(cloak) => format!("You shrink out of your {cloak}!"),
        SeepThroughShirt => "You seep right through your shirt!".into(),
        TooSmallForShirt => "You become much too small for your shirt!".into(),
        HornsPierce(true, helmet) => format!("Your horn pierces through {helmet}."),
        HornsPierce(false, helmet) => format!("Your horns pierce through {helmet}."),
        HelmetFalls(helmet, surface) => format!("Your {helmet} falls to the {surface}!"),
        DropGloves { weapon } => {
            let too = if weapon { " and weapon" } else { "" };
            format!("You drop your gloves{too}!")
        }
        ShieldLost => "You can no longer hold your shield!".into(),
        BootsFallAway => "Your boots fall away!".into(),
        BootsOff { slide: true } => "Your boots slide off your feet!".into(),
        BootsOff { slide: false } => "Your boots are pushed off your feet!".into(),
        EyewearFalls(what) => {
            format!(
                "Your {what} {} off!",
                crate::grammar::vtense(Some(what), "fall")
            )
        }
        MustDrop { drop, which } => {
            let what = if drop { "drop" } else { "release" };
            // C the_your[!!strncmp(which, "corpse", 6)]
            let whose = if which.starts_with("corpse") {
                "the"
            } else {
                "your"
            };
            format!("You find you must {what} {whose} {which}!")
        }
    }
}

fn uk(line: FormLine<'_>) -> String {
    use FormLine::*;
    let word = |en| wear_word_uk(en);
    match line {
        Ish(kind) => format!(
            "Ви почуваєтеся трохи схожими на: {}.",
            t_monster(kind, Locale::Uk)
        ),
        TurnToStone => "Ви перетворюєтеся на камінь!".into(),
        NoLongerPetrifying => "Здається, ви більше не кам'янієте.".into(),
        NoLongerSick => "Ви більше не почуваєтеся хворими.".into(),
        SlimeBurnsAway => "Слиз згорає!".into(),
        CannotContain(who) => format!("{who} більше не може втримати вас у собі."),
        LosesGrip(who) => format!("{who} більше не тримає вас."),
        RockNoLongerTraps => "Здається, камінь більше не тримає вас.".into(),
        BallNoLongerBound => "Закопана куля більше не прикута до вас.".into(),
        LavaSoothes(_) => "Лава тепер приємно гріє.".into(),
        SlipOutOfChain => "Ви вислизаєте із залізного ланцюга.".into(),
        SlipFreeOfBall => "Ви звільняєтеся від закопаної кулі з ланцюгом.".into(),
        NoLongerStuck { web: true } => "Ви більше не заплутані в павутинні.".into(),
        NoLongerStuck { web: false } => "Ви більше не затиснуті в капкані.".into(),
        OrientOnWeb => "Ви призвичаюєтеся до павутиння.".into(),
        BreakOut => "Ви розриваєте свій обладунок!".into(),
        CloakTears(cloak) => format!("{}: тканина розривається!", capitalize_first(word(cloak))),
        KnotPulled(cloak) => format!("{}: вузол розв'язується!", capitalize_first(word(cloak))),
        ClaspBreaks(cloak) => format!("{}: застібка ламається!", capitalize_first(word(cloak))),
        ShirtRips => "Ваша сорочка рветься на шматки!".into(),
        ArmorFalls => "Ваш обладунок спадає з вас!".into(),
        CloakFalls(cloak) => format!(
            "{} спадає, бо триматися йому нема на чому!",
            capitalize_first(word(cloak))
        ),
        ShrinkOutOf(cloak) => format!("Ви стаєте замалі, і {} спадає з вас!", word(cloak)),
        SeepThroughShirt => "Ви просочуєтеся крізь свою сорочку!".into(),
        TooSmallForShirt => "Ви стаєте замалі для своєї сорочки!".into(),
        HornsPierce(true, helmet) => format!("Ваш ріг протикає {helmet}."),
        HornsPierce(false, helmet) => format!("Ваші роги протикають {helmet}."),
        HelmetFalls(helmet, surface) => {
            format!("Ваш {} падає до {}!", word(helmet), surface_to_uk(surface))
        }
        DropGloves { weapon: true } => "Ви впускаєте рукавиці та зброю!".into(),
        DropGloves { weapon: false } => "Ви впускаєте рукавиці!".into(),
        ShieldLost => "Ви більше не можете тримати щит!".into(),
        BootsFallAway => "Ваші чоботи спадають!".into(),
        BootsOff { slide: true } => "Ваші чоботи зісковзують із ніг!".into(),
        BootsOff { slide: false } => "Ваші чоботи злітають із ніг!".into(),
        EyewearFalls(what) => format!("З вас спадає: {what}!"),
        MustDrop { drop: true, which } => format!("Ви змушені впустити: {}!", word(which)),
        MustDrop { drop: false, which } => {
            format!("Ви змушені випустити з рук: {}!", word(which))
        }
    }
}

/// What C `polymon` tells about `#monster` and `#sit`, in Ukrainian.
fn use_uk(what: &str) -> &'static str {
    match what {
        "use your breath weapon" => "дихнути на ворога",
        "spit venom" => "плюнути отрутою",
        "remove an iron ball" => "зняти залізну кулю",
        "gaze at monsters" => "глянути на чудовиськ",
        "hide or to spin a web" => "сховатися чи сплести павутиння",
        "hide" => "сховатися",
        "spin a web" => "сплести павутиння",
        "summon help" => "покликати на поміч",
        "multiply in a fountain" => "розмножитися у фонтані",
        "use your horn" => "скористатися рогом",
        "emit a mental blast" => "вдарити думкою",
        "shriek" => "верещати",
        "change shape" => "змінити подобу",
        "spawn in the water" => "відкласти ікру у воді",
        _ => "відкласти яйце",
    }
}

impl Messages {
    /// A line of a new form.
    pub fn form_line(line: FormLine<'_>, locale: Locale) -> String {
        match locale {
            Locale::En => en(line),
            Locale::Uk => uk(line),
        }
    }

    /// C `polymon`: "You turn into a female dwarf!", "You feel like a new
    /// orc!"; `sex` is the word of a changed sex, `new` the kind she was.
    // C: polyself.c polymon
    pub fn turn_into(kind: &str, sex: Option<bool>, new: bool, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let sex = sex.map_or("", |female| if female { "female " } else { "male " });
                let what = an(&format!("{}{sex}{kind}", if new { "new " } else { "" }));
                format!(
                    "You {} {what}!",
                    if new { "feel like" } else { "turn into" }
                )
            }
            Locale::Uk => {
                let sex = sex.map_or("", |female| {
                    if female {
                        " (самиця)"
                    } else {
                        " (самець)"
                    }
                });
                let kind = t_monster(kind, locale);
                if new {
                    format!("Ви мов народилися наново: {kind}{sex}!")
                } else {
                    format!("Ви перетворюєтеся: тепер ви {kind}{sex}!")
                }
            }
        }
    }

    /// C `polymon`'s `use_thec`: "Use the command #monster to hide."
    // C: polyself.c polymon
    pub fn use_the_command(command: &str, what: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Use the command #{command} to {what}."),
            Locale::Uk => format!("Команда #{command} дає змогу {}.", use_uk(what)),
        }
    }
}
