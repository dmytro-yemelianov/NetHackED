//! The lines of sinks (fountain.c, do.c `polymorph_sink`, hack.c
//! `dosinkfall`) and the questions of `dodrink` and `dodip`, card F1.
// not modelled: hliquid, a hallucinating hero's liquid, for "water" (M7)

use nethacked_types::ItemClass;

use super::fountain::below_uk;
use super::WaterPlace;
use crate::monnam::{a_monnam, MonsterView};
use crate::objnam::look_text_uk;
use crate::{an, Locale, Messages};

/// What a sink does, in lines without a name in them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SinkLine {
    /// `breaksink`.
    PipesBreak,
    /// `drinksink`.
    Quite,
    Dirty,
    FindRing,
    BacksUp,
    OwnWill,
    QuietsDown,
    Awful,
    Sewage,
    ToxicWastes,
    Metamorphosis,
    Stench,
    HandOops,
    /// `dipsink`.
    OilyFilm,
    LessClogged,
    SenseRing,
    VaporRises,
    /// `polymorph_sink`.
    Vanishes,
    /// `dosinkfall`.
    Wobble,
    ControlFlight,
    CrashToFloor,
    /// `dodrink`.
    CantDrink,
    WhatLives,
}

impl SinkLine {
    pub fn text(self, locale: Locale) -> &'static str {
        let (en, uk) = self.drink().unwrap_or_else(|| self.other());
        match locale {
            Locale::En => en,
            Locale::Uk => uk,
        }
    }

    /// `drinksink`'s own.
    fn drink(self) -> Option<(&'static str, &'static str)> {
        Some(match self {
            Self::Quite => ("It seems quite tasty.", "Вона здається досить смачною."),
            Self::Dirty => (
                "The sink seems quite dirty.",
                "Раковина здається досить брудною.",
            ),
            Self::FindRing => (
                "You find a ring in the sink!",
                "Ви знаходите в раковині перстень!",
            ),
            Self::BacksUp => (
                "Some dirty water backs up in the drain.",
                "Трохи брудної води піднімається зі стоку.",
            ),
            Self::OwnWill => (
                "The water moves as though of its own will!",
                "Вода рухається, ніби з власної волі!",
            ),
            Self::QuietsDown => ("But it quiets down.", "Але вона стихає."),
            Self::Awful => (
                "Yuk, this water tastes awful.",
                "Фу, ця вода жахлива на смак.",
            ),
            Self::Sewage => (
                "Gaggg... this tastes like sewage!  You vomit.",
                "Бе-е... на смак як стічні води!  Ви блюєте.",
            ),
            Self::ToxicWastes => (
                "This water contains toxic wastes!",
                "У цій воді токсичні відходи!",
            ),
            Self::Metamorphosis => (
                "You undergo a freakish metamorphosis!",
                "Ви зазнаєте химерного перетворення!",
            ),
            Self::Stench => ("Ew, what a stench!", "Фе, який сморід!"),
            Self::HandOops => (
                "From the murky drain, a hand reaches up... --oops--",
                "З темного стоку здіймається рука... --ой--",
            ),
            _ => return None,
        })
    }

    fn other(self) -> (&'static str, &'static str) {
        match self {
            Self::PipesBreak => (
                "The pipes break!  Water spurts out!",
                "Труби лопаються!  Вода б'є струменем!",
            ),
            Self::OilyFilm => (
                "It leaves an oily film on the basin.",
                "На раковині лишається масляна плівка.",
            ),
            Self::LessClogged => (
                "The drain seems less clogged.",
                "Стік здається менш забитим.",
            ),
            Self::SenseRing => (
                "You sense a ring lost down the drain.",
                "Ви відчуваєте перстень, загублений у стоці.",
            ),
            Self::VaporRises => ("A wisp of vapor rises up...", "Здіймається цівка пари..."),
            Self::Vanishes => ("The sink vanishes.", "Раковина зникає."),
            Self::Wobble => (
                "You wobble unsteadily for a moment.",
                "Ви якусь мить непевно хитаєтеся.",
            ),
            Self::ControlFlight => (
                "You gain control of your flight.",
                "Ви опановуєте свій політ.",
            ),
            Self::CrashToFloor => ("You crash to the floor!", "Ви гепаєтеся на підлогу!"),
            Self::CantDrink => (
                "If you can't breathe air, how can you drink liquid?",
                "Якщо ви не можете дихати повітрям, як ви питимете рідину?",
            ),
            _ => (
                "Do you know what lives in this water?",
                "Ви знаєте, що живе в цій воді?",
            ),
        }
    }
}

/// What a hero may drink from without a potion (`dodrink`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrinkFrom {
    Fountain,
    Sink,
    Water,
}

/// What she may dip into without a potion (`dodip`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DipInto {
    Fountain,
    Sink,
    Pool(WaterPlace),
}

/// How the water of a tap is (`drinksink`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tap {
    VeryCold,
    VeryWarm,
    Scalding,
    Cold,
    Warm,
    Hot,
}

/// What a deaf, a blind or another hero notices as a sink backs up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackUp {
    /// "Muddy waste pops up from the drain".
    Seen,
    /// "You hear a sloshing sound".
    Heard,
    /// "Something splashes you in the %s", `body_part(FACE)`.
    Felt(&'static str),
}

impl Messages {
    /// `dodrink`'s question.
    pub fn drink_from(what: DrinkFrom, locale: Locale) -> &'static str {
        match (locale, what) {
            (Locale::En, DrinkFrom::Fountain) => "Drink from the fountain?",
            (Locale::En, DrinkFrom::Sink) => "Drink from the sink?",
            (Locale::En, DrinkFrom::Water) => "Drink the water around you?",
            (Locale::Uk, DrinkFrom::Fountain) => "Попити з фонтана?",
            (Locale::Uk, DrinkFrom::Sink) => "Попити з раковини?",
            (Locale::Uk, DrinkFrom::Water) => "Попити води довкола вас?",
        }
    }

    /// `dodip`'s question; `obuf` is the object.
    pub fn dip_into(obuf: &str, what: DipInto, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let what = match what {
                    DipInto::Fountain => "fountain",
                    DipInto::Sink => "sink",
                    DipInto::Pool(place) => place.en(),
                };
                format!("Dip {obuf} into the {what}?")
            }
            Locale::Uk => {
                let what = match what {
                    DipInto::Fountain => "фонтан",
                    DipInto::Sink => "раковину",
                    DipInto::Pool(place) => place.acc(),
                };
                format!("Занурити у {what}: {obuf}?")
            }
        }
    }

    /// C `invent.c getobj` of the word "dip %s into", without a potion;
    /// `more` is C's "else ".
    pub fn nothing_to_dip_into(obuf: &str, more: bool, locale: Locale) -> String {
        match (locale, more) {
            (Locale::En, true) => format!("You don't have anything else to dip {obuf} into."),
            (Locale::En, false) => format!("You don't have anything to dip {obuf} into."),
            (Locale::Uk, true) => format!("Більше нема у що занурити: {obuf}."),
            (Locale::Uk, false) => format!("Нема у що занурити: {obuf}."),
        }
    }

    /// `drinksink`: "You take a sip of ... water.".
    pub fn sip_of(tap: Tap, locale: Locale) -> &'static str {
        let (en, uk) = match tap {
            Tap::VeryCold => (
                "You take a sip of very cold water.",
                "Ви робите ковток дуже холодної води.",
            ),
            Tap::VeryWarm => (
                "You take a sip of very warm water.",
                "Ви робите ковток дуже теплої води.",
            ),
            Tap::Scalding => (
                "You take a sip of scalding hot water.",
                "Ви робите ковток окропу.",
            ),
            Tap::Cold => (
                "You take a sip of cold water.",
                "Ви робите ковток холодної води.",
            ),
            Tap::Warm => (
                "You take a sip of warm water.",
                "Ви робите ковток теплої води.",
            ),
            Tap::Hot => (
                "You take a sip of hot water.",
                "Ви робите ковток гарячої води.",
            ),
        };
        match locale {
            Locale::En => en,
            Locale::Uk => uk,
        }
    }

    /// `drinksink`: a sewer rat, `None` when she does not make it out.
    pub fn eek_in_the_sink(rat: Option<&MonsterView>, locale: Locale) -> String {
        match (locale, rat) {
            (Locale::En, Some(m)) => {
                format!("Eek!  There's {} in the sink!", a_monnam(m, locale))
            }
            (Locale::En, None) => "Eek!  There's something squirmy in the sink!".into(),
            (Locale::Uk, Some(m)) => format!("Ой!  У раковині {}!", a_monnam(m, locale)),
            (Locale::Uk, None) => "Ой!  У раковині щось ворушиться!".into(),
        }
    }

    /// `drinksink`: `look` is `OBJ_DESCR` of the potion, `None` when blind.
    // not modelled: hcolor, a hallucinating hero's colour (M7)
    pub fn liquid_from_faucet(look: Option<&str>, locale: Locale) -> String {
        match (locale, look) {
            (Locale::En, look) => {
                format!(
                    "Some {} liquid flows from the faucet.",
                    look.unwrap_or("odd")
                )
            }
            (Locale::Uk, None) => "З крана тече якась дивна рідина.".into(),
            (Locale::Uk, Some(look)) => format!(
                "З крана тече якась рідина: {}.",
                look_text_uk(ItemClass::Potion, look)
            ),
        }
    }

    /// `drinksink`, after `You_hear`'s opening: the pipes, or the sewers.
    pub fn sink_heard(you_hear: &str, song: bool, locale: Locale) -> String {
        let what = match (locale, song) {
            (Locale::En, false) => " clanking from the pipes...",
            (Locale::En, true) => " snatches of song from among the sewers...",
            (Locale::Uk, false) => " брязкіт із труб...",
            (Locale::Uk, true) => " уривки пісні з каналізації...",
        };
        format!("{you_hear}{what}")
    }

    /// `dipsink`, after `You_hear`'s opening.
    pub fn sucking_sound(you_hear: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{you_hear} a sucking sound."),
            Locale::Uk => format!("{you_hear} хлюпання стоку."),
        }
    }

    /// `dipsink`: `the_obj` is `the(xname(obj))`.
    pub fn hold_under_tap(the_obj: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You hold {the_obj} under the tap."),
            Locale::Uk => format!("Ви тримаєте під краном: {the_obj}."),
        }
    }

    /// `dipsink`: a potion, `one_of` several.
    pub fn pour_down_drain(the_obj: &str, one_of: bool, locale: Locale) -> String {
        match (locale, one_of) {
            (Locale::En, true) => format!("You pour one of {the_obj} down the drain."),
            (Locale::En, false) => format!("You pour {the_obj} down the drain."),
            (Locale::Uk, true) => format!("Ви виливаєте в стік одне з: {the_obj}."),
            (Locale::Uk, false) => format!("Ви виливаєте в стік: {the_obj}."),
        }
    }

    /// `sink_backs_up`: "Flupp!" unless `deaf`, and what she notices.
    pub fn sink_backs_up(deaf: bool, what: BackUp, locale: Locale) -> String {
        let what = match (locale, what) {
            (Locale::En, BackUp::Seen) => "Muddy waste pops up from the drain".into(),
            (Locale::En, BackUp::Heard) => "You hear a sloshing sound".into(),
            (Locale::En, BackUp::Felt(face)) => {
                format!("Something splashes you in the {face}")
            }
            (Locale::Uk, BackUp::Seen) => "Зі стоку вискакує каламутний бруд".into(),
            (Locale::Uk, BackUp::Heard) => "Ви чуєте хлюпання".into(),
            (Locale::Uk, BackUp::Felt(_)) => "Щось хлюпає вам в обличчя".to_string(),
        };
        let flupp = match (deaf, locale) {
            (true, _) => "",
            (false, Locale::En) => "Flupp!  ",
            (false, Locale::Uk) => "Хлюп!  ",
        };
        format!("{flupp}{what}.")
    }

    /// `sink_backs_up`, after `You_see`'s opening.
    pub fn ring_shining(you_see: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{you_see} a ring shining in its midst."),
            Locale::Uk => format!("{you_see} перстень, що сяє посеред нього."),
        }
    }

    /// `polymorph_sink`: `what` is `defsyms[sym].explanation`.
    pub fn sink_transforms(what: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("The sink transforms into {}!", an(what)),
            Locale::Uk => format!("Раковина перетворюється: тепер це {}!", new_uk(what)),
        }
    }

    /// `dosinkfall`: `doname` of a weapon she falls on.
    pub fn you_fell_on(doname: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You fell on {doname}."),
            Locale::Uk => format!("Ви впали на: {doname}."),
        }
    }
}

/// `defsyms[]`'s explanation of what a sink turns into.
fn new_uk(what: &str) -> &'static str {
    match what {
        "opulent throne" => "розкішний трон",
        "grave" => "могила",
        other => below_uk(other),
    }
}
