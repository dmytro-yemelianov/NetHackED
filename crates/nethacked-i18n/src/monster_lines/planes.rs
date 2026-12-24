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

    // C: trap.c float_up
    pub fn gain_control_of_movements(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You gain control over your movements.",
            Locale::Uk => "Ви опановуєте свої рухи.",
        }
    }

    // C: trap.c float_down
    pub fn begin_to_tumble(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You begin to tumble in place.",
            Locale::Uk => "Ви починаєте перекидатися на місці.",
        }
    }

    /// `you_feel` is what `You_feel` begins with.
    // C: trap.c float_down
    pub fn feel_heavier(you_feel: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{you_feel} heavier."),
            Locale::Uk => format!("{you_feel}, що стали важчими."),
        }
    }

    /// `place` is C's `surface` on the Plane of Air, "water" or "bubble of air" on that of Water.
    // C: do.c dodown
    pub fn floating_in(place: &str, locale: Locale) -> String {
        match (locale, place) {
            (Locale::En, "bubble of air") => "You are floating in a bubble of air.".into(),
            (Locale::En, _) => format!("You are floating in the {place}."),
            (Locale::Uk, "water") => "Ви ширяєте у воді.".into(),
            (Locale::Uk, "cloud") => "Ви ширяєте в хмарі.".into(),
            (Locale::Uk, "bubble of air") => "Ви ширяєте в бульбашці повітря.".into(),
            (Locale::Uk, _) => "Ви ширяєте в повітрі.".into(),
        }
    }

    // C: hack.c pooleffects
    pub fn pop_into_a_bubble(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You pop into an air bubble.",
            Locale::Uk => "Ви випірнаєте в повітряну бульбашку.",
        }
    }

    // C: zap.c zap_over_floor
    pub fn some_water_boils(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Some water boils.",
            Locale::Uk => "Частина води закипає.",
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
