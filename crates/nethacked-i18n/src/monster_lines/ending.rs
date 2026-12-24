//! The end of the game (M6c card E1): the guardian angel of the Astral Plane (minion.c) and the
//! offering of the Amulet (pray.c).

use nethacked_types::Locale;

use crate::{capitalize_first, Messages};

fn pick(locale: Locale, en: &'static str, uk: &'static str) -> &'static str {
    match locale {
        Locale::En => en,
        Locale::Uk => uk,
    }
}

fn tr(locale: Locale, en: String, uk: String) -> String {
    match locale {
        Locale::En => en,
        Locale::Uk => uk,
    }
}

/// How the hero's god receives her on the Astral Plane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AngelVoice {
    /// She comes in conflict.
    Conflict,
    Worthy,
}

/// What an offering of the Amulet before the Astral Plane feels like.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TooSoon {
    Hallucinating,
    /// On an altar of her god: a big hint.
    OnTrack,
    Disgrace,
}

/// The smoke that takes her away.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmokeColor {
    Black,
    Orange,
}

// C: minion.c lose_guardian_angel, gain_guardian_angel
impl Messages {
    pub fn angel_rebukes(who: &str, locale: Locale) -> String {
        let (en, uk) = (
            format!("{who} rebukes you, saying:"),
            format!("{who} докоряє вам, кажучи:"),
        );
        tr(locale, en, uk)
    }

    pub fn have_more_conflict(locale: Locale) -> &'static str {
        pick(
            locale,
            "\"Since you desire conflict, have some more!\"",
            "«Якщо ти прагнеш розбрату, то май його ще більше!»",
        )
    }

    pub fn angel_vanishes(who: &str, locale: Locale) -> String {
        tr(locale, format!("{who} vanishes!"), format!("{who} зникає!"))
    }

    pub fn angel_voice(voice: AngelVoice, deaf: bool, locale: Locale) -> &'static str {
        let (en, uk) = match (voice, deaf) {
            (AngelVoice::Conflict, false) => ("A voice booms:", "Лунає голос:"),
            (AngelVoice::Conflict, true) => {
                ("You feel a booming voice:", "Ви відчуваєте гучний голос:")
            }
            (AngelVoice::Worthy, false) => ("A voice whispers:", "Голос шепоче:"),
            (AngelVoice::Worthy, true) => ("You feel a soft voice:", "Ви відчуваєте тихий голос:"),
        };
        pick(locale, en, uk)
    }

    pub fn angel_words(voice: AngelVoice, locale: Locale) -> &'static str {
        let (en, uk) = match voice {
            AngelVoice::Conflict => (
                "\"Thy desire for conflict shall be fulfilled!\"",
                "«Твоє прагнення розбрату буде вдоволене!»",
            ),
            AngelVoice::Worthy => (
                "\"Thou hast been worthy of me!\"",
                "«Ти показуєш себе гідно мене!»",
            ),
        };
        pick(locale, en, uk)
    }

    pub fn angel_near_you(blind: bool, locale: Locale) -> &'static str {
        match blind {
            false => pick(
                locale,
                "An angel appears near you.",
                "Поруч із вами з'являється ангел.",
            ),
            true => pick(
                locale,
                "You feel the presence of a friendly angel near you.",
                "Ви відчуваєте поруч присутність дружнього ангела.",
            ),
        }
    }
}

// C: pray.c offer_too_soon, offer_fake_amulet, dosacrifice
impl Messages {
    pub fn too_impaired_for_rite(locale: Locale) -> &'static str {
        pick(
            locale,
            "You are too impaired to perform the rite.",
            "Ви не в тому стані, щоб провести обряд.",
        )
    }

    pub fn offered_too_soon(why: TooSoon, locale: Locale) -> &'static str {
        let (en, uk) = match why {
            TooSoon::Hallucinating => ("You feel homesick.", "Ви сумуєте за домівкою."),
            TooSoon::OnTrack => (
                "You feel an urge to return to the surface.",
                "Ви відчуваєте потяг повернутися на поверхню.",
            ),
            TooSoon::Disgrace => ("You feel ashamed.", "Вам соромно."),
        };
        pick(locale, en, uk)
    }

    pub fn hear_nearby_thunderclap(hear: &str, locale: Locale) -> String {
        tr(
            locale,
            format!("{hear} a nearby thunderclap."),
            format!("{hear} удар грому поблизу."),
        )
    }

    pub fn realize_mistake(hallucinating: bool, locale: Locale) -> &'static str {
        match hallucinating {
            true => pick(
                locale,
                "You realize you have made a boo-boo.",
                "Ви розумієте, що сталася ляпка.",
            ),
            false => pick(
                locale,
                "You realize you have made a mistake.",
                "Ви розумієте, що сталася помилка.",
            ),
        }
    }

    pub fn oh_no(locale: Locale) -> &'static str {
        pick(locale, "Oh, no.", "О ні.")
    }
}

// C: pray.c offer_real_amulet, fry_by_god
impl Messages {
    pub fn offer_amulet_to(god: &str, locale: Locale) -> String {
        tr(
            locale,
            format!("You offer the Amulet of Yendor to {god}..."),
            format!("Ви підносите Амулет Єндора божеству {god}..."),
        )
    }

    pub fn bathed_in_darkness(locale: Locale) -> &'static str {
        pick(
            locale,
            "An invisible choir chants, and you are bathed in darkness...",
            "Невидимий хор виспівує, і вас огортає темрява...",
        )
    }

    /// Moloch keeps the hero's god down and kills her: two lines.
    pub fn moloch_shrugs(god: &str, locale: Locale) -> [String; 2] {
        match locale {
            Locale::En => [
                format!("Moloch shrugs and retains dominion over {god},"),
                "then mercilessly snuffs out your life.".into(),
            ],
            Locale::Uk => [
                format!("Молох знизує плечима і зберігає владу над божеством {god},"),
                "а тоді безжально гасить ваше життя.".into(),
            ],
        }
    }

    pub fn moloch_snarls(locale: Locale) -> &'static str {
        pick(
            locale,
            "Moloch snarls and tries again...",
            "Молох гарчить і пробує знову...",
        )
    }

    pub fn cloud_of_smoke(color: SmokeColor, locale: Locale) -> &'static str {
        match color {
            SmokeColor::Black => pick(
                locale,
                "A cloud of black smoke surrounds you...",
                "Вас оточує хмара чорного диму...",
            ),
            SmokeColor::Orange => pick(
                locale,
                "A cloud of orange smoke surrounds you...",
                "Вас оточує хмара помаранчевого диму...",
            ),
        }
    }

    /// Another god takes the Amulet over the hero's own: three lines.
    pub fn other_god_accepts(other: &str, own: &str, locale: Locale) -> [String; 3] {
        let (other_first, own_first) = (capitalize_first(other), capitalize_first(own));
        match locale {
            Locale::En => [
                format!("{other_first} accepts your gift, and gains dominion over {own}..."),
                format!("{own_first} is enraged..."),
                format!("Fortunately, {other} permits you to live..."),
            ],
            Locale::Uk => [
                format!("Божество {other} приймає ваш дар і здобуває владу над божеством {own}..."),
                format!("Божество {own} лютує..."),
                format!("На щастя, божество {other} дозволяє вам жити..."),
            ],
        }
    }

    pub fn bathed_in_radiance(locale: Locale) -> &'static str {
        pick(
            locale,
            "An invisible choir sings, and you are bathed in radiance...",
            "Невидимий хор співає, і вас огортає сяйво...",
        )
    }

    pub fn thou_hast_done_well(locale: Locale) -> &'static str {
        pick(
            locale,
            "Mortal, thou hast done well!",
            "Добре ж ти впорався, смертний!",
        )
    }

    pub fn gift_of_immortality(locale: Locale) -> &'static str {
        pick(
            locale,
            "\"In return for thy service, I grant thee the gift of Immortality!\"",
            "«За твою службу я дарую тобі безсмертя!»",
        )
    }

    pub fn status_of_demigod(female: bool, locale: Locale) -> &'static str {
        match female {
            true => pick(
                locale,
                "You ascend to the status of Demigoddess...",
                "Ви підноситеся до стану напівбогині...",
            ),
            false => pick(
                locale,
                "You ascend to the status of Demigod...",
                "Ви підноситеся до стану напівбога...",
            ),
        }
    }

    pub fn fried_by_god(disintegrated: bool, locale: Locale) -> &'static str {
        match disintegrated {
            true => pick(
                locale,
                "You disintegrate into a pile of dust!",
                "Ви розсипаєтеся на купу пороху!",
            ),
            false => pick(locale, "You fry to a crisp!", "Ви згораєте на вугіль!"),
        }
    }
}
