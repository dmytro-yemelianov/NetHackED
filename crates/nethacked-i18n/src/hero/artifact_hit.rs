//! The words of a blow with an artifact (artifact.c `artifact_hit`,
//! `Mb_hit`). `whom` is C's `hittee`, `None` for the hero.

use crate::{capitalize_first, Messages};
use nethacked_types::Locale;

/// The four brands of `artifact_hit`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Brand {
    Fire,
    /// Fire on a water elemental.
    Vaporizes,
    Cold,
    Shock,
    Missiles,
}

/// What an artifact does past its brand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtiBlow<'a> {
    /// The brand; `true` when its bonus applies.
    Brand(Brand, bool),
    SlicesOpen,
    YouSliceDeeply,
    /// By the attacker of this capitalized name, or by the blade itself.
    CutsDeeply(Option<&'a str>),
    CutsInHalf,
    YouMissWildly,
    /// The attacker's name, `None` for the blade itself.
    MissesWildly(Option<&'a str>),
    /// Through the neck of what has no flesh; the part's name.
    SlicesThrough(&'a str),
    Beheads {
        decapitates: bool,
    },
    /// The life is drawn by `by`, a name with its article; `None` for
    /// Stormbringer. `force`: the "animating force" of the nonliving.
    Draws {
        by: Option<&'a str>,
        force: bool,
    },
    DrainFelt {
        unholy: bool,
        force: bool,
    },
}

/// C `mb_effect_indices`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MbVerb {
    Probe,
    Stun,
    Scare,
    Cancel,
}

impl MbVerb {
    /// C `mb_verb[!!Hallucination][]`.
    fn word(self, hallu: bool, locale: Locale) -> &'static str {
        match (locale, self, hallu) {
            (Locale::En, MbVerb::Probe, false) => "probe",
            (Locale::En, MbVerb::Stun, false) => "stun",
            (Locale::En, MbVerb::Scare, false) => "scare",
            (Locale::En, MbVerb::Cancel, false) => "cancel",
            (Locale::En, MbVerb::Probe, true) => "prod",
            (Locale::En, MbVerb::Stun, true) => "amaze",
            (Locale::En, MbVerb::Scare, true) => "tickle",
            (Locale::En, MbVerb::Cancel, true) => "purge",
            (Locale::Uk, MbVerb::Probe, false) => "зондує",
            (Locale::Uk, MbVerb::Stun, false) => "приголомшує",
            (Locale::Uk, MbVerb::Scare, false) => "лякає",
            (Locale::Uk, MbVerb::Cancel, false) => "скасовує чари",
            (Locale::Uk, MbVerb::Probe, true) => "штрикає",
            (Locale::Uk, MbVerb::Stun, true) => "дивує",
            (Locale::Uk, MbVerb::Scare, true) => "лоскоче",
            (Locale::Uk, MbVerb::Cancel, true) => "прочищає",
        }
    }
}

fn brand_en(brand: Brand, applies: bool, whom: &str) -> String {
    match (brand, applies) {
        (Brand::Fire | Brand::Vaporizes, false) => format!("The fiery blade hits {whom}."),
        (Brand::Fire, true) => format!("The fiery blade burns {whom}!"),
        (Brand::Vaporizes, true) => format!("The fiery blade vaporizes part of {whom}!"),
        (Brand::Cold, false) => format!("The ice-cold blade hits {whom}."),
        (Brand::Cold, true) => format!("The ice-cold blade freezes {whom}!"),
        (Brand::Shock, false) => format!("The massive hammer hits {whom}."),
        (Brand::Shock, true) => format!("The massive hammer hits!  Lightning strikes {whom}!"),
        (Brand::Missiles, false) => format!("The imaginary widget hits {whom}."),
        (Brand::Missiles, true) => {
            format!("The imaginary widget hits!  A hail of magic missiles strikes {whom}!")
        }
    }
}

fn brand_uk(brand: Brand, applies: bool, whom: &str) -> String {
    match (brand, applies) {
        (Brand::Fire | Brand::Vaporizes, false) => format!("Вогненний клинок влучає: {whom}."),
        (Brand::Fire, true) => format!("Вогненний клинок обпалює: {whom}!"),
        (Brand::Vaporizes, true) => format!("Вогненний клинок випаровує частину: {whom}!"),
        (Brand::Cold, false) => format!("Крижаний клинок влучає: {whom}."),
        (Brand::Cold, true) => format!("Крижаний клинок заморожує: {whom}!"),
        (Brand::Shock, false) => format!("Масивний молот влучає: {whom}."),
        (Brand::Shock, true) => format!("Масивний молот влучає! Блискавка вражає: {whom}!"),
        (Brand::Missiles, false) => format!("Уявна штукенція влучає: {whom}."),
        (Brand::Missiles, true) => {
            format!("Уявна штукенція влучає! Град магічних стріл вражає: {whom}!")
        }
    }
}

fn blow_en(blow: ArtiBlow<'_>, whom: Option<&str>) -> String {
    let who = whom.unwrap_or("you");
    let your = match whom {
        Some(w) => crate::grammar::s_suffix(w),
        None => "your".into(),
    };
    let life = |force| if force { "animating force" } else { "life" };
    match blow {
        ArtiBlow::Brand(brand, applies) => brand_en(brand, applies, who),
        ArtiBlow::SlicesOpen => format!("You slice {who} wide open!"),
        ArtiBlow::YouSliceDeeply => format!("You slice deeply into {who}!"),
        ArtiBlow::CutsDeeply(by) => {
            format!(
                "{} cuts deeply into {who}!",
                by.unwrap_or("The razor-sharp blade")
            )
        }
        ArtiBlow::CutsInHalf => format!("The razor-sharp blade cuts {who} in half!"),
        ArtiBlow::YouMissWildly => format!("Somehow, you miss {who} wildly."),
        ArtiBlow::MissesWildly(by) => {
            let by = by.unwrap_or("Vorpal Blade");
            match whom {
                Some(_) => format!("Somehow, {by} misses wildly."),
                None => format!("Somehow, {by} misses you wildly."),
            }
        }
        ArtiBlow::SlicesThrough(neck) => format!("Vorpal Blade slices through {your} {neck}."),
        ArtiBlow::Beheads { decapitates: false } => format!("Vorpal Blade beheads {who}!"),
        ArtiBlow::Beheads { decapitates: true } => format!("Vorpal Blade decapitates {who}!"),
        ArtiBlow::Draws { by, force } => {
            let by = by.map_or("The black blade".into(), capitalize_first);
            match whom {
                Some(w) => format!("{by} draws the {} from {w}!", life(force)),
                None => format!("{by} drains your {}!", life(force)),
            }
        }
        ArtiBlow::DrainFelt { unholy, force } => {
            let what = if unholy { "unholy blade" } else { "object" };
            format!("You feel an {what} drain your {}!", life(force))
        }
    }
}

fn blow_uk(blow: ArtiBlow<'_>, whom: Option<&str>) -> String {
    let who = whom.unwrap_or("ви");
    let life = |force| {
        if force {
            "рушійну силу"
        } else {
            "життя"
        }
    };
    match blow {
        ArtiBlow::Brand(brand, applies) => brand_uk(brand, applies, who),
        ArtiBlow::SlicesOpen => format!("Ви розпанахуєте навстіж: {who}!"),
        ArtiBlow::YouSliceDeeply => format!("Ви глибоко врізаєтеся: {who}!"),
        ArtiBlow::CutsDeeply(by) => {
            let by = by.unwrap_or("Гострий як бритва клинок");
            format!("{by} завдає глибокої рани: {who}!")
        }
        ArtiBlow::CutsInHalf => format!("Гострий як бритва клинок розрубує навпіл: {who}!"),
        ArtiBlow::YouMissWildly => format!("Якимось дивом ви геть не влучаєте: {who}."),
        ArtiBlow::MissesWildly(by) => {
            let by = by.unwrap_or("Гостросічний меч");
            match whom {
                Some(_) => format!("Якимось дивом {by} геть не влучає."),
                None => format!("Якимось дивом {by} геть не влучає у вас."),
            }
        }
        ArtiBlow::SlicesThrough(_) => match whom {
            Some(w) => format!("Гостросічний меч проходить крізь шию: {w}."),
            None => "Гостросічний меч проходить крізь вашу шию.".into(),
        },
        ArtiBlow::Beheads { decapitates: false } => {
            format!("Гостросічний меч відтинає голову: {who}!")
        }
        ArtiBlow::Beheads { decapitates: true } => {
            format!("Гостросічний меч обезголовлює: {who}!")
        }
        ArtiBlow::Draws { by, force } => {
            let by = by.map_or("Чорний клинок".into(), capitalize_first);
            match whom {
                Some(w) => format!("{by} витягує {}: {w}!", life(force)),
                None => format!("{by} висмоктує з вас {}!", life(force)),
            }
        }
        ArtiBlow::DrainFelt { unholy, force } => {
            let what = match unholy {
                true => "нечестивий клинок",
                false => "якась річ",
            };
            format!("Ви відчуваєте, як {what} висмоктує з вас {}!", life(force))
        }
    }
}

impl Messages {
    /// C `artifact_hit`'s line about the target.
    // C: artifact.c artifact_hit
    pub fn artifact_blow(blow: ArtiBlow<'_>, whom: Option<&str>, locale: Locale) -> String {
        match locale {
            Locale::En => blow_en(blow, whom),
            Locale::Uk => blow_uk(blow, whom),
        }
    }

    /// C `artifact_hit`: a hallucinated beheading.
    // C: artifact.c artifact_hit
    pub fn good_job_henry(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Good job Henry, but that wasn't Anne.",
            Locale::Uk => "Гарна робота, Генріху, але то була не Анна.",
        }
    }

    /// C `throw_obj`: `obj` (C's `The(xname)`) is not in her hand.
    // C: dothrow.c throw_obj
    pub fn must_be_wielded(obj: &str, locale: Locale) -> String {
        let obj = capitalize_first(obj);
        match locale {
            Locale::En => format!("{obj} must be wielded before it can be thrown."),
            Locale::Uk => format!("{obj}: щоб це кинути, спершу візьміть його до рук."),
        }
    }

    /// C `throw_obj`: "It's too heavy."
    // C: dothrow.c throw_obj
    pub fn its_too_heavy(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "It's too heavy.",
            Locale::Uk => "Це заважко.",
        }
    }

    /// C `Mb_hit`: "The magic-absorbing blade stuns the jackal!"
    // C: artifact.c Mb_hit
    pub fn mb_strikes(verb: MbVerb, hallu: bool, whom: Option<&str>, locale: Locale) -> String {
        let word = verb.word(hallu, locale);
        match locale {
            Locale::En => {
                let who = whom.unwrap_or("you");
                format!("The magic-absorbing blade {word}s {who}!")
            }
            Locale::Uk => {
                let who = whom.unwrap_or("ви");
                format!("Клинок, що вбирає магію, {word}: {who}!")
            }
        }
    }

    /// C `Mb_hit`: "The probe is insightful."
    // C: artifact.c Mb_hit
    pub fn mb_insightful(hallu: bool, locale: Locale) -> &'static str {
        match (locale, hallu) {
            (Locale::En, false) => "The probe is insightful.",
            (Locale::En, true) => "The prod is insightful.",
            (Locale::Uk, false) => "Зондування дає багато знань.",
            (Locale::Uk, true) => "Штрикання дає багато знань.",
        }
    }

    /// C `Mb_hit`: "The jackal resists!"
    // C: artifact.c Mb_hit
    pub fn mb_resists(whom: Option<&str>, locale: Locale) -> String {
        match (locale, whom) {
            (Locale::En, Some(w)) => format!("{} resists!", capitalize_first(w)),
            (Locale::En, None) => "You resist!".into(),
            (Locale::Uk, Some(w)) => format!("{} опирається!", capitalize_first(w)),
            (Locale::Uk, None) => "Ви опираєтеся!".into(),
        }
    }

    /// C `Mb_hit`: "The jackal is stunned and confused!"
    // C: artifact.c Mb_hit
    pub fn mb_dazed(whom: Option<&str>, stun: bool, confuse: bool, locale: Locale) -> String {
        let end = if stun && confuse { '!' } else { '.' };
        let how = match (locale, stun, confuse) {
            (Locale::En, true, true) => "stunned and confused",
            (Locale::En, true, false) => "stunned",
            (Locale::En, false, _) => "confused",
            (Locale::Uk, true, true) => "приголомшення і сплутаність",
            (Locale::Uk, true, false) => "приголомшення",
            (Locale::Uk, false, _) => "сплутаність",
        };
        match (locale, whom) {
            (Locale::En, Some(w)) => format!("{} is {how}{end}", capitalize_first(w)),
            (Locale::En, None) => format!("You are {how}{end}"),
            (Locale::Uk, Some(w)) => format!("{} відчуває {how}{end}", capitalize_first(w)),
            (Locale::Uk, None) => format!("Ви відчуваєте {how}{end}"),
        }
    }

    /// C `Mb_hit`: the hero is cancelled.
    // C: artifact.c Mb_hit
    pub fn lose_magical_energy(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You lose magical energy!",
            Locale::Uk => "Ви втрачаєте магічну енергію!",
        }
    }

    /// C `Mb_hit`: a spellcaster is cancelled.
    // C: artifact.c Mb_hit
    pub fn absorb_magical_energy(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You absorb magical energy!",
            Locale::Uk => "Ви вбираєте магічну енергію!",
        }
    }
}
