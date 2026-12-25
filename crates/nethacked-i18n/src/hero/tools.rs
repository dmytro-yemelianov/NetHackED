//! The lines of the towel, the can of grease and the stones that things are
//! rubbed on: C apply.c `use_towel`, `use_grease`, `use_stone`.

use nethacked_types::Locale;

use crate::monster_lines::GasLook;
use crate::Messages;

/// What a cursed towel pushes on her face.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Eyewear {
    Lenses,
    OtherTowel,
    Blindfold,
}

/// How a cursed towel leaves what she wears over her eyes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Pushed {
    CockEyed,
    Crooked,
    Off,
}

/// The lines of the three tools that name nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum ToolLine {
    TowelIsWorn,
    GlopOff,
    /// A gem breaks on a cursed touchstone unseen.
    FeelShatter,
    PrettyShards,
    Scritch,
    Fractals,
    Wetstone,
}

impl ToolLine {
    /// The line in the player's language.
    pub fn text(self, locale: Locale) -> &'static str {
        let (en, uk) = match self {
            Self::TowelIsWorn => (
                "You cannot use it while you're wearing it!",
                "Ви не можете скористатися рушником, поки він на вас!",
            ),
            Self::GlopOff => ("You've got the glop off.", "Ви стерли з себе цю гидоту."),
            Self::FeelShatter => (
                "You feel something shatter.",
                "Ви відчуваєте, як щось розлітається на друзки.",
            ),
            Self::PrettyShards => (
                "Oh, wow, look at the pretty shards.",
                "Ого, гляньте, які гарні скалочки.",
            ),
            Self::Scritch => ("\"scritch, scritch\"", "\"шкряб, шкряб\""),
            Self::Fractals => ("Oh wow, man: Fractals!", "Ого, чуваче: фрактали!"),
            Self::Wetstone => (
                "You must think this is a wetstone, do you?",
                "Ви, мабуть, гадаєте, що це мокрий камінь?",
            ),
        };
        match locale {
            Locale::En => en,
            Locale::Uk => uk,
        }
    }
}

/// The colour of what is left on the stone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Streak {
    /// An index of `c_obj_colors`.
    Color(u8),
    Waxy,
    Wooden,
    Golden,
    Silvery,
}

impl Streak {
    fn text(self) -> (&'static str, &'static str) {
        match self {
            // C decl.c c_obj_colors: here no colour is "transparent"
            Self::Color(8) => ("transparent", "прозорого кольору"),
            Self::Color(n) => {
                let (en, uk) = GasLook::Color(n.into()).text();
                (en, uk)
            }
            Self::Waxy => ("waxy", "воску"),
            Self::Wooden => ("wooden", "дерева"),
            Self::Golden => ("golden", "золота"),
            Self::Silvery => ("silvery", "срібла"),
        }
    }

    fn uk(self) -> String {
        match self {
            Self::Color(n) if n != 8 => format!("{} кольору", self.text().1),
            _ => self.text().1.into(),
        }
    }
}

fn hands_uk(hands: &str) -> &str {
    match hands {
        "gloves" | "gauntlets" | "fingers" => crate::monster_lines::fingers_uk(hands),
        _ => crate::monster_lines::parts_uk(hands),
    }
}

impl Messages {
    /// C `use_towel`: `hand` is `body_part(HAND)`.
    pub fn no_free_hand_for_it(hand: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You have no free {hand}!"),
            Locale::Uk => "У вас немає вільної руки!".into(),
        }
    }

    /// C `use_towel`, cursed: the hands are greased, again if `old`.
    pub fn hands_get_slimy(hands: &str, old: bool, locale: Locale) -> String {
        match (locale, old) {
            (Locale::En, true) => format!("Your {hands} are filthier than ever!"),
            (Locale::En, false) => format!("Your {hands} get slimy!"),
            (Locale::Uk, true) => format!("Ваші {} брудні, як ніколи!", hands_uk(hands)),
            (Locale::Uk, false) => format!("Ваші {} вкриваються слизом!", hands_uk(hands)),
        }
    }

    /// C `use_towel`, cursed: gunk on her face, `more` than was there.
    pub fn face_has_gunk(face: &str, more: bool, locale: Locale) -> String {
        match (locale, more) {
            (Locale::En, true) => format!("Yecch!  Your {face} has more gunk on it!"),
            (Locale::En, false) => format!("Yecch!  Your {face} now has gunk on it!"),
            (Locale::Uk, true) => "Тьху!  На вашому обличчі ще більше бруду!".into(),
            (Locale::Uk, false) => "Тьху!  Тепер ваше обличчя в бруді!".into(),
        }
    }

    /// C `use_towel`, cursed: what covers her eyes is pushed.
    pub fn you_push_eyewear(what: Eyewear, how: Pushed, locale: Locale) -> String {
        let (en, uk) = match what {
            Eyewear::Lenses => ("lenses", "лінзи"),
            Eyewear::OtherTowel => ("other towel", "інший рушник"),
            Eyewear::Blindfold => ("blindfold", "пов'язку"),
        };
        match (locale, how) {
            (Locale::En, Pushed::CockEyed) => format!("You push your {en} cock-eyed."),
            (Locale::En, Pushed::Crooked) => format!("You push your {en} crooked."),
            (Locale::En, Pushed::Off) => format!("You push your {en} off."),
            (Locale::Uk, Pushed::CockEyed) => format!("Ви зсуваєте {uk} набакир."),
            (Locale::Uk, Pushed::Crooked) => format!("Ви перекошуєте {uk}."),
            (Locale::Uk, Pushed::Off) => format!("Ви зіштовхуєте {uk} з обличчя."),
        }
    }

    /// C `use_towel`: `hands` are hands or what gloves are called.
    pub fn you_wipe_off_your(hands: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You wipe off your {hands}."),
            Locale::Uk => format!("Ви витираєте {}.", hands_uk(hands)),
        }
    }

    /// C `use_towel`: the cream is off, though something else blinds her.
    pub fn face_feels_clean(face: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Your {face} feels clean now."),
            Locale::Uk => "Тепер ваше обличчя чисте на дотик.".into(),
        }
    }

    /// C `use_towel`: nothing to wipe off.
    pub fn already_clean(face: &str, hands: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Your {face} and {hands} are already clean."),
            Locale::Uk => format!("Ваші обличчя й {} уже чисті.", hands_uk(hands)),
        }
    }

    /// C `use_grease`: `what` is `yname`.
    pub fn you_grease(what: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You cover {what} with a thick layer of grease."),
            Locale::Uk => format!("Ви вкриваєте товстим шаром мастила: {what}."),
        }
    }

    /// C `use_grease`: a cursed can.
    pub fn grease_all_over(fingers: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Some of the grease gets all over your {fingers}."),
            Locale::Uk => format!(
                "Частина мастила розтікається на ваші {}.",
                hands_uk(fingers)
            ),
        }
    }

    /// C `use_grease` of `-`.
    pub fn you_coat_with_grease(fingers: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You coat your {fingers} with grease."),
            Locale::Uk => format!("Ви змащуєте свої {}.", hands_uk(fingers)),
        }
    }

    /// C `use_grease`: `who` is `Tobjnam` with "are", or "seem" when she
    /// does not know the charges.
    pub fn can_is_empty(who: &str, known: bool, locale: Locale) -> String {
        match (locale, known) {
            (Locale::En, true) => format!("{who} empty."),
            (Locale::En, false) => format!("{who} to be empty."),
            (Locale::Uk, true) => format!("Порожньо: {who}."),
            (Locale::Uk, false) => format!("Здається, порожньо: {who}."),
        }
    }

    /// C `use_stone`: `what` is `the(xname)`.
    pub fn cant_rub_on_itself(what: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You can't rub {what} on itself."),
            Locale::Uk => format!("Предмет не можна потерти об самого себе: {what}."),
        }
    }

    /// C `use_stone`: `what` is `the(xname)`, `one` of a stack.
    pub fn sharp_crack_shatters(what: &str, one: bool, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let one = if one { "one of " } else { "" };
                format!("A sharp crack shatters {one}{what}.")
            }
            Locale::Uk => format!("Різкий тріск, і на друзки розлітається: {what}."),
        }
    }

    /// C `use_stone`: `who` is `Tobjnam`, "look" for a cloth that polishes,
    /// "are" for a liquid that wets.
    pub fn stone_a_little(who: &str, polished: bool, locale: Locale) -> String {
        match (locale, polished) {
            (Locale::En, true) => format!("{who} a little more polished now."),
            (Locale::En, false) => format!("{who} a little wetter now."),
            (Locale::Uk, true) => format!("Тепер блищить трохи краще: {who}."),
            (Locale::Uk, false) => format!("Тепер трохи мокріше: {who}."),
        }
    }

    /// C `use_stone`: scratch marks, or streaks, on the stone or `stones`.
    pub fn marks_on_stone(
        scratch: bool,
        color: Option<Streak>,
        stones: bool,
        locale: Locale,
    ) -> Option<String> {
        let (en, uk) = match stones {
            true => ("stones", "каменях"),
            false => ("stone", "камені"),
        };
        Some(match (locale, scratch, color) {
            (_, false, None) => return None,
            (Locale::En, true, None) => format!("You make scratch marks on the {en}."),
            (Locale::En, true, Some(c)) => {
                format!("You make {} scratch marks on the {en}.", c.text().0)
            }
            (Locale::En, false, Some(c)) => {
                format!("You see {} streaks on the {en}.", c.text().0)
            }
            (Locale::Uk, true, None) => format!("Ви лишаєте подряпини на {uk}."),
            (Locale::Uk, true, Some(c)) => format!("Ви лишаєте на {uk} подряпини {}.", c.uk()),
            (Locale::Uk, false, Some(c)) => format!("Ви бачите на {uk} смуги {}.", c.uk()),
        })
    }
}
