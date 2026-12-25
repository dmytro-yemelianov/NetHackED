//! What vomiting says (C timeout.c `vomiting_dialogue`, eat.c `vomit`) and
//! what an egg says as it hatches (C timeout.c `hatch_egg`).
use crate::Messages;
use nethacked_types::Locale;

/// A line of `vomit`, or of its countdown's end, that names nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VomitLine {
    JawGapes,
    BreatheAcid,
    AcidMelts,
    /// "hurl chunks" to who hallucinates.
    Vomit(bool),
}

/// A step of `vomiting_dialogue`, with what words it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nausea {
    Mild,
    /// She is confused already.
    Confused(bool),
    /// She is stunned already.
    CannotThink(bool),
    IncrediblySick,
    AboutToVomit,
    /// Her form cannot vomit.
    Gag,
    /// She hallucinates.
    AboutToHurl,
}

impl VomitLine {
    pub fn text(self, locale: Locale) -> &'static str {
        match (locale, self) {
            (Locale::En, Self::JawGapes) => "Your jaw gapes convulsively.",
            (Locale::En, Self::BreatheAcid) => "You breathe acid on yourself...",
            (Locale::En, Self::AcidMelts) => "Your stomach acid melts straight through the ice!",
            (Locale::En, Self::Vomit(false)) => "You vomit!",
            (Locale::En, Self::Vomit(true)) => "You hurl chunks!",
            (Locale::Uk, Self::JawGapes) => "Ваша щелепа судомно роззявляється.",
            (Locale::Uk, Self::BreatheAcid) => "Ви дихаєте кислотою на себе...",
            (Locale::Uk, Self::AcidMelts) => "Ваша шлункова кислота пропалює лід наскрізь!",
            (Locale::Uk, Self::Vomit(false)) => "Вас нудить!",
            (Locale::Uk, Self::Vomit(true)) => "Вас вивертає навиворіт!",
        }
    }
}

impl Nausea {
    pub fn text(self, locale: Locale) -> &'static str {
        match (locale, self) {
            (Locale::En, Self::Mild) => "You are feeling mildly nauseated.",
            (Locale::En, Self::Confused(false)) => "You feel slightly confused.",
            (Locale::En, Self::Confused(true)) => "You feel slightly more confused.",
            (Locale::En, Self::CannotThink(false)) => "You can't seem to think straight.",
            (Locale::En, Self::CannotThink(true)) => "You can't think straight.",
            (Locale::En, Self::IncrediblySick) => "You feel incredibly sick.",
            (Locale::En, Self::AboutToVomit) => "You are about to vomit.",
            (Locale::En, Self::Gag) => "You gag uncontrollably.",
            (Locale::En, Self::AboutToHurl) => "You are about to hurl!",
            (Locale::Uk, Self::Mild) => "Вас трохи нудить.",
            (Locale::Uk, Self::Confused(false)) => "Ваші думки трохи плутаються.",
            (Locale::Uk, Self::Confused(true)) => "Ваші думки плутаються ще дужче.",
            (Locale::Uk, Self::CannotThink(false)) => "Здається, ви не можете ясно мислити.",
            (Locale::Uk, Self::CannotThink(true)) => "Ви не можете ясно мислити.",
            (Locale::Uk, Self::IncrediblySick) => "Вам неймовірно зле.",
            (Locale::Uk, Self::AboutToVomit) => "Вас ось-ось знудить.",
            (Locale::Uk, Self::Gag) => "Ви нестримно давитеся.",
            (Locale::Uk, Self::AboutToHurl) => "Вас ось-ось виверне!",
        }
    }
}

impl Messages {
    /// C `vomit` on an empty stomach.
    pub fn stomach_heaves(stomach: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Your {stomach} heaves convulsively!"),
            Locale::Uk => "Ваш шлунок судомно стискається!".into(),
        }
    }

    /// C `hatch_egg` of an egg she carries: `you` is the opening of
    /// `You_feel`; `how` is `locomotion`'s "drop".
    pub fn hatches_unseen(you: &str, how: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{you} something {how} from your pack!"),
            Locale::Uk => format!("{you}, що з вашого рюкзака щось вибралося!"),
        }
    }

    /// C `hatch_egg`: `you` is the opening of `You_see`, `out_of` where from.
    pub fn hatches_out_of(
        you: &str,
        who: &str,
        how: &str,
        out_of: HatchedFrom<'_>,
        locale: Locale,
    ) -> String {
        match locale {
            Locale::En => {
                let from = match out_of {
                    HatchedFrom::YourPack => "your pack".to_string(),
                    HatchedFrom::PackOf(owner) => {
                        format!("{} pack", crate::grammar::s_suffix(owner))
                    }
                    HatchedFrom::Water => "empty water".into(),
                    HatchedFrom::Air => "thin air".into(),
                };
                format!("{you} {who} {how} out of {from}!")
            }
            Locale::Uk => {
                let from = match out_of {
                    HatchedFrom::YourPack => "з вашого рюкзака".to_string(),
                    HatchedFrom::PackOf(owner) => format!("з чужого рюкзака ({owner})"),
                    HatchedFrom::Water => "просто з води".into(),
                    HatchedFrom::Air => "просто з повітря".into(),
                };
                format!("{you}, як з'являється {from}: {who}!")
            }
        }
    }

    /// C `hatch_egg` on the floor.
    pub fn see_hatch(you: &str, who: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{you} {who} hatch."),
            Locale::Uk => format!("{you}, як з яйця вилуплюється: {who}."),
        }
    }

    /// C `hatch_egg` of her own: `cry` is `ing_suffix(cry_sound(mon))`;
    /// `sure` when she laid it.
    pub fn cries_for_you(
        siblings: bool,
        cry: &str,
        heard: bool,
        female: bool,
        sure: bool,
        locale: Locale,
    ) -> String {
        let end = if sure { '.' } else { '?' };
        match locale {
            Locale::En => {
                let whose = if siblings { "Their" } else { "Its" };
                let verb = if heard { "sounds" } else { "seems" };
                let parent = if female { "mommy" } else { "daddy" };
                format!("{whose} {cry} {verb} like \"{parent}{end}\"")
            }
            Locale::Uk => {
                let parent = if female { "мама" } else { "тато" };
                let whose = if siblings { "Їхній" } else { "Його" };
                format!("{whose} голос схожий на «{parent}{end}»")
            }
        }
    }

    /// C `hatch_egg`, a dragon.
    pub fn gleep(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Gleep!",
            Locale::Uk => "Ґліп!",
        }
    }
}

/// Where `hatch_egg` sees the hatchling come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HatchedFrom<'a> {
    YourPack,
    /// `a_monnam` of who carried the egg.
    PackOf(&'a str),
    Water,
    Air,
}
