//! The lines of the Wizard of Yendor and of those who curse the hero (card
//! Y1): C wizard.c `amulet`, `resurrect`, `intervene`, `cuss`. C's
//! `verbalize` puts a line in double quotes; the insults and maledictions are
//! C's tables, which pass through in English. Then the long worms and the
//! puddings' globs (card L1): worm.c `cutworm`, hack.c `test_move`, mon.c
//! `make_corpse`, mkobj.c `pudding_merge_message`.

use nethacked_types::Locale;

use crate::grammar::s_suffix;
use crate::monnam::{mon_nam, monnam_cap, y_monnam_cap, MonsterView};
use crate::{capitalize_first, Hearing, Messages};

/// How near a magic portal is by the Amulet of Yendor (wizard.c:74-86).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Warmth {
    Hot,
    VeryWarm,
    Warm,
}

impl Messages {
    /// C `amulet` (wizard.c:78-82): `feels` is C's `Tobjnam(amu, "feel")`.
    pub fn amulet_feels(feels: &str, warmth: Warmth, locale: Locale) -> String {
        match (locale, warmth) {
            (Locale::En, Warmth::Hot) => format!("{feels} hot!"),
            (Locale::En, Warmth::VeryWarm) => format!("{feels} very warm."),
            (Locale::En, Warmth::Warm) => format!("{feels} warm."),
            (Locale::Uk, Warmth::Hot) => "Амулет гарячий на дотик!".to_string(),
            (Locale::Uk, Warmth::VeryWarm) => "Амулет дуже теплий на дотик.".to_string(),
            (Locale::Uk, Warmth::Warm) => "Амулет теплий на дотик.".to_string(),
        }
    }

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
    pub fn a_voice_booms_out(locale: Locale) -> &'static str {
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

    /// C `cutworm` (worm.c:441): a monster cut the tail, and the part
    /// behind the cut died.
    pub fn worm_tail_cut_off(worm: &MonsterView, locale: Locale) -> String {
        match locale {
            Locale::En => format!(
                "Part of {} tail has been cut off.",
                s_suffix(&mon_nam(worm, locale))
            ),
            Locale::Uk => format!("{}: частину хвоста відтято.", monnam_cap(worm, locale)),
        }
    }

    /// C `cutworm` (worm.c:444): the hero did.
    pub fn you_cut_worm_tail_off(worm: &MonsterView, locale: Locale) -> String {
        let who = mon_nam(worm, locale);
        match locale {
            Locale::En => format!("You cut part of the tail off of {who}."),
            Locale::Uk => format!("Ви відтинаєте частину хвоста: {who}."),
        }
    }

    /// C `cutworm` (worm.c:474): a monster cut the worm in two worms.
    pub fn worm_cut_in_half(worm: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(worm, locale);
        match locale {
            Locale::En => format!("{who} is cut in half."),
            Locale::Uk => format!("{who}: розрубано навпіл."),
        }
    }

    /// C `cutworm` (worm.c:476): the hero did.
    pub fn you_cut_worm_in_half(worm: &MonsterView, locale: Locale) -> String {
        let who = mon_nam(worm, locale);
        match locale {
            Locale::En => format!("You cut {who} in half."),
            Locale::Uk => format!("Ви розрубуєте навпіл: {who}."),
        }
    }

    /// C `test_move` (hack.c:1175): two segments of a worm stand across the
    /// hero's diagonal step.
    pub fn worm_in_your_way(worm: &MonsterView, locale: Locale) -> String {
        let who = y_monnam_cap(worm, locale);
        match locale {
            Locale::En => format!("{who} is in your way."),
            Locale::Uk => format!("{who} заступає вам дорогу."),
        }
    }

    /// C `make_corpse` (mon.c:609): a revived unicorn's horn.
    pub fn regrown_horn_crumbles(unicorn: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(unicorn, locale);
        match locale {
            Locale::En => format!("{} recently regrown horn crumbles to dust.", s_suffix(&who)),
            Locale::Uk => format!("{who}: щойно відрослий ріг розсипається на порох."),
        }
    }

    /// C `pudding_merge_message` (mkobj.c:3829): globs merge on the floor
    /// while the hero hallucinates.
    pub fn floor_melting(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You see parts of the floor melting!",
            Locale::Uk => "Ви бачите, як частини підлоги плавляться!",
        }
    }

    /// C `pudding_merge_message` (mkobj.c:3831): in her pack.
    pub fn pack_grabs_something(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Your pack reaches out and grabs something!",
            Locale::Uk => "Ваш мішок простягається й щось хапає!",
        }
    }

    /// C `pudding_merge_message` (mkobj.c:3840): `globs` is the plural of
    /// the glob's name.
    pub fn globs_coalesce(adjacent: bool, globs: &str, inpack: bool, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let adj = if adjacent { "adjacent " } else { "" };
                let pack = if inpack { " inside your pack" } else { "" };
                format!("The {adj}{globs} coalesce{pack}.")
            }
            Locale::Uk => {
                let adj = if adjacent { "сусідні " } else { "" };
                let pack = if inpack {
                    " у вашому мішку"
                } else {
                    ""
                };
                capitalize_first(&format!("{adj}{globs}{pack} зливаються."))
            }
        }
    }

    /// C `pudding_merge_message` (mkobj.c:3847): out of her sight.
    /// `how` is the form of C `You_hear`.
    pub fn faint_sloshing(how: Hearing, locale: Locale) -> String {
        let you = Messages::you_hear(how, locale);
        match locale {
            Locale::En => format!("{you} a faint sloshing sound."),
            Locale::Uk => format!("{you} тихе хлюпання."),
        }
    }
}
