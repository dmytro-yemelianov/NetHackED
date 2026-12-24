//! How an improvisation sounds (music.c `do_improvisation`). The names of the
//! instruments come from `yname`, `Yname2` and `Tobjnam`; in Ukrainian they
//! are bare, so the line has its own verb.

use super::pick;
use crate::grammar::an;
use crate::{Locale, Messages};

/// In what state the hero plays (C `PLAY_NORMAL` to `PLAY_HALLU`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayMode {
    Normal,
    Stunned,
    Confused,
    Hallu,
    /// More than one impairment.
    Several,
}

/// What she makes of a riff on an empty drum of earthquake.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Riff {
    Butcher,
    Manage,
    PullOff,
}

/// C `beats`.
const BEATS: [(&str, &str); 8] = [
    ("stepper", "степер"),
    ("one drop", "ван-дроп"),
    ("slow two", "повільний на два"),
    ("triple stroke roll", "дріб із потрійних ударів"),
    ("double shuffle", "подвійний шафл"),
    ("half-time shuffle", "шафл у пів темпу"),
    ("second line", "секонд-лайн"),
    ("train", "ритм потяга"),
];

impl Messages {
    /// How many riffs there are (C `SIZE(beats)`).
    pub const BEATS: u32 = BEATS.len() as u32;

    /// The opening line; `feels` is the opening of `You_feel` for a deaf hero.
    // C: music.c do_improvisation
    pub fn starts_playing(
        mode: PlayMode,
        yname: &str,
        feels: Option<&str>,
        locale: Locale,
    ) -> String {
        match (mode, feels) {
            (PlayMode::Normal, _) => pick(
                locale,
                format!("You start playing {yname}."),
                format!("Ви починаєте грати: {yname}."),
            ),
            (PlayMode::Stunned, None) => pick(
                locale,
                "You radiate an obnoxious droning sound.",
                "Ви видаєте нестерпне гудіння.",
            ),
            (PlayMode::Stunned, Some(feels)) => pick(
                locale,
                format!("{feels} a monotonous vibration."),
                format!("{feels} монотонну вібрацію."),
            ),
            (PlayMode::Confused, None) => pick(
                locale,
                "You generate a raucous noise.",
                "Ви здіймаєте хрипкий гамір.",
            ),
            (PlayMode::Confused, Some(feels)) => pick(
                locale,
                format!("{feels} a jarring vibration."),
                format!("{feels} різку вібрацію."),
            ),
            (PlayMode::Hallu, _) => pick(
                locale,
                "You disseminate a kaleidoscopic display of floating butterflies.",
                "Ви розсіюєте калейдоскоп пурхливих метеликів.",
            ),
            (PlayMode::Several, _) => pick(
                locale,
                "What you perform is quite far from music...",
                "Те, що ви виконуєте, дуже далеке від музики...",
            ),
        }
    }

    /// A magic flute; `same` is the tune of the last time.
    // C: music.c do_improvisation
    pub fn soft_music(deaf: bool, hallu: bool, same: bool, locale: Locale) -> String {
        let seem = if deaf { "seem to " } else { "" };
        let soft = if hallu { "piped" } else { "soft" };
        let familiar = if same { ", familiar" } else { "" };
        let uk = match (deaf, hallu) {
            (false, false) => "Ви граєте тиху",
            (false, true) => "Ви граєте фонову",
            (true, false) => "Ви, здається, граєте тиху",
            (true, true) => "Ви, здається, граєте фонову",
        };
        let uk_familiar = if same { ", знайому" } else { "" };
        pick(
            locale,
            format!("You {seem}produce {soft}{familiar} music."),
            format!("{uk}{uk_familiar} музику."),
        )
    }

    /// A wooden flute: `flute` is `Tobjnam(instr, "trill")` or "toot".
    // C: music.c do_improvisation
    pub fn flute_toots(flute: &str, trills: bool, same: bool, locale: Locale) -> String {
        let tune = if same { " a familiar tune" } else { "" };
        let verb = if trills {
            "виводить трелі"
        } else {
            "дудить"
        };
        let uk_tune = if same {
            ", мелодія знайома"
        } else {
            ""
        };
        pick(
            locale,
            format!("{flute}{tune}."),
            format!("{flute} {verb}{uk_tune}."),
        )
    }

    // C: music.c do_improvisation
    pub fn you_feel_flute(feels: &str, yname: &str, trills: bool, locale: Locale) -> String {
        let verb = if trills { "trill" } else { "toot" };
        let uk = if trills {
            "трелі"
        } else {
            "дудіння"
        };
        pick(
            locale,
            format!("{feels} {yname} {verb}."),
            format!("{feels} {uk}: {yname}."),
        )
    }

    /// A magic horn without a direction: `horn` is `Tobjnam(instr, "vibrate")`.
    // C: music.c do_improvisation
    pub fn horn_vibrates(horn: &str, locale: Locale) -> String {
        pick(locale, format!("{horn}."), format!("{horn} вібрує."))
    }

    // C: music.c do_improvisation
    pub fn blasts_out_of_the_horn(blast: &str, locale: Locale) -> String {
        pick(
            locale,
            format!("A {blast} blasts out of the horn!"),
            format!("З рога виривається {blast}!"),
        )
    }

    // C: music.c do_improvisation
    pub fn frightful_sound(deaf: bool, same: bool, locale: Locale) -> String {
        if deaf {
            return pick(locale, "You blow into the horn.", "Ви дмете в ріг.");
        }
        let familiar = if same { ", yet familiar," } else { "" };
        let uk_familiar = if same {
            ", проте знайомий"
        } else {
            ""
        };
        pick(
            locale,
            format!("You produce a frightful, grave{familiar} sound."),
            format!("Ви видобуваєте страхітливий, низький{uk_familiar} звук."),
        )
    }

    // C: music.c do_improvisation
    pub fn loud_noise(deaf: bool, same: bool, yname: &str, locale: Locale) -> String {
        if deaf {
            return pick(locale, "You blow into the bugle.", "Ви дмете в сурму.");
        }
        let familiar = if same { ", familiar" } else { "" };
        let uk_familiar = if same { ", знайомий" } else { "" };
        pick(
            locale,
            format!("You extract a loud{familiar} noise from {yname}."),
            format!("Ви видобуваєте гучний{uk_familiar} звук: {yname}."),
        )
    }

    /// A magic harp: `harp` is `Tobjnam(instr, "produce")`.
    // C: music.c do_improvisation
    pub fn attractive_music(harp: &str, same: bool, locale: Locale) -> String {
        let familiar = if same { " and familiar" } else { "" };
        let uk_familiar = if same { " і знайома" } else { "" };
        pick(
            locale,
            format!("{harp} very attractive{familiar} music."),
            format!("{harp}: лине дуже приваблива{uk_familiar} музика."),
        )
    }

    /// A harp played by a deaf hero, a magic one `very` much so.
    // C: music.c do_improvisation
    pub fn you_feel_soothed(feels: &str, very: bool, locale: Locale) -> String {
        let (much, uk) = match very {
            true => ("very ", "дуже "),
            false => ("", ""),
        };
        pick(
            locale,
            format!("{feels} {much}soothing vibrations."),
            format!("{feels} {uk}заспокійливі вібрації."),
        )
    }

    /// A wooden harp: `harp` is `Yname2(instr)`.
    // C: music.c do_improvisation
    pub fn harp_twangs(harp: &str, lilting: bool, same: bool, locale: Locale) -> String {
        let (en, uk) = match (lilting, same) {
            (true, true) => (
                "produces a familiar, lilting melody",
                "виводить знайому співучу мелодію",
            ),
            (true, false) => ("produces a lilting melody", "виводить співучу мелодію"),
            (false, true) => ("twangs a familiar tune", "бринить знайомим мотивом"),
            (false, false) => ("twangs", "бринить"),
        };
        pick(locale, format!("{harp} {en}."), format!("{harp} {uk}."))
    }

    // C: music.c do_improvisation
    pub fn thunderous_rolling(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You produce a heavy, thunderous rolling!",
            Locale::Uk => "Ви вибиваєте важкий громовий гуркіт!",
        }
    }

    // C: music.c do_improvisation
    pub fn deafening_row(deaf: bool, same: bool, locale: Locale) -> String {
        if deaf {
            return pick(locale, "You pound on the drum.", "Ви гупаєте в барабан.");
        }
        let familiar = if same { "familiar " } else { "" };
        let uk_familiar = if same { "знайомий " } else { "" };
        pick(
            locale,
            format!("You beat a {familiar}deafening row!"),
            format!("Ви вибиваєте {uk_familiar}оглушливий гуркіт!"),
        )
    }

    /// An empty drum of earthquake: the riff number `beat` of [`Self::BEATS`].
    // C: music.c do_improvisation
    pub fn plays_a_riff(riff: Riff, beat: u32, locale: Locale) -> String {
        let (en, uk) = BEATS[beat as usize];
        let (verb, uk_verb) = match riff {
            Riff::Butcher => ("butcher", "псуєте"),
            Riff::Manage => ("manage", "сяк-так граєте"),
            Riff::PullOff => ("pull off", "вправно граєте"),
        };
        pick(
            locale,
            format!("You {verb} {}.", an(en)),
            format!("Ви {uk_verb} {uk}."),
        )
    }
}
