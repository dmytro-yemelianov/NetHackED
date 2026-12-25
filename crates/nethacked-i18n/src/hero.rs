//! Hero progression and endings messages. Owned by the sim lane (M2).
use crate::Messages;
use nethacked_types::{DoorState, Locale};
mod artifact;
mod artifact_hit;
mod asks;
mod attacks;
mod ball;
mod camera;
mod end;
mod food_tools;
mod found_out;
mod genocide;
mod glob;
mod helpless;
mod invoke;
mod items;
mod killers;
mod lights;
mod marked_things;
mod meal;
mod meal_words;
mod new_form;
mod occupation;
mod odd_blow;
mod polymon;
mod polyself;
mod powers;
mod sear;
mod set_traps;
mod sick;
mod splash;
mod stairs;
mod tins;
mod tools;
mod touch;

pub use artifact::Glowing;
pub use artifact_hit::{ArtiBlow, Brand, MbVerb};
pub use ball::{BallLine, PulledOutOf};
pub use food_tools::FoodToolLine;
pub use found_out::HeroFound;
pub use genocide::{DeadInside, NoSuchClass};
pub use glob::GlobLine;
pub use invoke::InvokeLine;
pub use items::MealRisk;
pub use lights::{Candles, LightAt};
pub use marked_things::MarkedLine;
pub use meal::MealLine;
pub use meal_words::{Conveyed, Taste};
pub use new_form::{ChangeLine, HolyDrink};
pub use odd_blow::EggBlow;
pub use polymon::FormLine;
pub use powers::{CantHide, GazeLine, Hiding, PowerLine};
pub use sear::Seared;
pub use set_traps::{CantSetTrap, DropsFrom, FigurineLine, FigurineSet, Hides, TrapWork};
pub use sick::{HatchedFrom, Nausea, VomitLine};
pub use splash::Splash;
pub use stairs::StairPassage;
pub use tins::{Sailor, TinLine, TinMeat};
pub use tools::{Eyewear, Pushed, Streak, ToolLine};
pub use touch::WontBeHeld;

/// C's `ceiling()` text in Ukrainian, accusative.
pub(crate) fn ceiling_uk(what: &str) -> &'static str {
    match what {
        "vault's ceiling" => "стелю сховища",
        "temple's ceiling" => "стелю храму",
        "shop's ceiling" => "стелю крамниці",
        "water above" => "воду вгорі",
        "sky" => "небо",
        "flames above" => "полум'я вгорі",
        "expanse above" => "простір угорі",
        "water's surface" => "поверхню води",
        "rock cavern" => "кам'яне склепіння",
        _ => "стелю",
    }
}

impl Messages {
    /// C `test_move` (hack.c:1119, 1132): a closed door straight ahead,
    /// bumped into by an `impaired` hero, or named.
    pub fn closed_door_ahead(impaired: bool, locale: Locale) -> &'static str {
        match (locale, impaired) {
            (Locale::En, true) => "Ouch!  You bump into a door.",
            (Locale::En, false) => "That door is closed.",
            (Locale::Uk, true) => "Ой!  Ви врізаєтесь у двері.",
            (Locale::Uk, false) => "Ці двері зачинені.",
        }
    }

    /// C `lock.c doopen_indir`: the door did not give way.
    pub fn door_resists(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "The door resists!",
            Locale::Uk => "Двері не піддаються!",
        }
    }

    /// C `lock.c doopen_indir` `pline("This door%s.", mesg)` for a door
    /// that is not closed; `Closed` reads as locked (C's `default` arm).
    pub fn this_door(state: DoorState, locale: Locale) -> &'static str {
        match (state, locale) {
            (DoorState::Broken, Locale::En) => "This door is broken.",
            (DoorState::Broken, Locale::Uk) => "Ці двері зламані.",
            (DoorState::NoDoor, Locale::En) => "This doorway has no door.",
            (DoorState::NoDoor, Locale::Uk) => "У цьому проході немає дверей.",
            (DoorState::Open, Locale::En) => "This door is already open.",
            (DoorState::Open, Locale::Uk) => "Ці двері вже відчинені.",
            (DoorState::Closed | DoorState::Locked, Locale::En) => "This door is locked.",
            (DoorState::Closed | DoorState::Locked, Locale::Uk) => "Ці двері замкнені.",
        }
    }

    /// C `lock.c doclose`: a door that needs no push.
    pub fn door_already_closed(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "This door is already closed.",
            Locale::Uk => "Ці двері вже зачинені.",
        }
    }

    /// C `lock.c doopen_indir`: `You("%s no door there.", Blind ? "feel" : "see")`.
    pub fn no_door_there(blind: bool, locale: Locale) -> &'static str {
        match (locale, blind) {
            (Locale::En, false) => "You see no door there.",
            (Locale::En, true) => "You feel no door there.",
            (Locale::Uk, false) => "Ви не бачите там дверей.",
            (Locale::Uk, true) => "Ви не намацуєте там дверей.",
        }
    }
}

/// C `attrib.c plusattr[]`, `minusattr[]` and `attrname[]` by `A_STR`..`A_CHA`,
/// with Ukrainian comparative adverbs, plural adjectives and nouns.
const PLUS: [(&str, &str, &str); 6] = [
    ("strong", "сильніше", "сильні"),
    ("smart", "розумніше", "розумні"),
    ("wise", "мудріше", "мудрі"),
    ("agile", "спритніше", "спритні"),
    ("tough", "витриваліше", "витривалі"),
    ("charismatic", "чарівніше", "чарівні"),
];
const MINUS: [(&str, &str, &str); 6] = [
    ("weak", "слабше", "слабкі"),
    ("stupid", "дурніше", "дурні"),
    ("foolish", "нерозважливіше", "нерозважливі"),
    ("clumsy", "незграбніше", "незграбні"),
    ("fragile", "кволіше", "кволі"),
    ("repulsive", "відразливіше", "відразливі"),
];
const ATTRNAME: [(&str, &str); 6] = [
    ("strength", "сила"),
    ("intelligence", "кмітливість"),
    ("wisdom", "мудрість"),
    ("dexterity", "спритність"),
    ("constitution", "витривалість"),
    ("charisma", "привабливість"),
];

/// C `attrib.c exertext[][]` (Int and Cha are never exercised).
const EXERTEXT: [(&str, &str, &str, &str); 6] = [
    (
        "exercising diligently",
        "exercising properly",
        "Мабуть, ви старанно тренувалися.",
        "Ви, мабуть, тренувалися не так, як слід.",
    ),
    ("", "", "", ""),
    (
        "very observant",
        "paying attention",
        "Мабуть, ви були дуже спостережливі.",
        "Ви, мабуть, були неуважні.",
    ),
    (
        "working on your reflexes",
        "working on reflexes lately",
        "Мабуть, ви працювали над рефлексами.",
        "Ви, мабуть, останнім часом не працювали над рефлексами.",
    ),
    (
        "leading a healthy life-style",
        "watching your health",
        "Мабуть, ви вели здоровий спосіб життя.",
        "Ви, мабуть, не стежили за здоров'ям.",
    ),
    ("", "", "", ""),
];

impl Messages {
    /// C `adjattrib`: `You_feel("%s%s!", very, attrstr)` after a change of
    /// attribute `attr` (`A_STR`..`A_CHA`); `very` for a change of 2 or more.
    pub fn attr_feel(attr: usize, gain: bool, very: bool, locale: Locale) -> String {
        let (en, uk, _) = if gain { PLUS[attr] } else { MINUS[attr] };
        match (locale, very) {
            (Locale::En, _) => format!("You feel {}{en}!", if very { "very " } else { "" }),
            (Locale::Uk, false) => format!("Ви почуваєтеся {uk}!"),
            (Locale::Uk, true) => format!("Ви почуваєтеся значно {uk}!"),
        }
    }

    /// C `adjattrib` when nothing changed: "You're already as strong as you
    /// can get." (`currently` when worn items hold the value back).
    pub fn attr_at_limit(attr: usize, gain: bool, currently: bool, locale: Locale) -> String {
        let (en, _, uk) = if gain { PLUS[attr] } else { MINUS[attr] };
        match locale {
            Locale::En => {
                let when = if currently { "currently" } else { "already" };
                format!("You're {when} as {en} as you can get.")
            }
            Locale::Uk => {
                let when = if currently { "зараз" } else { "вже" };
                format!("Ви {when} {uk} настільки, наскільки можливо.")
            }
        }
    }

    /// C `adjattrib`: `Your("innate %s has %s.")` when the base moved but the
    /// current value did not.
    pub fn attr_innate(attr: usize, improved: bool, locale: Locale) -> String {
        let (en, uk) = ATTRNAME[attr];
        match (locale, improved) {
            (Locale::En, true) => format!("Your innate {en} has improved."),
            (Locale::En, false) => format!("Your innate {en} has declined."),
            (Locale::Uk, true) => format!("Ваша вроджена {uk} зросла."),
            (Locale::Uk, false) => format!("Ваша вроджена {uk} зменшилася."),
        }
    }

    /// C `adjattrib`: a dunce cap keeps Int and Wis where they are.
    pub fn cap_constricts(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Your cap constricts briefly, then relaxes again.",
            Locale::Uk => "Ваш ковпак на мить стискається, а тоді знову слабшає.",
        }
    }

    /// C `exerchk`: "You must have been %s." / "You haven't been %s." after
    /// exercise or abuse changed attribute `attr`.
    pub fn attr_exercised(attr: usize, gain: bool, locale: Locale) -> String {
        let (plus, minus, uk_plus, uk_minus) = EXERTEXT[attr];
        match (locale, gain) {
            (Locale::En, true) => format!("You must have been {plus}."),
            (Locale::En, false) => format!("You haven't been {minus}."),
            (Locale::Uk, true) => uk_plus.to_string(),
            (Locale::Uk, false) => uk_minus.to_string(),
        }
    }

    /// C `potion.c peffect_gain_ability` for a cursed potion.
    pub fn gain_ability_cursed(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Ulch!  That potion tasted foul!",
            Locale::Uk => "Фу!  Це зілля мерзенне на смак!",
        }
    }

    /// C `potion.c peffect_restore_ability`: cursed, uncursed ("good"),
    /// blessed with an unfixable trouble ("better") or without ("great").
    pub fn restore_ability(
        cursed: bool,
        blessed: bool,
        trouble: bool,
        locale: Locale,
    ) -> &'static str {
        let uk = locale == Locale::Uk;
        match (cursed, blessed, trouble, uk) {
            (true, _, _, false) => "Ulch!  This makes you feel mediocre!",
            (true, _, _, true) => "Фу!  Від цього ви почуваєтеся посередньо!",
            (false, false, _, false) => "Wow!  This makes you feel good!",
            (false, false, _, true) => "Ого!  Від цього вам добре!",
            (false, true, true, false) => "Wow!  This makes you feel better!",
            (false, true, true, true) => "Ого!  Від цього вам краще!",
            (false, true, false, false) => "Wow!  This makes you feel great!",
            (false, true, false, true) => "Ого!  Від цього вам чудово!",
        }
    }
}

impl Messages {
    /// C `exper.c pluslvl(FALSE)`: `You_feel("more experienced.")`.
    pub fn more_experienced(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You feel more experienced.",
            Locale::Uk => "Ви почуваєтеся досвідченішими.",
        }
    }

    /// C `exper.c pluslvl`: "Welcome %sto experience level %d." (`back`
    /// when the hero had reached the level before).
    pub fn welcome_level(back: bool, level: u32, locale: Locale) -> String {
        match (locale, back) {
            (Locale::En, false) => format!("Welcome to experience level {level}."),
            (Locale::En, true) => format!("Welcome back to experience level {level}."),
            (Locale::Uk, false) => format!("Ласкаво просимо на рівень досвіду {level}."),
            (Locale::Uk, true) => format!("З поверненням на рівень досвіду {level}."),
        }
    }

    /// C `exper.c losexp`: `pline("%s level %d.", Goodbye(), u.ulevel)` with
    /// `role.c Goodbye()` for the hero's role.
    pub fn goodbye_level(role: &str, level: u32, locale: Locale) -> String {
        let word = match (role, locale) {
            ("Knight", Locale::En) => "Fare thee well",
            ("Knight", Locale::Uk) => "Бувай здоров",
            ("Samurai", _) => "Sayonara",
            ("Tourist", _) => "Aloha",
            ("Valkyrie", _) => "Farvel",
            (_, Locale::En) => "Goodbye",
            (_, Locale::Uk) => "Прощавай",
        };
        match locale {
            Locale::En => format!("{word} level {level}."),
            Locale::Uk => format!("{word}, рівню {level}."),
        }
    }

    /// C `attrib.c adjabil`: `You_feel("%s!", word)`, or "You feel less
    /// %s!" when an ability without a loss word goes.
    pub fn ability_feel(word: &str, less: bool, locale: Locale) -> String {
        let uk = ABILITY_WORDS.iter().find(|(en, _)| *en == word);
        match (locale, less, uk) {
            (Locale::Uk, false, Some((_, uk))) => format!("Ви почуваєтеся {uk}!"),
            (Locale::Uk, true, Some((_, uk))) => format!("Ви почуваєтеся менш {uk}!"),
            (_, false, _) => format!("You feel {word}!"),
            (_, true, _) => format!("You feel less {word}!"),
        }
    }

    /// C `potion.c peffect_gain_level`, cursed: `You("rise up, through the
    /// %s!", ceiling(u.ux, u.uy))`; `what` is C's `ceiling()` text.
    pub fn rise_through_ceiling(what: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You rise up, through the {what}!"),
            Locale::Uk => format!("Ви здіймаєтеся вгору крізь {}!", ceiling_uk(what)),
        }
    }

    /// C `potion.c peffect_levitation`, cursed: `You("hit your %s on the
    /// %s.", body_part(HEAD), ceiling(u.ux, u.uy))`.
    // not modelled: the head of another form (M7)
    pub fn hit_head_on_ceiling(what: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You hit your head on the {what}."),
            Locale::Uk => format!("Ви вдаряєтеся головою об {}.", ceiling_uk(what)),
        }
    }

    /// C `potion.c peffect_gain_level`, cursed, when the hero cannot rise.
    pub fn uneasy_feeling(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You have an uneasy feeling.",
            Locale::Uk => "Вас охоплює тривожне відчуття.",
        }
    }
}

/// The hero's turn (C allmain.c moveloop_core, regen_hp, regen_pw; hack.c
/// overexert_hp; pickup.c encumber_msg).
impl Messages {
    /// C `regen_hp`: `interrupt_multi("You are in full health.")`.
    pub fn full_health(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You are in full health.",
            Locale::Uk => "Ви цілком здорові.",
        }
    }

    /// C `regen_pw`: `interrupt_multi("You feel full of energy.")`.
    pub fn full_of_energy(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You feel full of energy.",
            Locale::Uk => "Ви сповнені енергії.",
        }
    }

    /// C `overexert_hp` at 1 HP: `You("pass out from exertion!")`.
    pub fn pass_out_from_exertion(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You pass out from exertion!",
            Locale::Uk => "Ви знепритомнієте від перенапруження!",
        }
    }

    /// C `escape_from_sticky_mon` (hack.c:2653, 2675, 2686): the hero lets
    /// go of `who`, cannot escape it, or pulls free; `who` is `y_monnam`.
    pub fn sticky_escape(how: StickyEscape, who: &str, locale: Locale) -> String {
        match (how, locale) {
            (StickyEscape::Release, Locale::En) => format!("You release {who}."),
            (StickyEscape::Held, Locale::En) => format!("You cannot escape from {who}!"),
            (StickyEscape::PullFree, Locale::En) => format!("You pull free from {who}."),
            (StickyEscape::Release, Locale::Uk) => format!("Ви відпускаєте {who}."),
            (StickyEscape::Held, Locale::Uk) => format!("Ви не можете вирватися від {who}!"),
            (StickyEscape::PullFree, Locale::Uk) => format!("Ви вириваєтеся від {who}."),
        }
    }

    /// C `carrying_too_much` (hack.c:2626, 2629): the step refused under
    /// the load, `overloaded` or too weak.
    pub fn too_much_to_move(overloaded: bool, locale: Locale) -> &'static str {
        match (locale, overloaded) {
            (Locale::En, false) => "You don't have enough stamina to move.",
            (Locale::En, true) => "You collapse under your load.",
            (Locale::Uk, false) => "У вас забракло сил, щоб рушити з місця.",
            (Locale::Uk, true) => "Ви падаєте під своєю ношею.",
        }
    }

    /// C `encumber_msg`: the report of a new burden `newcap` (0
    /// unencumbered .. 5 overloaded), `heavier` than the last one or not;
    /// `None` when C says nothing. `stagger()` is the plain "stagger".
    pub fn encumbrance(newcap: usize, heavier: bool, locale: Locale) -> Option<&'static str> {
        let i = match (heavier, newcap) {
            (true, 1..=4) => newcap - 1,
            (true, _) => 4,
            (false, 0..=3) => newcap + 5,
            (false, _) => return None,
        };
        let (en, uk) = ENCUMBER[i];
        Some(if locale == Locale::Uk { uk } else { en })
    }
}

/// C `pickup.c encumber_msg`: heavier to burdened .. overtaxed, can't even
/// move, then lighter to unencumbered .. strained; with Ukrainian.
const ENCUMBER: [(&str, &str); 9] = [
    (
        "Your movements are slowed slightly because of your load.",
        "Ноша трохи сповільнює ваші рухи.",
    ),
    (
        "You rebalance your load.  Movement is difficult.",
        "Ви перерозподіляєте ношу.  Рухатися важко.",
    ),
    (
        "You stagger under your heavy load.  Movement is very hard.",
        "Ви хитаєтеся під важкою ношею.  Рухатися дуже важко.",
    ),
    (
        "You can barely move a handspan with this load!",
        "З такою ношею ви ледве можете зрушити на п'ядь!",
    ),
    (
        "You can't even move a handspan with this load!",
        "З такою ношею ви не можете зрушити навіть на п'ядь!",
    ),
    (
        "Your movements are now unencumbered.",
        "Тепер ніщо не сковує ваших рухів.",
    ),
    (
        "Your movements are only slowed slightly by your load.",
        "Ноша лише трохи сповільнює ваші рухи.",
    ),
    (
        "You rebalance your load.  Movement is still difficult.",
        "Ви перерозподіляєте ношу.  Рухатися досі важко.",
    ),
    (
        "You stagger under your load.  Movement is still very hard.",
        "Ви хитаєтеся під ношею.  Рухатися досі дуже важко.",
    ),
];

/// The gain and loss words of C `attrib.c *_abil[]`, in Ukrainian.
const ABILITY_WORDS: &[(&str, &str)] = &[
    ("stealthy", "непомітними"),
    ("quick", "швидкими"),
    ("slow", "повільними"),
    ("healthy", "здоровими"),
    ("hardy", "витривалими"),
    ("sensitive", "чутливими"),
    ("perceptive", "проникливими"),
    ("unaware", "неуважними"),
    ("cool", "прохолодними"),
    ("warmer", "теплішими"),
    ("warm", "теплими"),
    ("cooler", "прохолоднішими"),
    ("insulated", "ізольованими"),
    ("conductive", "струмопровідними"),
    ("controlled", "зібраними"),
    ("uncontrolled", "розгубленими"),
    ("awake", "бадьорими"),
    ("tired", "втомленими"),
];

/// How `escape_from_sticky_mon` ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StickyEscape {
    /// A sticking hero lets go of what she holds.
    Release,
    /// The holder keeps her.
    Held,
    PullFree,
}
