//! Texts of stacks: merging them (C invent.c `merged`), lifting them
//! (pickup.c `carry_count`, `lift_object`, `pickup_object`) and reading a
//! scroll's label once it is held (invent.c `addinv_core2`).

use crate::grammar::otense;
use crate::{Locale, Messages};

/// What the hero stands on and `,` does not lift (hack.c `pickup_checks`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fixture {
    /// `looted`: C's `lev->looted`.
    Throne {
        looted: bool,
    },
    Sink,
    Grave,
    Fountain,
    OpenDoor,
    Altar,
    Stairs,
}

/// Where the thing lies that she may not be able to lift (pickup.c
/// `carry_count`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LiftFrom<'a> {
    Here,
    /// She takes it by something else than her hands (`telekinesis`).
    Afar,
    Bag(&'a str),
}

impl LiftFrom<'_> {
    fn verb(self) -> &'static str {
        match self {
            LiftFrom::Here => "lift",
            LiftFrom::Afar => "acquire",
            LiftFrom::Bag(_) => "carry",
        }
    }
}

impl Messages {
    /// C `pickup_checks` (hack.c:3830-3843) where no object lies.
    // not modelled: hliquid, a hallucinating hero's liquid (M7)
    pub fn stays_where_it_is(what: Fixture, locale: Locale) -> &'static str {
        let (en, uk) = match what {
            Fixture::Throne { looted: false } => {
                ("It must weigh a ton!", "Він, мабуть, важить тонну!")
            }
            Fixture::Throne { looted: true } => (
                "It must weigh almost a ton!",
                "Він, мабуть, важить майже тонну!",
            ),
            Fixture::Sink => (
                "The plumbing connects it to the floor.",
                "Труби з'єднують її з підлогою.",
            ),
            Fixture::Grave => (
                "You don't need a gravestone.  Yet.",
                "Надгробок вам не потрібен.  Поки що.",
            ),
            Fixture::Fountain => ("You could drink the water...", "Ви могли б випити води..."),
            Fixture::OpenDoor => (
                "It won't come off the hinges.",
                "Вони не знімаються із завіс.",
            ),
            Fixture::Altar => (
                "Moving the altar would be a very bad idea.",
                "Рухати вівтар було б дуже поганою ідеєю.",
            ),
            Fixture::Stairs => ("The stairs are solidly affixed.", "Сходи міцно закріплені."),
        };
        match locale {
            Locale::En => en,
            Locale::Uk => uk,
        }
    }

    /// C `merged` (invent.c:941): two stacks that differed only in what was
    /// known of them.
    pub fn learn_by_comparing(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You learn more about your items by comparing them.",
            Locale::Uk => "Порівнявши свої речі, ви дізнаєтеся про них більше.",
        }
    }

    /// C's load prefix (pickup.c:67-70) for the encumbrance `load` (1 Burdened
    /// to 4 Overtaxed and up) with `lift_object`'s and `pickup_prinv`'s verb:
    /// "lifting", or "removing" out of a container.
    pub fn load_prefix(load: u8, removing: bool, locale: Locale) -> String {
        let (en, uk) = match load {
            4.. => ("You have extreme difficulty", "Вам надзвичайно важко"),
            3 => ("You have much trouble", "Вам дуже важко"),
            2 => ("You have trouble", "Вам важко"),
            _ => ("You have a little trouble", "Вам трохи важко"),
        };
        match (locale, removing) {
            (Locale::En, false) => format!("{en} lifting"),
            (Locale::En, true) => format!("{en} removing"),
            (Locale::Uk, false) => format!("{uk} підняти"),
            (Locale::Uk, true) => format!("{uk} вийняти"),
        }
    }

    /// The end of `lift_object`'s question (pickup.c:1775), with C's two
    /// spaces, and the name it falls back to when there is no room for one.
    pub fn lift_continue(locale: Locale) -> (&'static str, &'static str) {
        match locale {
            Locale::En => (".  Continue?", "something"),
            Locale::Uk => (".  Продовжити?", "щось"),
        }
    }

    /// C `carry_count` (pickup.c:1679): "You can only lift some of the 300
    /// daggers lying here.", or "carry" out of a container, or "acquire" from
    /// afar; `one` when it is one of them.
    pub fn can_only_lift(one: bool, what: &str, from: LiftFrom, locale: Locale) -> String {
        match (locale, from) {
            (Locale::En, _) => {
                let some = if one { "one" } else { "some" };
                match from {
                    LiftFrom::Bag(bag) => {
                        format!("You can only carry {some} of the {what} in {bag}.")
                    }
                    _ => {
                        let verb = from.verb();
                        format!("You can only {verb} {some} of the {what} lying here.")
                    }
                }
            }
            (Locale::Uk, LiftFrom::Bag(bag)) => {
                let some = if one { "одне" } else { "частину" };
                format!("Всередині ({bag}) є {what}, але ви можете понести лише {some}.")
            }
            (Locale::Uk, LiftFrom::Afar) => {
                let some = if one { "одне" } else { "частину" };
                format!("Тут є {what}, але ви можете здобути лише {some}.")
            }
            (Locale::Uk, LiftFrom::Here) => {
                let some = if one { "одне" } else { "частину" };
                format!("Тут є {what}, але ви можете підняти лише {some}.")
            }
        }
    }

    /// C `carry_count` (pickup.c:1696): "There are 300 daggers here, but you
    /// cannot lift any more.", or, to a hero with nothing (`empty_handed`), "it
    /// is too heavy for you to lift". `plural` is C `is_plural(obj)`.
    pub fn cannot_lift(
        what: &str,
        plural: bool,
        from: LiftFrom,
        empty_handed: bool,
        locale: Locale,
    ) -> String {
        if locale == Locale::Uk {
            let place = match from {
                LiftFrom::Bag(bag) => format!("Всередині ({bag})"),
                _ => "Тут".into(),
            };
            let why = match (empty_handed, plural) {
                (false, _) => "ви більше нічого не подужаєте",
                (true, false) => "це для вас заважко",
                (true, true) => "навіть одне для вас заважке",
            };
            return format!("{place} є {what}, але {why}.");
        }
        let place = match from {
            LiftFrom::Bag(bag) => format!("in {bag}"),
            _ => "here".into(),
        };
        let verb = from.verb();
        let why = match (empty_handed, plural) {
            (false, _) => format!("you cannot {verb} any more"),
            (true, false) => format!("it is too heavy for you to {verb}"),
            (true, true) => format!("even one is too heavy for you to {verb}"),
        };
        let are = otense(plural, "are");
        format!("There {are} {what} {place}, but {why}.")
    }

    /// C `lift_object` (pickup.c:1749): all 52 letters are in use. `gold`: some
    /// lies with the object, and it needs no letter.
    pub fn knapsack_full(gold: bool, locale: Locale) -> &'static str {
        match (locale, gold) {
            (Locale::En, false) => "Your knapsack cannot accommodate any more items.",
            (Locale::En, true) => "Your knapsack cannot accommodate any more items (except gold).",
            (Locale::Uk, false) => "Ваш рюкзак більше нічого не вмістить.",
            (Locale::Uk, true) => "Ваш рюкзак більше нічого не вмістить (крім золота).",
        }
    }

    /// C `lift_object` (pickup.c:1731), for a loadstone beyond the 52 letters.
    pub fn too_much_to_pick_up(what: &str, one: bool, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let another = if one { "another" } else { "more" };
                format!("You are carrying too much stuff to pick up {another} {what}.")
            }
            Locale::Uk => format!("Ви несете забагато речей, щоб підняти ще й {what}."),
        }
    }

    /// C `lift_object` (pickup.c:1714), for a boulder in Sokoban, with a
    /// humanoid's `body_part(HAND)`.
    pub fn cannot_get_hands_around(what: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You cannot get your hand around this {what}."),
            Locale::Uk => format!("Ви не можете обхопити це рукою: {what}."),
        }
    }

    /// C `pickup_object` (pickup.c:1854): the scroll of scare monster picked up
    /// once too often, or raised with a whip (`telekinesis`).
    pub fn scroll_turns_to_dust(quan: u32, telekinesis: bool, locale: Locale) -> &'static str {
        match (locale, quan) {
            (Locale::En, 1) if telekinesis => "The scroll turns to dust as you raise it up.",
            (Locale::En, _) if telekinesis => "The scrolls turn to dust as you raise them up.",
            (Locale::En, 1) => "The scroll turns to dust as you pick it up.",
            (Locale::En, _) => "The scrolls turn to dust as you pick them up.",
            (Locale::Uk, 1) => "Сувій розсипається на порох, щойно ви його піднімаєте.",
            (Locale::Uk, _) => "Сувої розсипаються на порох, щойно ви їх піднімаєте.",
        }
    }

    /// C `fatal_corpse_mistake` (pickup.c:295): `what` is the corpse with its
    /// article.
    pub fn touching_is_fatal(what: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Touching {what} is a fatal mistake."),
            Locale::Uk => format!("Торкнутися голіруч ({what}) — фатальна помилка."),
        }
    }

    /// C `addinv_core2` (invent.c:1040): an Archeologist reads the label of a
    /// scroll she picks up; `what` is its `yname`.
    pub fn decipher_the_label(what: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You decipher the label on {what}."),
            Locale::Uk => format!("Ви розбираєте напис на етикетці: {what}."),
        }
    }
}
