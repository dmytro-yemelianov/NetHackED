//! The lines of the hero's change into a form she names or a new one of her
//! own (C polyself.c `polyself`, `newman`).
use crate::{t_monster, Messages};
use nethacked_data::roles::RaceId;
use nethacked_types::Locale;

/// A line of `polyself` or `newman`; the words are C's own simple names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeLine<'a> {
    FailToTransform,
    NeverHeard,
    CannotBecomeThose,
    /// The kind has its article.
    CannotBecome(&'a str),
    MergeWithScales,
    RevertsToScales(&'a str),
    NewFormUnhealthy,
    StillSlimed,
}

impl Messages {
    /// The words of `line`.
    // C: polyself.c polyself, newman
    pub fn change_line(line: ChangeLine<'_>, locale: Locale) -> String {
        use ChangeLine::*;
        if locale == Locale::Uk {
            return change_uk(line);
        }
        match line {
            FailToTransform => "You fail to transform!".into(),
            NeverHeard => "I've never heard of such monsters.".into(),
            CannotBecomeThose => "You can't polymorph into any of those.".into(),
            CannotBecome(kind) => format!("You can't polymorph into {kind}."),
            MergeWithScales => "You merge with your scaly armor.".into(),
            RevertsToScales(mail) => {
                format!("Your {mail} reverts to scales as you merge with them.")
            }
            NewFormUnhealthy => "Your new form doesn't seem healthy enough to survive.".into(),
            StillSlimed => "Your body transforms, but there is still slime on you.".into(),
        }
    }

    /// C `newman`'s `polyman("You feel like a new %s!", newform)`.
    // C: polyself.c newman
    pub fn new_man(race: RaceId, female: bool, locale: Locale) -> String {
        // C urace.individual, which only the human race has, or its noun
        let (en, uk) = match race {
            RaceId::Human if female => ("woman", "жінкою"),
            RaceId::Human => ("man", "чоловіком"),
            RaceId::Elf => ("elf", "ельфом"),
            RaceId::Dwarf => ("dwarf", "дворфом"),
            RaceId::Gnome => ("gnome", "гномом"),
            RaceId::Orc => ("orc", "орком"),
        };
        match locale {
            Locale::En => format!("You feel like a new {en}!"),
            Locale::Uk => format!("Ви мов народилися наново: ви почуваєтеся {uk}!"),
        }
    }

    /// C `you_unwere`.
    // C: were.c you_unwere
    pub fn feel_purified(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You feel purified.",
            Locale::Uk => "Ви почуваєтеся очищеними.",
        }
    }

    /// C `peffect_polymorph`.
    // C: potion.c peffect_polymorph
    pub fn feel_strange(hallucinating: bool, locale: Locale) -> &'static str {
        match (locale, hallucinating) {
            (Locale::En, true) => "You feel a little normal.",
            (Locale::En, false) => "You feel a little strange.",
            (Locale::Uk, true) => "Ви почуваєтеся трохи нормально.",
            (Locale::Uk, false) => "Ви почуваєтеся трохи дивно.",
        }
    }
}

fn change_uk(line: ChangeLine<'_>) -> String {
    use ChangeLine::*;
    match line {
        FailToTransform => "Вам не вдається перетворитися!".into(),
        NeverHeard => "Про таких чудовиськ ніхто не чув.".into(),
        CannotBecomeThose => "Ви не можете перетворитися на таке.".into(),
        CannotBecome(kind) => {
            let bare = kind
                .split_once(' ')
                .map_or(kind, |(first, rest)| match first {
                    "a" | "an" | "the" => rest,
                    _ => kind,
                });
            format!(
                "Ви не можете перетворитися на таке: {}.",
                t_monster(bare, Locale::Uk)
            )
        }
        MergeWithScales => "Ви зростаєтеся зі своєю лускою.".into(),
        RevertsToScales(_) => "Ваш обладунок знову стає лускою, і ви зростаєтеся з нею.".into(),
        NewFormUnhealthy => "Схоже, ваша нова подоба заслабка, щоб вижити.".into(),
        StillSlimed => "Ваше тіло змінюється, але слиз на вас лишається.".into(),
    }
}
