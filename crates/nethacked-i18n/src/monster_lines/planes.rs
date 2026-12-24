//! What the hero is told on the Planes of Air, Fire and Water (M6c W1).

use crate::{Locale, Messages};

impl Messages {
    // C: mkmaze.c fumaroles
    pub fn hear_a_whoosh(loud: bool, locale: Locale) -> &'static str {
        match (locale, loud) {
            (Locale::En, true) => "You hear a loud whoosh!",
            (Locale::En, false) => "You hear a whoosh!",
            (Locale::Uk, true) => "Ви чуєте гучне шипіння пари!",
            (Locale::Uk, false) => "Ви чуєте шипіння пари!",
        }
    }

    /// `you_feel` is what `You_feel` begins with.
    // C: mon.c elemental_clog
    pub fn besieged(you_feel: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{you_feel} besieged."),
            Locale::Uk => format!("{you_feel}, що вас узято в облогу."),
        }
    }

    // C: hack.c water_friction
    pub fn water_turbulence(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Water turbulence affects your movements.",
            Locale::Uk => "Вир води збиває вас зі шляху.",
        }
    }

    // C: hack.c water_turbulence
    pub fn too_much_to_climb_out(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You are carrying too much to climb out of the water.",
            Locale::Uk => "Ви несете забагато, щоб вибратися з води.",
        }
    }

    /// The hero without footing on the Plane of Air, C's cases 0 to 2.
    // C: hack.c air_turbulence
    pub fn air_turbulence(case: u32, locale: Locale) -> &'static str {
        match (locale, case) {
            (Locale::En, 0) => "You tumble in place.",
            (Locale::En, 1) => "You can't control your movements very well.",
            (Locale::En, _) => "It's hard to walk in thin air.",
            (Locale::Uk, 0) => "Ви перекидаєтеся на місці.",
            (Locale::Uk, 1) => "Ви не дуже добре керуєте своїми рухами.",
            (Locale::Uk, _) => "Важко ходити в розрідженому повітрі.",
        }
    }

    // C: timeout.c do_storms
    pub fn kaboom(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Kaboom!!!  Boom!!  Boom!!",
            Locale::Uk => "Ба-бах!!!  Бах!!  Бах!!",
        }
    }

    /// `you_hear` is what `You_hear` begins with.
    // C: timeout.c do_storms
    pub fn rumbling_noise(you_hear: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{you_hear} a rumbling noise."),
            Locale::Uk => format!("{you_hear} гуркіт."),
        }
    }
}
