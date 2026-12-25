//! Occupations and meals (C allmain.c stop_occupation, eat.c). Owned by the
//! sim lane (M2). `food` is the food's C `xname`, singular and without an
//! article ("food ration", "jackal corpse").
use crate::{capitalize_first, t_item, Messages};
use nethacked_types::Locale;

impl Messages {
    /// C `stop_occupation`: `You("stop %s.", occtxt)` for a meal, whose
    /// `occtxt` is "eating " + `food_xname(food, TRUE)`.
    pub fn stop_eating(food: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You stop eating {food}."),
            Locale::Uk => format!("Ви перестаєте їсти: {}.", t_item(food, locale)),
        }
    }

    /// C `stop_occupation` for a counted search ("searching") or rest
    /// ("waiting"), C's timed occupations.
    pub fn stop_searching(waiting: bool, locale: Locale) -> &'static str {
        match (waiting, locale) {
            (false, Locale::En) => "You stop searching.",
            (false, Locale::Uk) => "Ви перестаєте шукати.",
            (true, Locale::En) => "You stop waiting.",
            (true, Locale::Uk) => "Ви перестаєте чекати.",
        }
    }

    /// C `stop_occupation`: `You("stop %s.", occtxt)` of the study, a tin
    /// ("opening the tin") or an engraving.
    pub fn stop_working(occtxt: &str, locale: Locale) -> String {
        let uk = match occtxt {
            "studying" => "вчитися",
            "opening the tin" => "відкривати бляшанку",
            _ => "гравіювати",
        };
        match locale {
            Locale::En => format!("You stop {occtxt}."),
            Locale::Uk => format!("Ви перестаєте {uk}."),
        }
    }

    /// C `done_eating`: `You("finish %s %s.", "eating", food_xname(piece, TRUE))`.
    pub fn finish_eating(food: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You finish eating {food}."),
            Locale::Uk => format!("Ви доїдаєте: {}.", t_item(food, locale)),
        }
    }

    /// C `doeat` for partly eaten food; `one_turn` is `oc_delay` 1.
    pub fn begin_eating(one_turn: bool, food: &str, locale: Locale) -> String {
        match (locale, one_turn) {
            (Locale::En, true) => format!("You eat {food}."),
            (Locale::En, false) => format!("You begin eating {food}."),
            (Locale::Uk, true) => format!("Ви їсте: {food}."),
            (Locale::Uk, false) => format!("Ви починаєте їсти: {food}."),
        }
    }

    /// C `done_eating` after `lesshungry` set `gn.nomovemsg`.
    pub fn finally_finished(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You're finally finished.",
            Locale::Uk => "Нарешті ви закінчили.",
        }
    }

    /// C `You_can_move_again` (decl.c), the `gn.nomovemsg` of a
    /// `fall_asleep(n, FALSE)` such as passing out from exertion.
    pub fn can_move_again(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You can move again.",
            Locale::Uk => "Ви знову можете рухатися.",
        }
    }

    /// C `lesshungry` past 1500 nutrition while eating.
    pub fn hard_time_getting_it_down(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You're having a hard time getting all of it down.",
            Locale::Uk => "Вам важко все це проковтнути.",
        }
    }

    /// C `doeat` back at the food it left: `You("%s your meal.", ...)`.
    pub fn resume_meal(last_bite: bool, locale: Locale) -> &'static str {
        match (last_bite, locale) {
            (false, Locale::En) => "You resume your meal.",
            (false, Locale::Uk) => "Ви повертаєтеся до трапези.",
            (true, Locale::En) => "You consume the last bite of your meal.",
            (true, Locale::Uk) => "Ви доїдаєте останній шматок трапези.",
        }
    }

    /// C `fprefx` for a food ration: at most 200 nutrition hits the spot,
    /// below 700 it satiates `stomach` (`body_part(STOMACH)`); `None` above.
    pub fn food_ration_line(
        nutrition: i32,
        hallu: bool,
        stomach: &str,
        locale: Locale,
    ) -> Option<String> {
        let line = match (locale, nutrition, hallu) {
            (Locale::En, ..=200, false) => "This food really hits the spot!",
            (Locale::En, ..=200, true) => "Oh wow, like, superior, man!",
            (Locale::Uk, ..=200, false) => "Ця їжа справді те, що треба!",
            (Locale::Uk, ..=200, true) => "Ого, чуваче, це просто супер!",
            (Locale::En, ..=699, _) => return Some(format!("This satiates your {stomach}!")),
            (Locale::Uk, ..=699, _) => "Це вгамовує ваш голод!",
            _ => return None,
        };
        Some(line.into())
    }

    /// C `fprefx`'s feedback `pline("This %s is %s", xname, ...)`: cursed
    /// food is terrible, cram and K- and C-rations are bland, the rest is
    /// delicious; hallucination has its own words.
    pub fn food_is(food: &str, cursed: bool, bland: bool, hallu: bool, locale: Locale) -> String {
        let uk = locale == Locale::Uk;
        let word = match (cursed, bland, hallu, uk) {
            (true, _, false, false) => "terrible!",
            (true, _, true, false) => "grody!",
            (false, true, _, false) => "bland.",
            (false, false, false, false) => "delicious!",
            (false, false, true, false) => "gnarly!",
            (true, _, false, true) => "жахливо!",
            (true, _, true, true) => "гидота!",
            (false, true, _, true) => "прісно.",
            (false, false, false, true) => "смачно!",
            (false, false, true, true) => "відпадно!",
        };
        match locale {
            Locale::En => format!("This {food} is {word}"),
            Locale::Uk => format!("{}: {word}", capitalize_first(&t_item(food, locale))),
        }
    }

    /// C `fprefx` for an apple or pear (UNIX build): "Core dumped.", or
    /// when hallucinating a fake fault picked by `rnd(100)` (`roll`).
    pub fn core_dumped(roll: Option<u32>, locale: Locale) -> String {
        let uk = locale == Locale::Uk;
        let fault = match (roll, uk) {
            (None, false) => return "Core dumped.".into(),
            (None, true) => return "Дамп ядра.".into(),
            (Some(x), false) if x <= 75 => "Segmentation fault",
            (Some(x), false) if x <= 99 => "Bus error",
            (Some(_), false) => "Yo' mama",
            (Some(x), true) if x <= 75 => "Помилка сегментації",
            (Some(x), true) if x <= 99 => "Помилка шини",
            (Some(_), true) => "Твоя мама",
        };
        let dumped = if uk {
            "дамп ядра"
        } else {
            "core dumped"
        };
        format!("{fault} -- {dumped}.")
    }
}
