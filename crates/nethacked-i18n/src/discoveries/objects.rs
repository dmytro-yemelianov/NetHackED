//! The lines that name an object the hero uses: C `apply.c` (`use_lamp`,
//! `use_bell`, `use_candelabrum`, `use_candle`, `dorub`), `trap.c`
//! `water_damage`, `potion.c` `potion_dip`, `pickup.c` `in_container`,
//! `steal.c` `steal` and `mcastu.c`'s curse.

use nethacked_types::Locale;

use crate::grammar::{cap_the, otense, s_suffix, the, vtense};
use crate::{capitalize_first, Messages};

/// C's "candles" or "candle".
pub(crate) fn candles(n: u32, locale: Locale) -> &'static str {
    match (locale, n) {
        (Locale::En, 1) => "candle",
        (Locale::En, _) => "candles",
        (Locale::Uk, 1) => "свічка",
        (Locale::Uk, _) => "свічки",
    }
}

impl Messages {
    /// C `water_damage` (trap.c): "Your %s %s." (`cxname`, `vtense`).
    pub fn your_potion_dilutes(cxname: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Your {cxname} {}.", vtense(Some(cxname), "dilute")),
            Locale::Uk => format!("{} розбавляється.", capitalize_first(cxname)),
        }
    }

    /// C `potion_dip`: nothing came of the dip.
    pub fn interesting(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Interesting...",
            Locale::Uk => "Цікаво...",
        }
    }

    /// C `potion_dip`: "The %s %s with %s%s..." (`simpleonames`,
    /// `thesimpleoname`); `part` of a stack dipped, `one_of` a stack of the
    /// other potion.
    pub fn potions_mix(
        part: Option<u32>,
        obj: &str,
        plural: bool,
        one_of: bool,
        potion: &str,
        locale: Locale,
    ) -> String {
        match locale {
            Locale::En => {
                let one_of = if one_of { "one of " } else { "" };
                let the = part.map_or("The".into(), |n| format!("{n} of the"));
                format!(
                    "{the} {obj} {} with {one_of}{potion}...",
                    otense(plural, "mix")
                )
            }
            Locale::Uk => {
                let part = part.map_or(String::new(), |n| format!(" ({n})"));
                format!("{}{part} і {potion} змішуються...", capitalize_first(obj))
            }
        }
    }

    /// C `potion_dip`: the mixture is water.
    pub fn mixture_bubbles(blind: bool, locale: Locale) -> &'static str {
        match (locale, blind) {
            (Locale::En, true) => "The mixture bubbles.",
            (Locale::En, false) => "The mixture bubbles, then clears.",
            (Locale::Uk, true) => "Суміш вирує.",
            (Locale::Uk, false) => "Суміш вирує, а тоді світлішає.",
        }
    }

    /// C `potion_dip`: "The mixture looks %s.", the look of the new type.
    pub fn mixture_looks(descr: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("The mixture looks {descr}."),
            Locale::Uk => format!(
                "Вигляд суміші: {}.",
                crate::objnam::look_text_uk(nethacked_types::ItemClass::Potion, descr)
            ),
        }
    }

    /// C `dorub`, `doapply` and others: the object has no such use.
    pub fn dont_know_how_to_use_that(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Sorry, I don't know how to use that.",
            Locale::Uk => "Вибачте, я не знаю, як цим користуватися.",
        }
    }

    /// C `dorub` of a brass lantern, "message from Adventure".
    pub fn rubbing_the_electric_lamp(locale: Locale) -> [&'static str; 2] {
        match locale {
            Locale::En => [
                "Rubbing the electric lamp is not particularly rewarding.",
                "Anyway, nothing exciting happens.",
            ],
            Locale::Uk => [
                "Терти електричну лампу не надто корисно.",
                "Хай там як, нічого цікавого не відбувається.",
            ],
        }
    }

    /// The engine's refusal (C offers containers only); `who` is
    /// `Tobjnam(obj, 0)`.
    pub fn is_not_a_container(who: &str, plural: bool, locale: Locale) -> String {
        match (locale, plural) {
            (Locale::En, true) => format!("{who} are not containers."),
            (Locale::En, false) => format!("{who} is not a container."),
            (Locale::Uk, _) => format!("{who}: це не контейнер."),
        }
    }

    /// C `dozap` (zap.c): "%s to dust." (`Tobjnam(obj, "turn")`); `who` is
    /// the name without the verb.
    pub fn turns_to_dust(who: &str, plural: bool, locale: Locale) -> String {
        match (locale, plural) {
            (Locale::En, _) => format!("{who} {} to dust.", otense(plural, "turn")),
            (Locale::Uk, true) => format!("{who} розсипаються на порох."),
            (Locale::Uk, false) => format!("{who} розсипається на порох."),
        }
    }

    /// C `backfire` (zap.c): "%s suddenly explodes!" (`The(xname)`).
    pub fn suddenly_explodes(xname: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{} suddenly explodes!", cap_the(xname)),
            Locale::Uk => format!("{} раптово вибухає!", capitalize_first(xname)),
        }
    }

    /// C `in_container`: "You put %s into %s." (`doname`, `the(xname)`).
    pub fn you_put_into(doname: &str, container: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You put {doname} into {}.", the(container)),
            Locale::Uk => format!("Ви кладете {doname} сюди: {container}."),
        }
    }

    /// C `use_lamp`, under water: a lamp or a `candle`.
    pub fn no_lamp_under_water(candle: bool, locale: Locale) -> &'static str {
        match (locale, candle) {
            (Locale::En, false) => "This is not a diving lamp.",
            (Locale::En, true) => "Sorry, fire and water don't mix.",
            (Locale::Uk, false) => "Це не лампа для пірнання.",
            (Locale::Uk, true) => "На жаль, вогонь і вода не сумісні.",
        }
    }

    /// C `use_candelabrum`, under water.
    pub fn no_fire_under_water(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You cannot make fire under water.",
            Locale::Uk => "Під водою вогню не розпалити.",
        }
    }

    /// C `use_lamp` of a lamp, or of a brass `lantern`: "Your lamp is now on.".
    pub fn your_lamp_is_now(lantern: bool, on: bool, locale: Locale) -> &'static str {
        match (locale, lantern, on) {
            (Locale::En, false, true) => "Your lamp is now on.",
            (Locale::En, false, false) => "Your lamp is now off.",
            (Locale::En, true, true) => "Your lantern is now on.",
            (Locale::En, true, false) => "Your lantern is now off.",
            (Locale::Uk, false, true) => "Ваша лампа тепер горить.",
            (Locale::Uk, false, false) => "Ваша лампа тепер погашена.",
            (Locale::Uk, true, true) => "Ваш ліхтар тепер увімкнено.",
            (Locale::Uk, true, false) => "Ваш ліхтар тепер вимкнено.",
        }
    }

    /// C `use_lamp`: "You snuff out %s." (`yname`).
    pub fn you_snuff_out(yname: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You snuff out {yname}."),
            Locale::Uk => format!("Ви гасите: {yname}."),
        }
    }

    /// C `use_lamp` of a candle: "%s flame%s %s%s" (`s_suffix(Yname2)`).
    pub fn candle_flame_burns(yname2: &str, plural: bool, blind: bool, locale: Locale) -> String {
        match locale {
            Locale::En => format!(
                "{} flame{} {}{}",
                s_suffix(yname2),
                if plural { "s" } else { "" },
                otense(plural, "burn"),
                if blind { "." } else { " brightly!" }
            ),
            Locale::Uk if blind => format!("{yname2} горить."),
            Locale::Uk => format!("{yname2} яскраво горить!"),
        }
    }

    /// C `use_bell`: "You ring %s." (`the(xname)`).
    pub fn you_ring(xname: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You ring {}.", the(xname)),
            Locale::Uk => format!("Ви дзвоните: {xname}."),
        }
    }

    /// C `use_bell` under water, or of an ordinary bell in an engulfer.
    pub fn sound_is_muffled(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "But the sound is muffled.",
            Locale::Uk => "Але звук приглушений.",
        }
    }

    /// C `use_bell` without charges at the invocation position.
    pub fn makes_no_sound(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "But it makes no sound.",
            Locale::Uk => "Але звуку немає.",
        }
    }

    /// C `use_bell` at the invocation position: `Tobjnam(obj, "issue")`.
    pub fn issues_shrill_sound(xname: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{} issues an unsettling shrill sound...", cap_the(xname)),
            Locale::Uk => format!(
                "{} видає тривожний пронизливий звук...",
                capitalize_first(xname)
            ),
        }
    }

    /// C `use_candelabrum` without candles: "This %s has no %s.".
    pub fn this_has_no_candles(xname: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("This {xname} has no candles."),
            Locale::Uk => format!("{}: тут немає свічок.", capitalize_first(xname)),
        }
    }

    /// C `use_candelabrum`'s tip when the hero has candles.
    pub fn apply_the_candles_instead(xname: &str, locale: Locale) -> String {
        match locale {
            Locale::En => {
                format!("To attach candles, apply them instead of the {xname}.")
            }
            Locale::Uk => {
                format!("Щоб приєднати свічки, застосуйте їх, а не це: {xname}.")
            }
        }
    }

    /// C `use_candelabrum` with fewer than seven candles: "There %s only %d
    /// %s in %s.".
    pub fn only_so_many_candles(n: u32, xname: &str, locale: Locale) -> String {
        let s = candles(n, locale);
        match locale {
            Locale::En => format!(
                "There {} only {n} {s} in {}.",
                otense(n != 1, "are"),
                the(xname)
            ),
            Locale::Uk => format!("Свічок усього {n}: {xname}."),
        }
    }

    /// C `use_candelabrum` with seven candles: "%s's %s burn%s".
    pub fn candelabrum_burns(xname: &str, blind: bool, locale: Locale) -> String {
        match (locale, blind) {
            (Locale::En, true) => format!("{}'s candles burn.", cap_the(xname)),
            (Locale::En, false) => format!("{}'s candles burn brightly!", cap_the(xname)),
            (Locale::Uk, true) => format!("{}: свічки горять.", capitalize_first(xname)),
            (Locale::Uk, false) => format!("{}: свічки яскраво горять!", capitalize_first(xname)),
        }
    }

    /// C `use_candelabrum` away from the invocation position.
    pub fn candles_are_consumed(n: u32, locale: Locale) -> &'static str {
        match (locale, n) {
            (Locale::En, 1) => "The candle is being rapidly consumed!",
            (Locale::En, _) => "The candles are being rapidly consumed!",
            (Locale::Uk, 1) => "Свічка швидко вигоряє!",
            (Locale::Uk, _) => "Свічки швидко вигоряють!",
        }
    }

    /// C `use_candelabrum` at the invocation position: `Tobjnam(obj, "glow")`
    /// or "radiate".
    pub fn strange_light(xname: &str, blind: bool, locale: Locale) -> String {
        match (locale, blind) {
            (Locale::En, true) => format!("{} radiates a strange warmth!", cap_the(xname)),
            (Locale::En, false) => format!("{} glows with a strange light!", cap_the(xname)),
            (Locale::Uk, true) => format!("{} випромінює дивне тепло!", capitalize_first(xname)),
            (Locale::Uk, false) => format!("{} світиться дивним світлом!", capitalize_first(xname)),
        }
    }

    /// C `use_candle`: "You attach %ld%s %s to %s."; `more`: the candelabrum
    /// has some already.
    pub fn you_attach_candles(n: u32, more: bool, xname: &str, locale: Locale) -> String {
        let s = candles(n, locale);
        match locale {
            Locale::En => {
                let more = if more { " more" } else { "" };
                format!("You attach {n}{more} {s} to {}.", the(xname))
            }
            Locale::Uk => format!("Ви приєднуєте свічки ({n} шт.): {xname}."),
        }
    }

    /// C `use_candle`: the candelabrum is full; `lit` if it burns.
    pub fn now_has_seven_candles(xname: &str, lit: bool, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let lit = if lit { " lit" } else { "" };
                format!("{} now has seven{lit} candles attached.", cap_the(xname))
            }
            Locale::Uk => {
                let lit = if lit { "запалених " } else { "" };
                format!("{} тепер має сім {lit}свічок.", capitalize_first(xname))
            }
        }
    }

    /// C `steal` (steal.c): "%s stole %s." (`Monnam`, `doname`).
    pub fn monster_stole(mon_nam: &str, doname: &str, locale: Locale) -> String {
        let monnam = capitalize_first(mon_nam);
        match locale {
            Locale::En => format!("{monnam} stole {doname}."),
            Locale::Uk => format!("{monnam} краде: {doname}."),
        }
    }

    /// C `steal` after the line that told who took the object off.
    pub fn she_stole(doname: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("She stole {doname}."),
            Locale::Uk => format!("Вона краде: {doname}."),
        }
    }
}
