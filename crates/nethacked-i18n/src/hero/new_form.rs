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

/// How holy or unholy water tastes to her.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HolyDrink {
    Burns,
    Proud,
    Awe,
    Dread,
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

    /// C `urace.individual` of her sex, which only the human race has, or the noun.
    // C: role.c races
    pub fn race_individual(race: RaceId, female: bool) -> &'static str {
        match race {
            RaceId::Human if female => "woman",
            RaceId::Human => "man",
            RaceId::Elf => "elf",
            RaceId::Dwarf => "dwarf",
            RaceId::Gnome => "gnome",
            RaceId::Orc => "orc",
        }
    }

    /// C `newman`'s `polyman("You feel like a new %s!", newform)`.
    // C: polyself.c newman
    pub fn new_man(race: RaceId, female: bool, locale: Locale) -> String {
        let en = Self::race_individual(race, female);
        let uk = match race {
            RaceId::Human if female => "жінкою",
            RaceId::Human => "чоловіком",
            RaceId::Elf => "ельфом",
            RaceId::Dwarf => "дворфом",
            RaceId::Gnome => "гномом",
            RaceId::Orc => "орком",
        };
        match locale {
            Locale::En => format!("You feel like a new {en}!"),
            Locale::Uk => format!("Ви мов народилися наново: ви почуваєтеся {uk}!"),
        }
    }

    /// C `ugolemeffects`.
    // C: polyself.c ugolemeffects
    pub fn better_than_before(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Strangely, you feel better than before.",
            Locale::Uk => "Дивно, але вам краще, ніж було.",
        }
    }

    /// C `slimed_to_death`: life-saved, but her kind is gone. The other form,
    /// "Yes, you do.", answers the debug mode's refusal to die.
    // C: timeout.c slimed_to_death
    pub fn slime_genocided(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Unfortunately, green slime has been genocided...",
            Locale::Uk => "На жаль, зеленого слизу більше не існує...",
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

    /// C `do_wear.c dotakeoff` of a dragon, whose scales are always scales.
    pub fn scales_merged(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "The dragon scales are merged with your skin!",
            Locale::Uk => "Драконяча луска зрослася з вашою шкірою!",
        }
    }

    /// C `do_wear.c armor_or_accessory_off` of a dragon's own scales.
    pub fn scales_embedded(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You can't take that off; it's embedded.",
            Locale::Uk => "Ви не можете зняти це: воно вросло у вас.",
        }
    }

    /// C `peffect_water`: holy or unholy water drunk.
    // C: potion.c peffect_water
    pub fn holy_drink(line: HolyDrink, locale: Locale) -> &'static str {
        match (line, locale) {
            (HolyDrink::Burns, Locale::En) => "This burns like acid!",
            (HolyDrink::Burns, Locale::Uk) => "Це пече, мов кислота!",
            (HolyDrink::Proud, Locale::En) => "You feel quite proud of yourself.",
            (HolyDrink::Proud, Locale::Uk) => "Ви дуже пишаєтеся собою.",
            (HolyDrink::Awe, Locale::En) => "You feel full of awe.",
            (HolyDrink::Awe, Locale::Uk) => "Вас сповнює благоговіння.",
            (HolyDrink::Dread, Locale::En) => "You feel full of dread.",
            (HolyDrink::Dread, Locale::Uk) => "Вас сповнює жах.",
        }
    }

    /// C `peffect_water`: `beast` is the were creature she was.
    // C: potion.c peffect_water
    pub fn affinity_disappears(beast: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Your affinity to {} disappears!", crate::makeplural(beast)),
            Locale::Uk => {
                let beast = t_monster(beast, locale);
                format!("Ваш потяг до подоби «{beast}» зникає!")
            }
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
