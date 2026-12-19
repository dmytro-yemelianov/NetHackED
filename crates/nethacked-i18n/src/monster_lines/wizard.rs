//! The lines of the Wizard of Yendor and of those who curse the hero (M5b
//! Y1): C wizard.c `amulet`, `resurrect`, `intervene`, `cuss`. C's
//! `verbalize` puts a line in double quotes; the insults and maledictions are
//! C's tables, which pass through in English.

use nethacked_types::Locale;

use crate::monnam::{monnam_cap, MonsterView};
use crate::Messages;

impl Messages {
    /// C `amulet` (wizard.c:98): a sleeping Wizard woke, not next to her.
    pub fn creepy_feeling(locale: Locale) -> &'static str {
        match locale {
            Locale::En => {
                "You get the creepy feeling that somebody noticed your taking the Amulet."
            }
            Locale::Uk => "Вас охоплює моторошне відчуття, що хтось помітив, як ви взяли Амулет.",
        }
    }

    /// C `resurrect` (wizard.c:775).
    pub fn voice_booms(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "A voice booms out...",
            Locale::Uk => "Гримить голос...",
        }
    }

    /// C `resurrect` (wizard.c:777): `killed` for a new Wizard (C's verb
    /// "kill"), else one who came back ("elude").
    pub fn thou_couldst(killed: bool, locale: Locale) -> String {
        match (locale, killed) {
            (Locale::En, true) => "\"So thou thought thou couldst kill me, fool.\"".into(),
            (Locale::En, false) => "\"So thou thought thou couldst elude me, fool.\"".into(),
            (Locale::Uk, true) => "\"То ти гадав, що зможеш мене вбити, дурню.\"".into(),
            (Locale::Uk, false) => "\"То ти гадав, що зможеш від мене втекти, дурню.\"".into(),
        }
    }

    /// C `intervene` (wizard.c:793).
    pub fn vaguely_nervous(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You feel vaguely nervous.",
            Locale::Uk => "Ви відчуваєте неясну тривогу.",
        }
    }

    /// C `intervene` (wizard.c:797); `color` is C's `hcolor(NH_BLACK)`.
    pub fn black_glow(color: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You notice a {color} glow surrounding you."),
            Locale::Uk => {
                let color = if color == "black" {
                    "чорне"
                } else {
                    color
                };
                format!("Ви помічаєте {color} сяйво навколо себе.")
            }
        }
    }

    /// C `cuss` (wizard.c:852): typical bad guy action.
    pub fn laughs_fiendishly(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} laughs fiendishly."),
            Locale::Uk => format!("{who} диявольськи регоче."),
        }
    }

    /// C `cuss` (wizard.c:855).
    pub fn relinquish_amulet(insult: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("\"Relinquish the amulet, {insult}!\""),
            Locale::Uk => format!("\"Віддай амулет, {insult}!\""),
        }
    }

    /// C `cuss` (wizard.c:859): panic; `ebbs` for C's `rn2(2)`.
    pub fn life_ebbs(ebbs: bool, insult: &str, locale: Locale) -> String {
        match (locale, ebbs) {
            (Locale::En, true) => format!("\"Even now thy life force ebbs, {insult}!\""),
            (Locale::En, false) => format!("\"Savor thy breath, {insult}, it be thy last!\""),
            (Locale::Uk, true) => format!("\"Навіть зараз твоя життєва сила згасає, {insult}!\""),
            (Locale::Uk, false) => format!("\"Смакуй свій подих, {insult}, він останній!\""),
        }
    }

    /// C `cuss` (wizard.c:864): Parthian shot; `shall` for C's `rn2(2)`.
    pub fn wizard_returns(shall: bool, locale: Locale) -> &'static str {
        match (locale, shall) {
            (Locale::En, true) => "\"I shall return.\"",
            (Locale::En, false) => "\"I'll be back.\"",
            (Locale::Uk, true) => "\"Я повернуся.\"",
            (Locale::Uk, false) => "\"Я ще вернуся.\"",
        }
    }

    /// C `cuss` (wizard.c:867): a malediction and an insult.
    pub fn malediction(malediction: &str, insult: &str, _locale: Locale) -> String {
        format!("\"{malediction} {insult}!\"")
    }

    /// C `cuss` (wizard.c:878).
    pub fn casts_aspersions(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} casts aspersions on your ancestry."),
            Locale::Uk => format!("{who} ганьбить ваших предків."),
        }
    }
}
