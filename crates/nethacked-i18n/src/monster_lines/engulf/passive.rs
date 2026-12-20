//! The lines of the passive answers (card E1): C uhitm.c `passive`, mhitu.c
//! `passiveum`, mhitm.c `passivemm`.

use nethacked_types::Locale;

use crate::grammar::{makeplural, s_suffix};
use crate::monnam::{adjmonnam_cap, mon_nam, monnam_cap, MonsterView};
use crate::{Gait, Messages};

/// What a monster feels of a passive answer: C `passiveum` (mhitu.c:2564-
/// 2602) and `passivemm` (mhitm.c:1398-1441) say it a little differently.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Felt {
    /// "is mildly chilly."
    Chilly,
    /// "is suddenly very cold!"
    VeryCold,
    /// `passiveum`'s "is mildly warm."
    Warm,
    /// `passivemm`'s "is mildly warmed."
    Warmed,
    /// "is suddenly very hot!"
    VeryHot,
    /// `passiveum`'s "is slightly tingled."
    SlightlyTingled,
    /// `passivemm`'s "is mildly tingled."
    MildlyTingled,
    /// `passiveum`'s "is jolted with your electricity!"
    JoltedByYou,
    /// `passivemm`'s "is jolted with electricity!"
    Jolted,
}

impl Messages {
    /// C `passive` (uhitm.c:5911): "You are splashed by the acid blob's acid!"
    // not modelled: hliquid, a hallucinating hero's liquid (M7)
    pub fn splashed_by_acid(mon: &MonsterView, locale: Locale) -> String {
        let whose = mon_nam(mon, locale);
        match locale {
            Locale::En => format!("You are splashed by {} acid!", s_suffix(&whose)),
            Locale::Uk => format!("Вас забризкує кислота: {whose}!"),
        }
    }

    /// C `passiveum` (mhitu.c:2466): "The jackal is splashed by your acid!",
    /// without "your " once the hero is no longer polymorphed.
    pub fn splashed_by_your_acid(mon: &MonsterView, yours: bool, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match (locale, yours) {
            (Locale::En, true) => format!("{who} is splashed by your acid!"),
            (Locale::En, false) => format!("{who} is splashed by acid!"),
            (Locale::Uk, true) => format!("{who}: забризкано вашою кислотою!"),
            (Locale::Uk, false) => format!("{who}: забризкано кислотою!"),
        }
    }

    /// C `passivemm` (mhitm.c:1336): "The jackal is splashed by the acid
    /// blob's acid!"
    pub fn splashed_by_mon_acid(magr: &MonsterView, mdef: &MonsterView, locale: Locale) -> String {
        let (who, whose) = (monnam_cap(magr, locale), mon_nam(mdef, locale));
        match locale {
            Locale::En => format!("{who} is splashed by {} acid!", s_suffix(&whose)),
            Locale::Uk => format!("{who}: забризкано кислотою ({whose})!"),
        }
    }

    /// C `passive` (uhitm.c:6034-6036): a hallucinating hero's floating eye
    /// "looks rather numb."
    pub fn looks_numb(mon: &MonsterView, rather: bool, stupefied: bool, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        let (en, uk) = if stupefied {
            ("stupefied", "ошелешеним")
        } else {
            ("numb", "заціпенілим")
        };
        match (locale, rather) {
            (Locale::En, true) => format!("{who} looks rather {en}."),
            (Locale::En, false) => format!("{who} looks {en}."),
            (Locale::Uk, true) => format!("{who} виглядає досить {uk}."),
            (Locale::Uk, false) => format!("{who} виглядає {uk}."),
        }
    }

    /// C `passive` (uhitm.c:6038, 6041): "You momentarily stiffen under the
    /// floating eye's gaze!" (`stiffen`), else "You are frozen by ... gaze!".
    pub fn frozen_by_gaze(mon: &MonsterView, stiffen: bool, locale: Locale) -> String {
        let whom = mon_nam(mon, locale);
        match (locale, stiffen) {
            (Locale::En, true) => {
                format!("You momentarily stiffen under {} gaze!", s_suffix(&whom))
            }
            (Locale::En, false) => format!("You are frozen by {} gaze!", s_suffix(&whom)),
            (Locale::Uk, true) => format!("Ви на мить ціпенієте під поглядом: {whom}!"),
            (Locale::Uk, false) => format!("Вас знерухомлює погляд: {whom}!"),
        }
    }

    /// C `passive` (uhitm.c:6049): "The blind floating eye cannot defend
    /// itself."
    pub fn cannot_defend_itself(mon: &MonsterView, locale: Locale) -> String {
        match locale {
            Locale::En => format!(
                "{} cannot defend itself.",
                adjmonnam_cap(mon, "blind", locale)
            ),
            Locale::Uk => {
                let who = adjmonnam_cap(mon, "сліпий", locale);
                format!("{who} не може себе захистити.")
            }
        }
    }

    /// C `passiveum` (mhitu.c:2542): `pmname` is the hero's form.
    pub fn blind_cannot_defend(pmname: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("As a blind {pmname}, you cannot defend yourself."),
            Locale::Uk => format!("Сліпі ({pmname}), ви не можете себе захистити."),
        }
    }

    /// C `mon_reflects(mtmp, "Your gaze is reflected by %s %s.")`
    /// (mhitu.c:2547).
    pub fn your_gaze_reflected(owner: &MonsterView, what: &str, locale: Locale) -> String {
        let whose = mon_nam(owner, locale);
        match locale {
            Locale::En => format!("Your gaze is reflected by {} {what}.", s_suffix(&whose)),
            Locale::Uk => format!("Ваш погляд відбиває: {what} ({whose})."),
        }
    }

    /// C `passivemm`'s format (mhitm.c:1374-1378): "The floating eye's gaze
    /// is reflected by the newt's amulet."
    pub fn mon_gaze_reflected(
        mdef: &MonsterView,
        owner: &MonsterView,
        what: &str,
        locale: Locale,
    ) -> String {
        let (eye, whose) = (monnam_cap(mdef, locale), mon_nam(owner, locale));
        match locale {
            Locale::En => format!(
                "{} gaze is reflected by {} {what}.",
                s_suffix(&eye),
                s_suffix(&whose)
            ),
            Locale::Uk => format!("Погляд ({eye}) відбиває: {what} ({whose})."),
        }
    }

    /// C `passiveum` (mhitu.c:2549, 2556): "The jackal is frozen by your
    /// gaze!" (`gaze`), else "The jackal is frozen by you."
    pub fn frozen_by_your(mon: &MonsterView, gaze: bool, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match (locale, gaze) {
            (Locale::En, true) => format!("{who} is frozen by your gaze!"),
            (Locale::En, false) => format!("{who} is frozen by you."),
            (Locale::Uk, true) => format!("Ваш погляд знерухомлює: {who}!"),
            (Locale::Uk, false) => format!("Ви знерухомлюєте: {who}."),
        }
    }

    /// C `passivemm` (mhitm.c:1382): "The jackal is frozen by the floating
    /// eye's gaze!"
    pub fn mon_frozen_by_gaze(magr: &MonsterView, mdef: &MonsterView, locale: Locale) -> String {
        let (who, whose) = (monnam_cap(magr, locale), mon_nam(mdef, locale));
        match locale {
            Locale::En => format!("{who} is frozen by {} gaze!", s_suffix(&whose)),
            Locale::Uk => format!("{who}: знерухомлено поглядом ({whose})!"),
        }
    }

    /// C `passiveum` and `passivemm`: "The jackal is mildly chilly." and
    /// the rest of [`Felt`].
    pub fn mon_feels(mon: &MonsterView, felt: Felt, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        let (en, uk) = match felt {
            Felt::Chilly => ("is mildly chilly.", "трохи мерзне."),
            Felt::VeryCold => ("is suddenly very cold!", "раптом дуже мерзне!"),
            Felt::Warm => ("is mildly warm.", "трохи зігрівається."),
            Felt::Warmed => ("is mildly warmed.", "трохи зігріто."),
            Felt::VeryHot => ("is suddenly very hot!", "раптом дуже гаряче!"),
            Felt::SlightlyTingled => ("is slightly tingled.", "ледь поколює."),
            Felt::MildlyTingled => ("is mildly tingled.", "трохи поколює."),
            Felt::JoltedByYou => ("is jolted with your electricity!", "б'є ваш струм!"),
            Felt::Jolted => ("is jolted with electricity!", "б'є струмом!"),
        };
        match locale {
            Locale::En => format!("{who} {en}"),
            Locale::Uk => format!("{who}: {uk}"),
        }
    }

    /// C `passiveum` (mhitu.c:2579-2580) "The jackal staggers." and
    /// `passivemm` (mhitm.c:1414-1415) "The jackal staggers..." (`dots`):
    /// `makeplural(stagger(mtmp->data, "stagger"))`.
    pub fn mon_staggers(mon: &MonsterView, gait: Gait, dots: bool, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        let end = if dots { "..." } else { "." };
        match locale {
            Locale::En => {
                let verb = makeplural(&Messages::stagger(gait, "stagger", locale));
                format!("{who} {verb}{end}")
            }
            Locale::Uk => format!(
                "{who} {}{end}",
                Messages::stagger(gait, "хитається", locale)
            ),
        }
    }
}
