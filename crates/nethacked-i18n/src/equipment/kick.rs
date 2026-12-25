//! What C dokick.c says when the hero kicks (`dokick`, `really_kick_object`,
//! `kick_dumb`, `kick_ouch`, `kick_door`, `kick_nondoor`).

use nethacked_types::Locale;

use crate::equipment::surface_uk;
use crate::grammar::{cap_the, otense};
use crate::{LegWork, Messages};

/// Why the hero cannot kick at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CannotKick {
    NoLegs,
    TooSmall,
    /// `legs_in_no_shape("kicking", FALSE)`.
    Wounded(WoundedLeg),
    Loaded,
    Lizard,
    Swimming,
    InPit,
    /// In a web or a bear trap, or inside an engulfer.
    Held,
    UnderBoulder,
    NothingToBrace,
}

/// Which of her legs is wounded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WoundedLeg {
    Left,
    Right,
    Both,
    /// Hurt with no side set (C then names none).
    Unsided,
}

/// A line of a kick that names nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KickLine {
    EmptySpace,
    DumbMove,
    Ouch,
    DrawbridgeUnaffected,
    Feeble,
    SideOfPit,
    Clumsy,
    /// Of a kick at a monster.
    NoDamage,
    FloatingMiss,
    PassesThrough,
    /// `check_caitiff`.
    Caitiff,
    Dishonorable,
    ItStaysPut,
    ItComesLoose,
    Thud,
    Thump,
    BreaksLock,
    LidSlams,
    Thwwpingg,
    /// `flyingcoinmsg[i]`.
    Coins(u32),
    DoorKicked,
    DoorShatters,
    DoorCrashesOpen,
    Whammm,
    Thwack,
    ArrestThief,
    ArrestVandal,
    StopDamagingDoor,
    /// `known`: "Your kick uncovers", not "You kick open".
    SecretDoor {
        uncovers: bool,
    },
    SecretPassage,
    ThroneDestroyed {
        blind: bool,
    },
    ThroneLoot {
        blind: bool,
    },
    Altar {
        blind: bool,
    },
    Fountain {
        blind: bool,
    },
    BootsGetWet,
    DisturbsUndead,
    HeadstoneBreaks {
        blind: bool,
    },
    Klunk {
        deaf: bool,
    },
    /// Of a tree, by what comes out of it.
    TreeOccupants,
    StaleHoney,
    OozeGushes,
    DishWasher {
        blind: bool,
    },
}

/// How a monster gets out of the way of a kick (`kick_monster`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Evasion {
    Teleports,
    Floats,
    Swoops,
    Slides,
    Jumps,
}

impl KickLine {
    fn en(self) -> &'static str {
        use KickLine as L;
        match self {
            L::EmptySpace => "You kick at empty space.",
            L::DumbMove => "Dumb move!  You strain a muscle.",
            L::Ouch => "Ouch!  That hurts!",
            L::DrawbridgeUnaffected => "The drawbridge is unaffected.",
            L::Feeble => "Your feeble kick has no effect.",
            L::SideOfPit => "You kick at the side of the pit.",
            L::Clumsy => "Your clumsy kick missed.",
            L::NoDamage => "Your clumsy kick does no damage.",
            L::FloatingMiss => "Floating in the air, you miss wildly!",
            L::PassesThrough => "The kick passes harmlessly through.",
            L::Caitiff => "You caitiff!",
            L::Dishonorable => "You dishonorably attack the innocent!",
            L::ItStaysPut => "It doesn't come loose.",
            L::ItComesLoose => "It comes loose.",
            L::Thud => "THUD!",
            L::Thump => "Thump!",
            L::BreaksLock => "You break open the lock!",
            L::LidSlams => "The lid slams open, then falls shut.",
            L::Thwwpingg => "Thwwpingg!",
            L::Coins(0) => "You scatter the coins!",
            L::Coins(1) => "You knock coins all over the place!",
            L::Coins(_) => "You send coins flying in all directions!",
            L::DoorKicked => "You kick the door.",
            L::DoorShatters => "As you kick the door, it shatters to pieces!",
            L::DoorCrashesOpen => "As you kick the door, it crashes open!",
            L::Whammm => "Whammm!!",
            L::Thwack => "Thwack!!",
            L::ArrestThief => "Halt, thief!  You're under arrest!",
            L::ArrestVandal => "Halt, vandal!  You're under arrest!",
            L::StopDamagingDoor => "Hey, stop damaging that door!",
            L::SecretDoor { uncovers: true } => "Crash!  Your kick uncovers a secret door!",
            L::SecretDoor { uncovers: false } => "Crash!  You kick open a secret door!",
            L::SecretPassage => "Crash!  You kick open a secret passage!",
            L::ThroneDestroyed { blind: true } => "CRASH!  You destroy it.",
            L::ThroneDestroyed { blind: false } => "CRASH!  You destroy the throne.",
            L::ThroneLoot { blind: true } => "You kick something loose!",
            L::ThroneLoot { blind: false } => "You kick loose some ornamental coins and gems!",
            L::Fountain { blind: true } | L::Altar { blind: true } => "You kick something.",
            L::Altar { blind: false } => "You kick the altar.",
            L::Fountain { blind: false } => "You kick the fountain.",
            L::BootsGetWet => "Your boots get wet.",
            L::DisturbsUndead => "You disturb the undead!",
            L::HeadstoneBreaks { blind: true } => "Crack!  Something broke!",
            L::HeadstoneBreaks { blind: false } => "The headstone topples over and breaks!",
            L::Klunk { deaf: true } => "Klunk!",
            L::Klunk { deaf: false } => "Klunk!  The pipes vibrate noisily.",
            L::TreeOccupants => "You've attracted the tree's former occupants!",
            L::StaleHoney => "You smell stale honey.",
            L::OozeGushes => "A black ooze gushes up from the drain!",
            L::DishWasher { blind: true } => "Something returns!",
            L::DishWasher { blind: false } => "The dish washer returns!",
        }
    }

    fn uk(self) -> &'static str {
        use KickLine as L;
        match self {
            L::EmptySpace => "Ви копаєте порожнечу.",
            L::DumbMove => "Дурна витівка! Ви потягнули м'яз.",
            L::Ouch => "Ой! Боляче!",
            L::DrawbridgeUnaffected => "Звідному мосту байдуже.",
            L::Feeble => "Ваш кволий копняк нічого не дає.",
            L::SideOfPit => "Ви копаєте стінку ями.",
            L::Clumsy => "Незграбний копняк не влучає.",
            L::NoDamage => "Ваш незграбний копняк не завдає шкоди.",
            L::FloatingMiss => "Ширяючи в повітрі, ви б'єте геть повз!",
            L::PassesThrough => "Копняк проходить наскрізь, не завдавши шкоди.",
            L::Caitiff => "Негідний учинок!",
            L::Dishonorable => "Ви безчесно нападаєте на невинних!",
            L::ItStaysPut => "Воно не піддається.",
            L::ItComesLoose => "Воно вивільняється.",
            L::Thud => "ГУП!",
            L::Thump => "Гуп!",
            L::BreaksLock => "Ви збиваєте замок!",
            L::LidSlams => "Кришка відскакує й знову падає.",
            L::Thwwpingg => "Дзень!",
            L::Coins(0) => "Ви розкидаєте монети!",
            L::Coins(1) => "Монети розлітаються по всій підлозі!",
            L::Coins(_) => "Монети летять на всі боки!",
            L::DoorKicked => "Ви копаєте двері.",
            L::DoorShatters => "Від вашого копняка двері розлітаються на друзки!",
            L::DoorCrashesOpen => "Від вашого копняка двері з тріском вилітають!",
            L::Whammm => "Бабаммм!!",
            L::Thwack => "Бах!!",
            L::ArrestThief => "Стій, злодію! Тебе заарештовано!",
            L::ArrestVandal => "Стій, вандале! Тебе заарештовано!",
            L::StopDamagingDoor => "Гей, облиш ті двері!",
            L::SecretDoor { uncovers: true } => "Трісь! Ваш копняк відкриває потаємні двері!",
            L::SecretDoor { uncovers: false } => "Трісь! Ви вибиваєте потаємні двері!",
            L::SecretPassage => "Трісь! Ви пробиваєте потаємний прохід!",
            L::ThroneDestroyed { blind: true } => "ТРІСЬ! Ви це зламали.",
            L::ThroneDestroyed { blind: false } => "ТРІСЬ! Ви зламали трон.",
            L::ThroneLoot { blind: true } => "Від вашого копняка щось відпадає!",
            L::ThroneLoot { blind: false } => "Ви відбиваєте з трону монети й самоцвіти!",
            L::Fountain { blind: true } | L::Altar { blind: true } => "Ви щось копнули.",
            L::Altar { blind: false } => "Ви копаєте вівтар.",
            L::Fountain { blind: false } => "Ви копаєте фонтан.",
            L::BootsGetWet => "Ваше взуття намокає.",
            L::DisturbsUndead => "Ви потривожили нежить!",
            L::HeadstoneBreaks { blind: true } => "Хрусь! Щось зламалося!",
            L::HeadstoneBreaks { blind: false } => "Надгробок падає й розколюється!",
            L::Klunk { deaf: true } => "Дзеньк!",
            L::Klunk { deaf: false } => "Дзеньк! Труби гучно деренчать.",
            L::TreeOccupants => "Ви потривожили колишніх мешканців дерева!",
            L::StaleHoney => "Пахне старим медом.",
            L::OozeGushes => "Зі стоку вихлюпує чорний слиз!",
            L::DishWasher { blind: true } => "Щось повертається!",
            L::DishWasher { blind: false } => "Посудомийка повертається!",
        }
    }
}

impl Messages {
    /// A line of a kick.
    // C: dokick.c dokick, really_kick_object, kick_door, kick_nondoor
    pub fn kick_line(line: KickLine, locale: Locale) -> &'static str {
        match locale {
            Locale::En => line.en(),
            Locale::Uk => line.uk(),
        }
    }

    /// C `dokick`: why there is no kick; `leg` is her `body_part(LEG)`.
    pub fn cannot_kick(why: CannotKick, leg: &str, locale: Locale) -> String {
        use CannotKick as C;
        let text = match (why, locale) {
            (C::NoLegs, Locale::En) => "You have no legs to kick with.",
            (C::NoLegs, Locale::Uk) => "Вам нема чим копати: ніг немає.",
            (C::TooSmall, Locale::En) => "You are too small to do any kicking.",
            (C::TooSmall, Locale::Uk) => "Ви замалі, щоб копати ногами.",
            (C::Loaded, Locale::En) => "Your load is too heavy to balance yourself for a kick.",
            (C::Loaded, Locale::Uk) => "Із такою ношею на одній нозі не встояти.",
            (C::Lizard, Locale::En) => "Your legs cannot kick effectively.",
            (C::Lizard, Locale::Uk) => "Вашими лапами до пуття не копнеш.",
            (C::Swimming, Locale::En) => "Your slow motion kick doesn't hit anything.",
            (C::Swimming, Locale::Uk) => "У воді копняк виходить повільний і нікуди не влучає.",
            (C::InPit, Locale::En) => "There's not enough room to kick down here.",
            (C::InPit, Locale::Uk) => "Тут, унизу, замало місця для копняка.",
            (C::UnderBoulder, Locale::En) => "There's not enough room to kick in here.",
            (C::UnderBoulder, Locale::Uk) => "Тут замало місця для копняка.",
            (C::NothingToBrace, Locale::En) => "You have nothing to brace yourself against.",
            (C::NothingToBrace, Locale::Uk) => "Вам нема від чого відштовхнутися.",
            (C::Held, Locale::En) => return format!("You can't move your {leg}!"),
            (C::Held, Locale::Uk) => "Ви не можете поворухнути ногою!",
            (C::Wounded(which), _) => {
                return Self::legs_in_no_shape(which, leg, LegWork::Kicking, locale)
            }
        };
        text.to_string()
    }

    /// C `dokick`: `pline("%s burps loudly.", Monnam(u.ustuck))`.
    pub fn burps_loudly(monnam: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{monnam} burps loudly."),
            Locale::Uk => format!("{monnam} голосно відригує."),
        }
    }

    /// C `kick_nondoor`: `You_hear("a gushing sound.")`; `hears` is the
    /// opening of `You_hear`.
    pub fn hears_gushing(hears: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{hears} a gushing sound."),
            Locale::Uk => format!("{hears} якесь булькотіння."),
        }
    }

    /// C `kick_nondoor`: `You_hear("a low buzzing.")` in a tree.
    pub fn hears_tree_buzzing(hears: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{hears} a low buzzing."),
            Locale::Uk => format!("{hears} тихе дзижчання."),
        }
    }

    /// C `kick_nondoor`: `Some %s fall from the tree!`; `fruit` is its
    /// `xname`, of one with its article.
    pub fn falls_from_tree(fruit: &str, plural: bool, locale: Locale) -> String {
        match (locale, plural) {
            (Locale::En, true) => format!("Some {fruit} fall from the tree!"),
            (Locale::En, false) => {
                format!("{} falls from the tree!", crate::capitalize_first(fruit))
            }
            (Locale::Uk, true) => format!("З дерева падають: {fruit}!"),
            (Locale::Uk, false) => format!("З дерева падає: {fruit}!"),
        }
    }

    /// C `kick_nondoor`: `%ld %s got caught in the branches.`
    pub fn caught_in_branches(n: u32, fruit: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{n} {fruit} got caught in the branches."),
            Locale::Uk => format!("Застрягло в гілках ({n}): {fruit}."),
        }
    }

    /// C `dokick`: `You("splash some %s around.")`.
    pub fn kick_splashes(lava: bool, locale: Locale) -> &'static str {
        match (locale, lava) {
            (Locale::En, false) => "You splash some water around.",
            (Locale::En, true) => "You splash some lava around.",
            (Locale::Uk, false) => "Ви розхлюпуєте воду.",
            (Locale::Uk, true) => "Ви розхлюпуєте лаву.",
        }
    }

    /// C `really_kick_object`: `Norep("You kick %s.")`.
    pub fn you_kick(obj: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You kick {obj}."),
            Locale::Uk => format!("Ви копаєте: {obj}."),
        }
    }

    /// C `really_kick_object`: `You_cant("kick something that's in a %s!")`.
    pub fn cannot_kick_in_trap(web: bool, tizzy: bool, locale: Locale) -> &'static str {
        match (locale, tizzy, web) {
            (Locale::En, true, _) => "You can't kick something that's in a tizzy!",
            (Locale::En, _, true) => "You can't kick something that's in a web!",
            (Locale::En, _, false) => "You can't kick something that's in a pit!",
            (Locale::Uk, true, _) => "Не можна копнути те, що в істериці!",
            (Locale::Uk, _, true) => "Не можна копнути те, що в павутині!",
            (Locale::Uk, _, false) => "Не можна копнути те, що в ямі!",
        }
    }

    /// C `really_kick_object`: `You("kick %s with your bare %s.")`.
    pub fn kick_barefoot(corpse: &str, feet: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You kick {corpse} with your bare {feet}."),
            Locale::Uk => format!("Ви копаєте босоніж: {corpse}."),
        }
    }

    /// C `really_kick_object`: an object in rock comes loose or does not;
    /// `obj` is `distant_name(obj, xname)`.
    pub fn kicked_loose(obj: &str, plural: bool, loose: bool, locale: Locale) -> String {
        match (locale, loose) {
            (Locale::En, true) => format!("{} {} loose.", cap_the(obj), otense(plural, "come")),
            (Locale::En, false) => {
                format!("{} {}n't come loose.", cap_the(obj), otense(plural, "do"))
            }
            (Locale::Uk, true) => format!("Вивільняється: {obj}."),
            (Locale::Uk, false) => format!("Не піддається: {obj}."),
        }
    }

    /// C `really_kick_object`: `pline("Whee!  %s %s across the %s.")`; `obj`
    /// is `Doname2`.
    pub fn slides_across(obj: &str, plural: bool, surface: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!(
                "Whee!  {obj} {} across the {surface}.",
                otense(plural, "slide")
            ),
            Locale::Uk => format!("Ух! Ковзає по {}: {obj}.", surface_uk(surface)),
        }
    }

    /// C `bhit`: `pline("%s gets stuck in a web!", Yname2(obj))`.
    pub fn stuck_in_web(yname2: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{yname2} gets stuck in a web!"),
            Locale::Uk => format!("Застрягає в павутині: {yname2}!"),
        }
    }

    /// C `kick_monster`: `There("is %s here.")`; `a_monnam` is `None` for a
    /// monster she does not spot.
    pub fn kick_reveals(a_monnam: Option<&str>, locale: Locale) -> String {
        match locale {
            Locale::En => format!("There is {} here.", a_monnam.unwrap_or("something hidden")),
            Locale::Uk => format!("Тут {}.", a_monnam.unwrap_or("щось приховане")),
        }
    }

    /// C `kick_monster`: `pline("%s blocks your %skick.")`.
    pub fn blocks_your_kick(monnam: &str, clumsy: bool, locale: Locale) -> String {
        match (locale, clumsy) {
            (Locale::En, false) => format!("{monnam} blocks your kick."),
            (Locale::En, true) => format!("{monnam} blocks your clumsy kick."),
            (Locale::Uk, false) => format!("{monnam} блокує ваш копняк."),
            (Locale::Uk, true) => format!("{monnam} блокує ваш незграбний копняк."),
        }
    }

    /// C `kick_monster`: `pline("%s %s, %s evading your %skick.")`.
    pub fn evades_your_kick(monnam: &str, way: Evasion, clumsy: bool, locale: Locale) -> String {
        let (ease, kick) = match (locale, clumsy) {
            (Locale::En, false) => ("nimbly", "kick"),
            (Locale::En, true) => ("easily", "clumsy kick"),
            (Locale::Uk, false) => ("спритно", "копняка"),
            (Locale::Uk, true) => ("легко", "незграбного копняка"),
        };
        match locale {
            Locale::En => {
                let verb = match way {
                    Evasion::Teleports => "teleports",
                    Evasion::Floats => "floats",
                    Evasion::Swoops => "swoops",
                    Evasion::Slides => "slides",
                    Evasion::Jumps => "jumps",
                };
                format!("{monnam} {verb}, {ease} evading your {kick}.")
            }
            Locale::Uk => {
                let verb = match way {
                    Evasion::Teleports => "телепортується",
                    Evasion::Floats => "відпливає",
                    Evasion::Swoops => "відлітає",
                    Evasion::Slides => "відповзає",
                    Evasion::Jumps => "відстрибує",
                };
                format!("{monnam} {verb} і {ease} уникає вашого {kick}.")
            }
        }
    }

    /// C `kickdmg`: `pline("%s reels from the blow.")`.
    pub fn reels_from_blow(monnam: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{monnam} reels from the blow."),
            Locale::Uk => format!("{monnam} заточується від удару."),
        }
    }
}
