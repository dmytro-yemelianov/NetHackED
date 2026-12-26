//! What another form cannot wear (M7c Y2; C do_wear.c `dowear`, `canwearobj`,
//! `accessory_or_armor_on`, `select_off`; invent.c `noarmor`).

use crate::{Locale, Messages};

/// Why her form keeps an armor or an accessory off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormRefusal<'a> {
    /// `dowear` of a very small or handless form.
    DontBother,
    /// The same by `P`.
    NoArmor,
    /// A cloak, a shirt or a suit on a body it does not fit.
    WillNotFit(&'a str),
    /// A helmet, by its simple name, over so many horns.
    OverHorns(&'a str, u32),
    NoFeet,
    Hooves,
    /// A ring without limbs, put on.
    RingWontStick,
    /// The same, taken off.
    RingStuck,
    /// Eyewear, by `ansimpleoname`.
    NoHead(&'a str),
}

impl Messages {
    /// C's line of `why`.
    // C: do_wear.c dowear, canwearobj, accessory_or_armor_on, select_off
    pub fn form_refusal(why: FormRefusal<'_>, locale: Locale) -> String {
        match locale {
            Locale::En => form_refusal_en(why),
            Locale::Uk => form_refusal_uk(why),
        }
    }

    /// C `noarmor(TRUE)` of a dragon whose armor is her skin: `skin` is
    /// `simpleonames(uskin)`, shortened as C shortens it.
    // C: invent.c noarmor
    pub fn armor_embedded(skin: &str, locale: Locale) -> String {
        let skin = skin.strip_prefix("set of ").unwrap_or(skin);
        let skin = skin.replacen(" dragon ", " ", 1);
        match locale {
            Locale::En => {
                format!("You are not wearing armor but have {skin} embedded in your skin.")
            }
            Locale::Uk => format!("На вас немає обладунків, але у вашу шкіру вросло: {skin}."),
        }
    }
}

fn form_refusal_en(why: FormRefusal<'_>) -> String {
    match why {
        FormRefusal::DontBother => "Don't even bother.".into(),
        FormRefusal::NoArmor => "You can't wear any armor in your current form.".into(),
        FormRefusal::WillNotFit(which) => format!("The {which} will not fit on your body."),
        FormRefusal::OverHorns(helm, horns) => {
            let s = if horns == 1 { "" } else { "s" };
            format!("The {helm} won't fit over your horn{s}.")
        }
        FormRefusal::NoFeet => "You have no feet...".into(),
        FormRefusal::Hooves => "You have too many hooves to wear boots.".into(),
        FormRefusal::RingWontStick => "You cannot make the ring stick to your body.".into(),
        FormRefusal::RingStuck => "The ring is stuck.".into(),
        FormRefusal::NoHead(what) => format!("You have no head to wear {what} on."),
    }
}

fn form_refusal_uk(why: FormRefusal<'_>) -> String {
    match why {
        FormRefusal::DontBother => "Навіть не намагайтеся.".into(),
        FormRefusal::NoArmor => "У цій подобі ви не можете носити обладунків.".into(),
        FormRefusal::WillNotFit(_) => "Це не налізе на ваше тіло.".into(),
        FormRefusal::OverHorns(_, 1) => "Це не налізе на ваш ріг.".into(),
        FormRefusal::OverHorns(..) => "Це не налізе на ваші роги.".into(),
        FormRefusal::NoFeet => "У вас немає ніг...".into(),
        FormRefusal::Hooves => "У вас забагато копит, щоб носити чоботи.".into(),
        FormRefusal::RingWontStick => "Каблучка не тримається на вашому тілі.".into(),
        FormRefusal::RingStuck => "Каблучка не знімається.".into(),
        FormRefusal::NoHead(_) => "У вас немає голови, щоб це надіти.".into(),
    }
}
