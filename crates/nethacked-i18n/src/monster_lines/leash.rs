//! The leash and the whistles (C apply.c), and where a leash comes loose.

use crate::grammar::s_suffix;
use crate::{capitalize_first, Locale, Messages};

/// Why a leash is not tied (C `use_leash`, `use_leash_core`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoLeash<'a> {
    /// From inside `who`: a leash not in use, on `who`, on another.
    Inside(&'a str, LeashedTo),
    TooMany,
    Yourself,
    NoCreature,
    /// "You fail to leash something." or "unleash".
    Something {
        tied: bool,
    },
    /// `Monnam` of one that is not tame.
    Wild {
        who: &'a str,
        tied: bool,
    },
    /// `l_monnam`, or `None` for "creature".
    Already(Option<&'a str>),
    FallsOff,
    NoExtremities(&'a str),
    /// `l_monnam` of the long worm, its `tail`, and whether she spots it.
    WontFit {
        who: &'a str,
        tail: bool,
        spotted: bool,
    },
    OtherCreature,
    Cursed,
}

/// What the leash that is applied from inside an engulfer is tied to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeashedTo {
    Nothing,
    Engulfer,
    Another,
}

/// What a leash does to `Monnam`, or on its own (`check_leash` and the ways a
/// pet leaves its leash).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeashLine<'a> {
    /// `mon_nam`.
    Chokes(&'a str),
    Choked(&'a str),
    SnapsLoose(&'a str),
    Pulled,
    /// `Monnam` and "his".
    PullsFree(&'a str, &'a str),
    FallsSlack,
    GoesSlack,
    /// "You feel the leash go slack.", or "a leash" with more than one.
    FeltSlack {
        more: bool,
    },
    MonGoesSlack(&'a str),
    /// `Monnam` and "his".
    BreaksLoose(&'a str, &'a str),
    /// "Her", "His" or "Its".
    ComesLoose {
        humanoid: bool,
        female: bool,
    },
    /// All the leashes, as she is swallowed or as she goes under.
    AllSnap {
        more: bool,
    },
    AllSlip {
        more: bool,
    },
}

/// How a pet holds the hero back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeldByPet {
    Held,
    Jerked,
}

/// The noise of a whistle (C `use_whistle`, `use_magic_whistle`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WhistleLine<'a> {
    Incapable,
    /// `yname` of the whistle, under water.
    Bubbles(&'a str),
    /// The hero's nose.
    Tickles(&'a str),
    Tin {
        shrill: bool,
    },
    CursedMagic {
        underwater: bool,
        deaf: bool,
    },
    Magic {
        sound: MagicSound,
        deaf: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MagicSound {
    Normal,
    HighPitched,
    Strange,
}

/// How many pets a magic whistle moved within, into and out of view, with
/// `y_monnam` of the first of each.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Whistled {
    pub shift: (usize, String),
    pub appear: (usize, String),
    pub disappear: (usize, String),
}

impl Messages {
    // C: apply.c use_leash, use_leash_core
    pub fn no_leash(why: NoLeash, locale: Locale) -> String {
        use NoLeash::*;
        if locale == Locale::Uk {
            return no_leash_uk(why);
        }
        match why {
            Inside(who, LeashedTo::Nothing) => format!("You can't leash {who} from inside."),
            Inside(who, LeashedTo::Engulfer) => format!("You can't unleash {who} from inside."),
            Inside(who, LeashedTo::Another) => {
                format!("You can't unleash anything from inside {who}.")
            }
            TooMany => "You cannot leash any more pets.".into(),
            Yourself => "Leash yourself?  Very funny...".into(),
            NoCreature => "There is no creature there.".into(),
            Something { tied: false } => "You fail to leash something.".into(),
            Something { tied: true } => "You fail to unleash something.".into(),
            Wild { who, tied: false } => format!("{who} cannot be leashed!"),
            Wild { who, tied: true } => format!("{who} is not leashed!"),
            Already(who) => format!("This {} is already leashed.", who.unwrap_or("creature")),
            FallsOff => "The leash would just fall off.".into(),
            NoExtremities(who) => format!("{who} has no extremities the leash would fit."),
            WontFit { who, tail, spotted } => {
                let your = if spotted { "your " } else { "" };
                match tail {
                    true => format!("The leash won't fit onto {your}{} tail.", s_suffix(who)),
                    false => format!("The leash won't fit onto {your}{who}."),
                }
            }
            OtherCreature => "This leash is not attached to that creature.".into(),
            Cursed => "The leash would not come off!".into(),
        }
    }

    /// The leash is on (`tie`) or off; `who` is `l_monnam`.
    // C: apply.c use_leash_core
    pub fn leash_changes(who: &str, tie: bool, spotted: bool, locale: Locale) -> String {
        let your = if spotted { "your " } else { "" };
        match (locale, tie) {
            (Locale::En, true) => format!("You slip the leash around {your}{who}."),
            (Locale::En, false) => format!("You remove the leash from {your}{who}."),
            (Locale::Uk, true) => format!("Ви надягаєте повідець: {who}."),
            (Locale::Uk, false) => format!("Ви знімаєте повідець: {who}."),
        }
    }

    // C: apply.c m_unleash, mleashed_next2u, check_leash; dog.c keepdogs; dogmove.c dog_starve,
    // dog_move; mhitm.c explmm; mhitu.c gulpmu; trap.c drown; teleport.c teleport_pet
    pub fn leash_line(line: LeashLine, locale: Locale) -> String {
        use LeashLine::*;
        if locale == Locale::Uk {
            return leash_line_uk(line);
        }
        match line {
            Chokes(who) => format!("Your leash chokes {who} to death!"),
            Choked(who) => format!("{who} is choked by the leash!"),
            SnapsLoose(who) => format!("{} leash snaps loose!", s_suffix(who)),
            Pulled => "You pull on the leash.".into(),
            PullsFree(who, his) => format!("{who} pulls free of {his} leash!"),
            FallsSlack => "Your leash falls slack.".into(),
            GoesSlack => "Your leash goes slack.".into(),
            FeltSlack { more: true } => "You feel a leash go slack.".into(),
            FeltSlack { more: false } => "You feel the leash go slack.".into(),
            MonGoesSlack(who) => format!("{} leash goes slack.", s_suffix(who)),
            BreaksLoose(who, his) => format!("{who} breaks loose of {his} leash!"),
            ComesLoose { humanoid, female } => {
                let whose = match (humanoid, female) {
                    (true, true) => "Her",
                    (true, false) => "His",
                    (false, _) => "Its",
                };
                format!("{whose} leash suddenly comes loose.")
            }
            AllSnap { more: true } => "The leashes snap loose.".into(),
            AllSnap { more: false } => "The leash snaps loose.".into(),
            AllSlip { more: true } => "The leashes slip loose.".into(),
            AllSlip { more: false } => "The leash slips loose.".into(),
        }
    }

    // C: do.c dodown, doup; dig.c digactualhole; trap.c fall_through
    pub fn held_by_pet(how: HeldByPet, locale: Locale) -> &'static str {
        match (locale, how) {
            (Locale::En, HeldByPet::Held) => "You are held back by your pet!",
            (Locale::En, HeldByPet::Jerked) => "You are jerked back by your pet!",
            (Locale::Uk, HeldByPet::Held) => "Ваш улюбленець вас не пускає!",
            (Locale::Uk, HeldByPet::Jerked) => "Ваш улюбленець смикає вас назад!",
        }
    }

    // C: apply.c use_whistle, use_magic_whistle
    pub fn whistle_line(line: WhistleLine, locale: Locale) -> String {
        use WhistleLine::*;
        if locale == Locale::Uk {
            return whistle_line_uk(line);
        }
        match line {
            Incapable => "You are incapable of using the whistle.".into(),
            Bubbles(whistle) => format!("You blow bubbles through {whistle}."),
            Tickles(nose) => format!("You feel rushing air tickle your {nose}."),
            Tin { shrill: true } => "You produce a shrill whistling sound.".into(),
            Tin { shrill: false } => "You produce a high whistling sound.".into(),
            CursedMagic { underwater, deaf } => {
                let very = if underwater { "very " } else { "" };
                let noise = match deaf {
                    true => "frequency vibration",
                    false => "pitched humming noise",
                };
                format!("You produce a {very}high-{noise}.")
            }
            Magic { sound, deaf } => {
                let how = match sound {
                    MagicSound::Normal => "normal",
                    MagicSound::HighPitched => "strange, high-pitched",
                    MagicSound::Strange => "strange",
                };
                match deaf {
                    true => format!("You produce a {how}, sharp vibration."),
                    false => format!("You produce a {how} whistling sound."),
                }
            }
        }
    }

    /// The one line about all the pets that a known magic whistle moved, if
    /// she could see any of it.
    // C: apply.c magic_whistled
    pub fn whistled_pets(w: &Whistled, locale: Locale) -> Option<String> {
        let line = match locale {
            Locale::En => whistled_en(w),
            Locale::Uk => whistled_uk(w),
        };
        (!line.is_empty()).then(|| format!("{line}."))
    }
}

/// C `HowMany(n)`.
fn how_many(n: usize) -> &'static str {
    match n {
        0 | 1 => "sqrt(-1)",
        2 => "two",
        3 => "three",
        4 => "four",
        5..=7 => "several",
        _ => "many",
    }
}

fn whistled_en(w: &Whistled) -> String {
    let (shift, appear, disappear) = (w.shift.0, w.appear.0, w.disappear.0);
    let mut buf = match shift {
        0 => String::new(),
        1 => capitalize_first(&format!("{} shifts location", w.shift.1)),
        n => capitalize_first(&format!("{} creatures shift locations", how_many(n))),
    };
    if appear > 0 {
        let whose = ["creatures", "other creatures", "others"][shift.min(2)];
        let appears = match appear {
            1 => format!("{} appears", w.appear.1),
            n => format!("{} {whose} appear", how_many(n)),
        };
        buf = match shift {
            0 => capitalize_first(&appears),
            _ => format!(
                "{buf}{} {appears}",
                if disappear > 0 { "," } else { " and" }
            ),
        };
    }
    if disappear > 0 {
        let whose = match (shift, appear) {
            (0, 0) => "creatures",
            (0 | 1, 0 | 1) => "other creatures",
            _ => "others",
        };
        let disappears = match disappear {
            1 => format!("{} disappears", w.disappear.1),
            n => format!("{} {whose} disappear", how_many(n)),
        };
        buf = match shift + appear {
            0 => capitalize_first(&disappears),
            _ => {
                let comma = if shift > 0 && appear > 0 { "," } else { "" };
                format!("{buf}{comma} and {disappears}")
            }
        };
    }
    buf
}

fn whistled_uk(w: &Whistled) -> String {
    let groups = [
        (&w.shift, "змінює місце", "змінюють місце"),
        (&w.appear, "з\u{2bc}являється", "з\u{2bc}являються"),
        (&w.disappear, "зникає", "зникають"),
    ];
    let told = groups.into_iter().filter(|(g, ..)| g.0 > 0);
    let told: Vec<String> = told
        .map(|((n, who), one, many)| match n {
            1 => format!("{who} {one}"),
            n => format!("істоти ({n}) {many}"),
        })
        .collect();
    capitalize_first(&told.join(", "))
}

fn no_leash_uk(why: NoLeash) -> String {
    use NoLeash::*;
    match why {
        Inside(who, LeashedTo::Nothing) => {
            format!("Ви не можете надягнути повідець зсередини: {who}.")
        }
        Inside(who, LeashedTo::Engulfer) => {
            format!("Ви не можете зняти повідець зсередини: {who}.")
        }
        Inside(who, LeashedTo::Another) => {
            format!("Ви не можете нікого відв\u{2bc}язати зсередини: {who}.")
        }
        TooMany => "Ви не можете взяти на повідець більше улюбленців.".into(),
        Yourself => "Взяти на повідець себе?  Дуже смішно...".into(),
        NoCreature => "Там немає жодної істоти.".into(),
        Something { tied: false } => "Вам не вдається взяти щось на повідець.".into(),
        Something { tied: true } => "Вам не вдається щось відв\u{2bc}язати.".into(),
        Wild { who, tied: false } => format!("{who} не дається на повідець!"),
        Wild { who, tied: true } => format!("{who} не на повідку!"),
        Already(who) => format!("Уже на повідку: {}.", who.unwrap_or("ця істота")),
        FallsOff => "Повідець просто спаде.".into(),
        NoExtremities(who) => format!("{who} не має кінцівок, на яких тримався б повідець."),
        WontFit {
            who, tail: true, ..
        } => format!("Повідець не налазить на хвіст: {who}."),
        WontFit { who, .. } => format!("Повідець не налазить: {who}."),
        OtherCreature => "Цей повідець не на тій істоті.".into(),
        Cursed => "Повідець не знімається!".into(),
    }
}

fn leash_line_uk(line: LeashLine) -> String {
    use LeashLine::*;
    match line {
        Chokes(who) => format!("Ваш повідець душить на смерть: {who}!"),
        Choked(who) => format!("{who} задихається від повідка!"),
        SnapsLoose(who) => format!("{who} зривається з повідка!"),
        Pulled => "Ви тягнете за повідець.".into(),
        PullsFree(who, _) => format!("{who} виривається з повідка!"),
        FallsSlack | GoesSlack => "Ваш повідець обвисає.".into(),
        FeltSlack { .. } => "Ви відчуваєте, як повідець обвисає.".into(),
        MonGoesSlack(who) => format!("{who}: повідець обвисає."),
        BreaksLoose(who, _) => format!("{who} зривається з повідка!"),
        ComesLoose { humanoid, female } => {
            let whose = if humanoid && female {
                "Її"
            } else {
                "Його"
            };
            format!("{whose} повідець раптом розв\u{2bc}язується.")
        }
        AllSnap { more: true } => "Повідці зриваються.".into(),
        AllSnap { more: false } => "Повідець зривається.".into(),
        AllSlip { more: true } => "Повідці зісковзують.".into(),
        AllSlip { more: false } => "Повідець зісковзує.".into(),
    }
}

fn whistle_line_uk(line: WhistleLine) -> String {
    use WhistleLine::*;
    match line {
        Incapable => "Ви не здатні скористатися свистком.".into(),
        Bubbles(whistle) => format!("Ви пускаєте бульбашки крізь {whistle}."),
        Tickles(_) => "Ви відчуваєте, як порив повітря лоскоче вам ніс.".into(),
        Tin { shrill: true } => "Ви видаєте пронизливий свист.".into(),
        Tin { shrill: false } => "Ви видаєте високий свист.".into(),
        CursedMagic { underwater, deaf } => {
            let very = if underwater { "дуже " } else { "" };
            match deaf {
                true => format!("Ви створюєте {very}високочастотну вібрацію."),
                false => format!("Ви видаєте {very}високе гудіння."),
            }
        }
        Magic { sound, deaf } => {
            let how = match (sound, deaf) {
                (MagicSound::Normal, false) => "звичайний",
                (MagicSound::HighPitched, false) => "дивний, високий",
                (MagicSound::Strange, false) => "дивний",
                (MagicSound::Normal, true) => "звичайну",
                (_, true) => "дивну",
            };
            match deaf {
                true => format!("Ви створюєте {how}, різку вібрацію."),
                false => format!("Ви видаєте {how} свист."),
            }
        }
    }
}
