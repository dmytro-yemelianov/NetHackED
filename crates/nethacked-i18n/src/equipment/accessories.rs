//! Wear batch (M3 S4) texts: rings, amulets and eyewear (C do_wear.c
//! `doputon`, `doremring`, `Ring_on`, `Ring_off_or_gone`, `Amulet_on`,
//! `Amulet_off`, `Blindf_on`, `Blindf_off`), floating up and down (trap.c
//! `float_up`, `float_down`; do.c `dodown`; fountain.c `floating_above`)
//! and strangling (timeout.c `choke_dialogue`).

use crate::commands::ring_prefix;
use crate::{Locale, Messages};

impl Messages {
    /// C `doputon`: "Your %s%s are full, and you're already wearing an
    /// amulet and %s." ("ring-", `fingers_or_gloves(FALSE)`, "some lenses"
    /// or "a blindfold").
    pub fn puton_full(ring: bool, fingers: &str, lenses: bool, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let eyes = if lenses { "some lenses" } else { "a blindfold" };
                format!(
                    "Your {}{fingers} are full, and you're already wearing an amulet and {eyes}.",
                    ring_prefix(ring)
                )
            }
            Locale::Uk => {
                let eyes = if lenses {
                    "лінзи"
                } else {
                    "пов'язка"
                };
                match ring {
                    true => {
                        format!("Ваші пальці для каблучок зайняті, а ще на вас амулет і {eyes}.")
                    }
                    false => format!("На вас уже дві каблучки, а ще амулет і {eyes}."),
                }
            }
        }
    }

    /// C `Ring_on` (see invisible): "Suddenly you are transparent, but
    /// there!"
    pub fn transparent_but_there(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Suddenly you are transparent, but there!",
            Locale::Uk => "Раптом ви прозорі, але на місці!",
        }
    }

    /// C potion.c `self_invis_message`: "%s %s." ("Far out, man!  You" or
    /// "Gee!  All of a sudden, you"; "can see right through yourself" or
    /// "can't see yourself"). Two spaces after the "!" as in C.
    pub fn self_invis_message(halluc: bool, see_invis: bool, locale: Locale) -> &'static str {
        match (locale, halluc, see_invis) {
            (Locale::En, true, true) => "Far out, man!  You can see right through yourself.",
            (Locale::En, true, false) => "Far out, man!  You can't see yourself.",
            (Locale::En, false, true) => {
                "Gee!  All of a sudden, you can see right through yourself."
            }
            (Locale::En, false, false) => "Gee!  All of a sudden, you can't see yourself.",
            (Locale::Uk, true, true) => "Оце так, чуваче! Ви бачите себе наскрізь.",
            (Locale::Uk, true, false) => "Оце так, чуваче! Ви себе не бачите.",
            (Locale::Uk, false, true) => "Ого! Раптом ви бачите себе наскрізь.",
            (Locale::Uk, false, false) => "Ого! Раптом ви себе не бачите.",
        }
    }

    /// C `Ring_off_or_gone` (invisibility): "Your body seems to unfade%s."
    /// (" completely" with See_invisible, else "..").
    pub fn body_unfades(see_invis: bool, locale: Locale) -> &'static str {
        match (locale, see_invis) {
            (Locale::En, true) => "Your body seems to unfade completely.",
            (Locale::En, false) => "Your body seems to unfade...",
            (Locale::Uk, true) => "Ваше тіло ніби повністю проявляється.",
            (Locale::Uk, false) => "Ваше тіло ніби проявляється...",
        }
    }

    /// C trap.c `float_up`: "You start to float in the air!", or
    /// hallucinating "Up, up, and awaaaay!  You're walking on air!" (two
    /// spaces as in C).
    pub fn start_to_float(halluc: bool, locale: Locale) -> &'static str {
        match (locale, halluc) {
            (Locale::En, true) => "Up, up, and awaaaay!  You're walking on air!",
            (Locale::En, false) => "You start to float in the air!",
            (Locale::Uk, true) => "Вгору, вгору і геееть! Ви ходите по повітрю!",
            (Locale::Uk, false) => "Ви починаєте ширяти в повітрі!",
        }
    }

    /// C trap.c `float_up`: "You are no longer able to control your
    /// flight."
    pub fn flight_uncontrolled(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You are no longer able to control your flight.",
            Locale::Uk => "Ви більше не можете керувати своїм польотом.",
        }
    }

    /// C trap.c `float_down`: "You have stopped levitating and are now
    /// flying."
    pub fn now_flying(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You have stopped levitating and are now flying.",
            Locale::Uk => "Ви перестали левітувати й тепер летите.",
        }
    }

    /// C trap.c `float_down`, hallucinating: "Bummer!  You've %s."
    /// ("splashed down" over water, "hit the ground"); two spaces as in C.
    pub fn bummer_landed(pool: bool, locale: Locale) -> &'static str {
        match (locale, pool) {
            (Locale::En, true) => "Bummer!  You've splashed down.",
            (Locale::En, false) => "Bummer!  You've hit the ground.",
            (Locale::Uk, true) => "Облом! Ви шубовснули у воду.",
            (Locale::Uk, false) => "Облом! Ви гепнулися на землю.",
        }
    }

    /// C fountain.c `floating_above`: "You are floating high above the
    /// %s."
    pub fn floating_above(what: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You are floating high above the {what}."),
            Locale::Uk => format!(
                "Під вами далеко внизу: {}.",
                crate::monster_lines::below_uk(what)
            ),
        }
    }

    /// C do.c `dodown`: "Your latent levitation ceases."
    pub fn latent_levitation_ceases(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Your latent levitation ceases.",
            Locale::Uk => "Ваша прихована левітація припиняється.",
        }
    }

    /// C `Amulet_on` (strangulation): "It constricts your throat!"
    pub fn constricts_throat(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "It constricts your throat!",
            Locale::Uk => "Він стискає вам горло!",
        }
    }

    /// C `Amulet_on` (change): "You are suddenly very %s!" ("feminine" or
    /// "masculine").
    pub fn suddenly_very(female: bool, locale: Locale) -> &'static str {
        match (locale, female) {
            (Locale::En, true) => "You are suddenly very feminine!",
            (Locale::En, false) => "You are suddenly very masculine!",
            (Locale::Uk, true) => "Ви раптом дуже жіночні!",
            (Locale::Uk, false) => "Ви раптом дуже мужні!",
        }
    }

    /// C `Amulet_on` (change): "You don't feel like yourself."
    pub fn not_like_yourself(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You don't feel like yourself.",
            Locale::Uk => "Ви почуваєтеся не собою.",
        }
    }

    /// C `Amulet_on` (change): "The amulet disintegrates!"
    pub fn amulet_disintegrates(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "The amulet disintegrates!",
            Locale::Uk => "Амулет розсипається!",
        }
    }

    /// C timeout.c `nh_timeout` (STRANGLED, the hero lived): "Your amulet
    /// vanishes!"
    pub fn amulet_vanishes(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Your amulet vanishes!",
            Locale::Uk => "Ваш амулет зникає!",
        }
    }

    /// C `Amulet_on` (flying): "You are now in flight."
    pub fn now_in_flight(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You are now in flight.",
            Locale::Uk => "Тепер ви летите.",
        }
    }

    /// C `Amulet_off` (strangulation): "Your %s is no longer constricted!"
    /// (Breathless, `body_part(NECK)`) or "You can breathe more easily!"
    pub fn throat_freed(breathless: bool, neck: &str, locale: Locale) -> String {
        match (locale, breathless) {
            (Locale::En, true) => format!("Your {neck} is no longer constricted!"),
            (Locale::En, false) => "You can breathe more easily!".into(),
            (Locale::Uk, true) => "Вашу шию більше не стискає!".into(),
            (Locale::Uk, false) => "Вам легше дихати!".into(),
        }
    }

    /// C `Amulet_off` (flying): "You %s." ("stop flying" over water or
    /// lava, "land").
    pub fn stop_flying(over_water: bool, locale: Locale) -> &'static str {
        match (locale, over_water) {
            (Locale::En, true) => "You stop flying.",
            (Locale::En, false) => "You land.",
            (Locale::Uk, true) => "Ви припиняєте летіти.",
            (Locale::Uk, false) => "Ви приземляєтеся.",
        }
    }

    /// C `Blindf_on`: "You can't see any more." / "You can see!" / "For the
    /// first time in your life, you can see!" (`sees`: 0, 1, 2).
    pub fn blindf_on_sight(sees: u8, locale: Locale) -> &'static str {
        match (locale, sees) {
            (Locale::En, 0) => "You can't see any more.",
            (Locale::En, 1) => "You can see!",
            (Locale::En, _) => "For the first time in your life, you can see!",
            (Locale::Uk, 0) => "Ви більше нічого не бачите.",
            (Locale::Uk, 1) => "Ви бачите!",
            (Locale::Uk, _) => "Уперше в житті ви бачите!",
        }
    }

    /// C `Blindf_off`: "You still cannot see." / "You can't see anything
    /// now!" / "You can see again." (`which`: 0, 1, 2).
    pub fn blindf_off_sight(which: u8, locale: Locale) -> &'static str {
        match (locale, which) {
            (Locale::En, 0) => "You still cannot see.",
            (Locale::En, 1) => "You can't see anything now!",
            (Locale::En, _) => "You can see again.",
            (Locale::Uk, 0) => "Ви досі нічого не бачите.",
            (Locale::Uk, 1) => "Тепер ви нічого не бачите!",
            (Locale::Uk, _) => "Ви знову бачите.",
        }
    }

    /// C `make_blinded(0L, TRUE)` when the BLINDED timeout runs out:
    /// "You can see again." (hallucinating, "Far out!  Everything is all
    /// cosmic again!"), or under a blindfold `Your(eyemsg, eyes, "itch")`,
    /// "Your eyes momentarily itch." (`sees`: the hero sees now).
    pub fn sees_again(hallu: bool, locale: Locale) -> &'static str {
        match (locale, hallu) {
            (Locale::En, false) => "You can see again.",
            (Locale::En, true) => "Far out!  Everything is all cosmic again!",
            (Locale::Uk, false) => "Ви знову бачите.",
            (Locale::Uk, true) => "Отакої!  Усе знову космічне!",
        }
    }

    /// C `make_blinded`, `make_hallucinated`: `eyemsg`, "Your %s momentarily %s.", of a
    /// hero who is blindfolded; her eyes twitch or itch.
    // C: potion.c make_blinded, make_hallucinated
    pub fn eyes_momentarily(eyes: &str, twitch: bool, locale: Locale) -> String {
        let verb = if twitch { "twitch" } else { "itch" };
        match (locale, twitch) {
            (Locale::En, _) => {
                let verb = crate::grammar::vtense(Some(eyes), verb);
                format!("Your {eyes} momentarily {verb}.")
            }
            (Locale::Uk, true) => "Ваші очі на мить сіпаються.".into(),
            (Locale::Uk, false) => "Ваші очі на мить сверблять.".into(),
        }
    }

    /// C timeout.c `choke_texts[]` (`blue` is `hcolor(NH_BLUE)`) and
    /// `choke_texts2[]` (Breathless or one in 50; `neck` is
    /// `body_part(NECK)`), for `Strangled` at `i` (5 down to 1).
    pub fn choke_text(i: u32, second: bool, neck: &str, blue: &str, locale: Locale) -> String {
        let k = 5usize.saturating_sub(i as usize).min(4);
        match (locale, second) {
            (Locale::En, false) => {
                let texts = [
                    "You find it hard to breathe.",
                    "You're gasping for air.",
                    "You can no longer breathe.",
                    "You're turning %s.",
                    "You suffocate.",
                ];
                texts[k].replace("%s", blue)
            }
            (Locale::En, true) => {
                let texts = [
                    "Your %s is becoming constricted.",
                    "Your blood is having trouble reaching your brain.",
                    "The pressure on your %s increases.",
                    "Your consciousness is fading.",
                    "You suffocate.",
                ];
                texts[k].replace("%s", neck)
            }
            (Locale::Uk, false) => {
                let texts = [
                    "Вам важко дихати.",
                    "Ви хапаєте ротом повітря.",
                    "Ви більше не можете дихати.",
                    "Ви синієте.",
                    "Ви задихаєтеся.",
                ];
                texts[k].into()
            }
            (Locale::Uk, true) => {
                let texts = [
                    "Вашу шию стискає дедалі сильніше.",
                    "Кров ледве доходить до мозку.",
                    "Тиск на шию зростає.",
                    "Свідомість згасає.",
                    "Ви задихаєтеся.",
                ];
                texts[k].into()
            }
        }
    }
}
