//! The lines of the gazes (card E1): C mhitu.c `gazemu`, mhitm.c `gazemm`.

use nethacked_types::Locale;

use crate::grammar::s_suffix;
use crate::monnam::{adjmonnam_cap, mon_nam, monnam_cap, MonsterView};
use crate::Messages;

/// C `gazemu`'s `reactions[]` (mhitu.c:1670-1677).
const REACTIONS: [(&str, &str); 8] = [
    ("confused", "розгубленим"),
    ("stunned", "приголомшеним"),
    ("puzzled", "спантеличеним"),
    ("dazzled", "засліпленим"),
    ("irritated", "роздратованим"),
    ("inflamed", "розлюченим"),
    ("tired", "втомленим"),
    ("dulled", "отупілим"),
];

impl Messages {
    /// C `gazemu` (mhitu.c:1715-1718): "Medusa doesn't look all that ugly."
    /// (`ugly`), else "The floating eye gazes ineffectually.".
    pub fn gaze_ineffectual(mon: &MonsterView, ugly: bool, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match (locale, ugly) {
            (Locale::En, true) => format!("{who} doesn't look all that ugly."),
            (Locale::En, false) => format!("{who} gazes ineffectually."),
            (Locale::Uk, true) => format!("{who} виглядає не так уже й потворно."),
            (Locale::Uk, false) => format!("{who} марно витріщається."),
        }
    }

    /// C `mon_reflects(mon, "The gaze is reflected away by %s %s!")`
    /// (mhitu.c:1729; mhitm.c:768, 773 end with a period, `bang` false).
    pub fn gaze_reflected_away(
        owner: &MonsterView,
        what: &str,
        bang: bool,
        locale: Locale,
    ) -> String {
        let whose = mon_nam(owner, locale);
        let end = if bang { '!' } else { '.' };
        match locale {
            Locale::En => format!(
                "The gaze is reflected away by {} {what}{end}",
                s_suffix(&whose)
            ),
            Locale::Uk => format!("Погляд відбивається від: {what} ({whose}){end}"),
        }
    }

    /// C `s_suffix(Monnam(mon))`, the `%s` of `ureflects("%s gaze is
    /// reflected by your %s.", ...)` (mhitu.c:1725, uhitm.c:6027).
    pub fn whose_gaze(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => s_suffix(&who),
            Locale::Uk => format!("Погляд ({who})"),
        }
    }

    /// C `gazemu` (mhitu.c:1734), `gazemm` (mhitm.c:779): an invisible
    /// target; `his` is C's `mhis(mon)`.
    pub fn didnt_notice_reflection(mon: &MonsterView, his: &str, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => {
                format!("{who} doesn't seem to notice that {his} gaze was reflected.")
            }
            Locale::Uk => format!("{who}, здається, не помічає, що погляд відбито."),
        }
    }

    /// C `gazemu` (mhitu.c:1739), `gazemm` (mhitm.c:785): "Medusa is turned
    /// to stone!"
    pub fn turned_to_stone(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} is turned to stone!"),
            Locale::Uk => format!("{who} обертається на камінь!"),
        }
    }

    /// C `gazemu` (mhitu.c:1749): "You meet Medusa's gaze."
    pub fn meet_gaze(mon: &MonsterView, locale: Locale) -> String {
        let whom = mon_nam(mon, locale);
        match locale {
            Locale::En => format!("You meet {} gaze.", s_suffix(&whom)),
            Locale::Uk => format!("Ви зустрічаєте погляд: {whom}."),
        }
    }

    /// C `gazemu` (mhitu.c:1769): "The umber hulk's gaze confuses you!"
    pub fn gaze_confuses_you(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{} gaze confuses you!", s_suffix(&who)),
            Locale::Uk => format!("Погляд ({who}) спантеличує вас!"),
        }
    }

    /// C `gazemu` (mhitu.c:1787).
    pub fn stares_piercingly(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} stares piercingly at you!"),
            Locale::Uk => format!("{who} пронизливо дивиться на вас!"),
        }
    }

    /// C `gazemu` (mhitu.c:1806): "You are blinded by the Archon's radiance!"
    pub fn blinded_by_radiance(mon: &MonsterView, locale: Locale) -> String {
        let whom = mon_nam(mon, locale);
        match locale {
            Locale::En => format!("You are blinded by {} radiance!", s_suffix(&whom)),
            Locale::Uk => format!("Вас засліплює сяйво: {whom}!"),
        }
    }

    /// C `gazemu` (mhitu.c:1831).
    pub fn fiery_gaze(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} attacks you with a fiery gaze!"),
            Locale::Uk => format!("{who} атакує вас вогняним поглядом!"),
        }
    }

    /// C `gazemu` (mhitu.c:1892-1895): "The floating eye looks quite
    /// confused."; `degree` 0 nothing, 1 "quite ", 2 "a bit ", 3 "somewhat ";
    /// `react` indexes C's `reactions[]`.
    pub fn looks_reaction(mon: &MonsterView, degree: u8, react: usize, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        let (en, uk) = REACTIONS[react];
        let (den, duk) = match degree {
            1 => ("quite ", "цілком "),
            2 => ("a bit ", "трохи "),
            3 => ("somewhat ", "дещо "),
            _ => ("", ""),
        };
        match locale {
            Locale::En => format!("{who} looks {den}{en}."),
            Locale::Uk => format!("{who} виглядає {duk}{uk}."),
        }
    }

    /// The number of C `gazemu`'s `reactions[]` (`SIZE(reactions)`).
    pub fn reactions_len() -> usize {
        REACTIONS.len()
    }

    /// C `gazemm` (mhitm.c:751-755): "The floating eye gazes at the newt...";
    /// a blinded Archon "The blinded Archon gazes toward ..."; `target` is
    /// `None` for "something".
    pub fn gazes_at(
        magr: &MonsterView,
        blinded: bool,
        target: Option<&MonsterView>,
        locale: Locale,
    ) -> String {
        let who = match (blinded, locale) {
            (true, Locale::En) => adjmonnam_cap(magr, "blinded", locale),
            (true, Locale::Uk) => adjmonnam_cap(magr, "засліплений", locale),
            (false, _) => monnam_cap(magr, locale),
        };
        let whom = target.map(|t| mon_nam(t, locale));
        match locale {
            Locale::En => {
                let toward = if blinded { "toward" } else { "at" };
                let whom = whom.unwrap_or_else(|| "something".into());
                format!("{who} gazes {toward} {whom}...")
            }
            Locale::Uk => {
                let whom = whom.unwrap_or_else(|| "щось".into());
                let toward = if blinded { "у бік" } else { "на" };
                format!("{who} дивиться {toward}: {whom}...")
            }
        }
    }
}
