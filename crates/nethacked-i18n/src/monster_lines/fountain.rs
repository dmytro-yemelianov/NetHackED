//! The lines of fountains (fountain.c), card F1; those of sinks are in
//! `sink.rs`.
// not modelled: hliquid, a hallucinating hero's liquid, for "water" (M7)

use super::dig::surface_nom_uk;
use super::MonHand;
use crate::monnam::{a_monnam, a_monnam_cap, MonsterView, Sex};
use crate::{makeplural, Locale, Messages};

/// What a fountain does, in lines without a name in them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FountainLine {
    /// `dowatersnakes`.
    Snakes,
    /// `dowatersnakes`, `dowaterdemon`: the species is gone.
    Bubbles,
    /// `dowaterdemon` of a blind hero.
    Evil,
    /// `dowaternymph` without a nymph.
    BubblePops,
    /// `gush`.
    Gushes,
    /// `dogushforth` without a pool.
    ThirstQuenched,
    Sprays,
    /// `dofindgem`.
    SpotGem,
    FeelGem,
    /// `dryup`.
    Trickle,
    DriesUp,
    /// `drinkfountain`.
    FeelGreat,
    VaporEscapes,
    CoolDraught,
    SelfKnowledge,
    Subsides,
    Foul,
    Contaminated,
    NoGood,
    Transparent,
    SelfConscious,
    ThenPasses,
    ButDisappears,
    BadBreath,
    LikeNothing,
    Tepid,
}

impl FountainLine {
    pub fn text(self, locale: Locale) -> &'static str {
        let (en, uk) = self.effect().unwrap_or_else(|| self.drink());
        match locale {
            Locale::En => en,
            Locale::Uk => uk,
        }
    }

    /// The effects that a dip and a drink share.
    fn effect(self) -> Option<(&'static str, &'static str)> {
        Some(match self {
            Self::Snakes => (
                "An endless stream of snakes pours forth!",
                "Нескінченний потік змій ринув назовні!",
            ),
            Self::Bubbles => (
                "The fountain bubbles furiously for a moment, then calms.",
                "Фонтан якусь мить шалено вирує, а тоді стихає.",
            ),
            Self::Evil => (
                "You feel the presence of evil.",
                "Ви відчуваєте присутність зла.",
            ),
            Self::BubblePops => (
                "A large bubble rises to the surface and pops.",
                "Велика бульбашка спливає на поверхню й лускає.",
            ),
            Self::Gushes => (
                "Water gushes forth from the overflowing fountain!",
                "Вода ринула з переповненого фонтана!",
            ),
            Self::ThirstQuenched => ("Your thirst is quenched.", "Ви втамували спрагу."),
            Self::Sprays => ("Water sprays all over you.", "Вас оббризкує водою."),
            Self::SpotGem => (
                "You spot a gem in the sparkling waters!",
                "Ви помічаєте самоцвіт у блискучій воді!",
            ),
            Self::FeelGem => ("You feel a gem here!", "Ви намацуєте тут самоцвіт!"),
            Self::Trickle => ("The flow reduces to a trickle.", "Потік слабшає до цівки."),
            Self::DriesUp => ("The fountain dries up!", "Фонтан пересихає!"),
            _ => return None,
        })
    }

    /// `drinkfountain`'s own.
    fn drink(self) -> (&'static str, &'static str) {
        match self {
            Self::FeelGreat => (
                "Wow!  This makes you feel great!",
                "Ого!  Від цього ви почуваєтеся чудово!",
            ),
            Self::VaporEscapes => (
                "A wisp of vapor escapes the fountain...",
                "З фонтана виривається цівка пари...",
            ),
            Self::CoolDraught => (
                "The cool draught refreshes you.",
                "Прохолодний ковток вас освіжає.",
            ),
            Self::SelfKnowledge => ("You feel self-knowledgeable...", "Ви пізнаєте себе..."),
            Self::Subsides => ("The feeling subsides.", "Це відчуття минає."),
            Self::Foul => (
                "The water is foul!  You gag and vomit.",
                "Вода смердюча!  Ви давитеся й блюєте.",
            ),
            Self::Contaminated => ("The water is contaminated!", "Вода отруєна!"),
            Self::NoGood => ("This water's no good!", "Ця вода нікуди не годиться!"),
            Self::Transparent => ("You feel transparent.", "Ви почуваєтеся прозорими."),
            Self::SelfConscious => (
                "You feel very self-conscious.",
                "Ви почуваєтеся дуже ніяково.",
            ),
            Self::ThenPasses => ("Then it passes.", "Потім це минає."),
            Self::ButDisappears => ("But it disappears.", "Але він зникає."),
            Self::LikeNothing => ("The water tastes like nothing.", "Вода зовсім без смаку."),
            Self::BadBreath => (
                "This water gives you bad breath!",
                "Від цієї води у вас тхне з рота!",
            ),
            _ => (
                "This tepid water is tasteless.",
                "Ця тепла вода не має смаку.",
            ),
        }
    }
}

/// What a dip into a fountain says (`dipfountain`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DipLine {
    FreezingMist,
    FountainDisappears,
    HandReaches,
    HandRetreats,
    Glows,
    Loss,
    Chill,
    Bath,
    LostGold,
    Coins,
    /// `nothing_seems_to_happen`.
    Nothing,
}

impl DipLine {
    pub fn text(self, locale: Locale) -> &'static str {
        let (en, uk) = match self {
            Self::FreezingMist => (
                "A freezing mist rises from the water and envelopes the sword.",
                "Крижаний туман здіймається з води й огортає меч.",
            ),
            Self::FountainDisappears => ("The fountain disappears!", "Фонтан зникає!"),
            Self::HandReaches => (
                "From the murky depths, a hand reaches up to bless the sword.",
                "З темних глибин здіймається рука, щоб благословити меч.",
            ),
            Self::HandRetreats => (
                "As the hand retreats, the fountain disappears!",
                "Рука ховається, і фонтан зникає!",
            ),
            Self::Glows => (
                "The water glows for a moment.",
                "Вода якусь мить світиться.",
            ),
            Self::Loss => (
                "A feeling of loss comes over you.",
                "Вас охоплює відчуття втрати.",
            ),
            Self::Chill => ("You feel a sudden chill.", "Ви раптом відчуваєте холод."),
            Self::Bath => (
                "An urge to take a bath overwhelms you.",
                "Вас охоплює бажання викупатися.",
            ),
            Self::LostGold => (
                "You lost some of your gold in the fountain!",
                "Ви загубили у фонтані частину свого золота!",
            ),
            Self::Coins => (
                "Far below you, you see coins glistening in the water.",
                "Далеко внизу ви бачите монети, що виблискують у воді.",
            ),
            Self::Nothing => ("Nothing seems to happen.", "Здається, нічого не сталося."),
        };
        match locale {
            Locale::En => en,
            Locale::Uk => uk,
        }
    }
}

/// The nominative of what a hero floats above: a square of water by its name,
/// else C's `surface()`.
pub(crate) fn below_uk(what: &str) -> &'static str {
    match what {
        "pool of water" => "водойма",
        "shallow sea" => "мілке море",
        "swamp" => "болото",
        "pond" => "ставок",
        "moat" => "рів",
        "wall of water" => "стіна води",
        other => surface_nom_uk(other),
    }
}

/// The plural of `body_part(HAND)`, nominative and accusative.
fn hands_uk(hand: MonHand) -> &'static str {
    match hand {
        MonHand::Hand => "руки",
        MonHand::Claw | MonHand::Foreclaw => "кігті",
        MonHand::Paw | MonHand::Pedipalp => "лапи",
        MonHand::Forehoof => "копита",
        MonHand::Wing => "крила",
        MonHand::Tentacle => "щупальця",
        MonHand::PectoralFin => "плавці",
        MonHand::Ray => "промені",
        _ => "кінцівки",
    }
}

/// `fingers_or_gloves(TRUE)`.
pub(crate) fn fingers_uk(what: &str) -> &'static str {
    match what {
        "fingers" => "пальці",
        "gloves" => "рукавиці",
        "gauntlets" => "латні рукавиці",
        _ => "кінцівки",
    }
}

impl Messages {
    /// `dowatersnakes` of a blind hero, after `You_hear`'s opening.
    pub fn something_hissing(you_hear: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{you_hear} something hissing!"),
            Locale::Uk => format!("{you_hear}, як щось шипить!"),
        }
    }

    /// `dowaternymph` of a blind hero, after `You_hear`'s opening: the
    /// nymph's voice, or the bubble without her.
    pub fn nymph_heard(you_hear: &str, voice: bool, locale: Locale) -> String {
        let what = match (locale, voice) {
            (Locale::En, true) => " a seductive voice.",
            (Locale::En, false) => " a loud pop.",
            (Locale::Uk, true) => " спокусливий голос.",
            (Locale::Uk, false) => " гучний хлопок.",
        };
        format!("{you_hear}{what}")
    }

    /// `dowaterdemon`: "You unleash a water demon!".
    pub fn you_unleash(mon: &MonsterView, locale: Locale) -> String {
        let who = a_monnam(mon, locale);
        match locale {
            Locale::En => format!("You unleash {who}!"),
            Locale::Uk => format!("Ви випускаєте на волю: {who}!"),
        }
    }

    /// `dowaterdemon`: the wish of a grateful demon.
    pub fn grateful_for_release(who: Sex, locale: Locale) -> String {
        let (his, he) = (who.his(locale), who.he(locale));
        match locale {
            Locale::En => format!("Grateful for {his} release, {he} grants you a wish!"),
            Locale::Uk => format!("На подяку за звільнення {he} виконає ваше бажання!"),
        }
    }

    /// `dowaternymph`: "You attract a water nymph!".
    pub fn you_attract(mon: &MonsterView, locale: Locale) -> String {
        let who = a_monnam(mon, locale);
        match locale {
            Locale::En => format!("You attract {who}!"),
            Locale::Uk => format!("Ви приваблюєте: {who}!"),
        }
    }

    /// `watchman_warn_fountain` for a hero who is not deaf.
    pub fn watchman_yells(watchman: &MonsterView, locale: Locale) -> String {
        let who = a_monnam_cap(watchman, locale);
        match locale {
            Locale::En => format!("{who} yells:"),
            Locale::Uk => format!("{who} кричить:"),
        }
    }

    /// `watchman_warn_fountain`: what he yells.
    pub fn stop_using_that_fountain(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Hey, stop using that fountain!",
            Locale::Uk => "Гей, дайте спокій цьому фонтану!",
        }
    }

    /// `watchman_warn_fountain` for a deaf hero; `gesture` is
    /// [`Messages::angry_gesture`].
    pub fn earnestly(mon: &MonsterView, gesture: &str, locale: Locale) -> String {
        let who = a_monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} earnestly {gesture}!"),
            Locale::Uk => format!("{who} наполегливо {gesture}!"),
        }
    }

    /// `drinkfountain`: the poison does her no harm; `fruit` is
    /// `fruitname(FALSE)`.
    pub fn runoff_from_farm(fruit: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Perhaps it is runoff from the nearby {fruit} farm."),
            Locale::Uk => format!(
                "Мабуть, це стоки із сусідньої ферми ({}).",
                crate::t_item(fruit, locale)
            ),
        }
    }

    /// `drinkfountain`, after `You_see`'s opening.
    pub fn image_stalking_you(you_see: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{you_see} an image of someone stalking you."),
            Locale::Uk => format!("{you_see} образ того, хто вас переслідує."),
        }
    }

    /// `dipfountain`: `arm` is `body_part(ARM)`.
    pub fn tingling_runs_up(arm: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("A strange tingling runs up your {arm}."),
            Locale::Uk if arm == "arm" => "Дивне поколювання пробігає вашою рукою вгору.".into(),
            Locale::Uk => "Дивне поколювання пробігає вашою кінцівкою вгору.".into(),
        }
    }

    /// `wash_hands`: `hand` is `body_part(HAND)`, which C makes plural.
    pub fn you_wash_hands(gloved: bool, hand: MonHand, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let gloved = if gloved { "gloved " } else { "" };
                format!(
                    "You wash your {gloved}{} in the water.",
                    makeplural(hand.en())
                )
            }
            Locale::Uk => {
                let gloved = if gloved { " в рукавицях" } else { "" };
                format!("Ви миєте у воді {}{gloved}.", hands_uk(hand))
            }
        }
    }

    /// C `use_lamp` (apply.c): a cursed lamp; `what` is `fingers_or_gloves(TRUE)`.
    pub fn lamp_spills(what: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("The lamp spills and covers your {what} with oil."),
            Locale::Uk => format!(
                "Лампа проливається, і олія вкриває ваші {}.",
                fingers_uk(what)
            ),
        }
    }

    /// C `use_lamp` (apply.c): `it` is `Tobjnam(obj, "flicker")`, a cursed light.
    pub fn flickers_and_dies(it: &str, plural: bool, locale: Locale) -> String {
        match (locale, plural) {
            (Locale::En, false) => format!("{it} for a moment, then dies."),
            (Locale::En, true) => format!("{it} for a moment, then die."),
            (Locale::Uk, false) => format!("{it} на мить блимає й гасне."),
            (Locale::Uk, true) => format!("{it} на мить блимають і гаснуть."),
        }
    }

    /// `wash_hands` and `dipsink`: `what` is `fingers_or_gloves(TRUE)`,
    /// which are `still` slippery or no longer.
    pub fn slippery(what: &str, still: bool, locale: Locale) -> String {
        match (locale, still) {
            (Locale::En, false) => format!("Your {what} are no longer slippery."),
            (Locale::En, true) => format!("Your {what} are still slippery."),
            (Locale::Uk, false) => format!("Ваші {} більше не слизькі.", fingers_uk(what)),
            (Locale::Uk, true) => format!("Ваші {} досі слизькі.", fingers_uk(what)),
        }
    }
}
