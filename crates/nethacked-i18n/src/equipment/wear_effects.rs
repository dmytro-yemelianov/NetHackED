//! Wear batch (M3 S3, S4) texts: what wearing armor and accessories does,
//! C do_wear.c (the `_on`/`_off` callbacks' lines).

use super::wear::wear_word_uk;
use crate::{Locale, Messages};

impl Messages {
    /// C `Boots_on` (speed boots) and `dragon_armor_handling` (blue):
    /// "You feel yourself speed up%s." / "You speed up%s." with " a bit
    /// more" when already fast.
    pub fn speed_up(feel: bool, more: bool, locale: Locale) -> &'static str {
        match (locale, feel, more) {
            (Locale::En, true, false) => "You feel yourself speed up.",
            (Locale::En, true, true) => "You feel yourself speed up a bit more.",
            (Locale::En, false, false) => "You speed up.",
            (Locale::En, false, true) => "You speed up a bit more.",
            (Locale::Uk, true, false) => "Ви відчуваєте, що пришвидшуєтеся.",
            (Locale::Uk, true, true) => "Ви відчуваєте, що ще трохи пришвидшуєтеся.",
            (Locale::Uk, false, false) => "Ви пришвидшуєтеся.",
            (Locale::Uk, false, true) => "Ви ще трохи пришвидшуєтеся.",
        }
    }

    /// C `toggle_stealth`, on: "You move very quietly." (not boots), "You
    /// float imperceptibly." (boots while levitating or flying), "You walk
    /// very quietly."; off: "You sure are noisy."
    pub fn stealth_toggled(on: bool, boots: bool, airborne: bool, locale: Locale) -> &'static str {
        match (locale, on, boots, airborne) {
            (Locale::En, false, _, _) => "You sure are noisy.",
            (Locale::En, true, false, _) => "You move very quietly.",
            (Locale::En, true, true, true) => "You float imperceptibly.",
            (Locale::En, true, true, false) => "You walk very quietly.",
            (Locale::Uk, false, _, _) => "Ви таки галасливі.",
            (Locale::Uk, true, false, _) => "Ви рухаєтеся дуже тихо.",
            (Locale::Uk, true, true, true) => "Ви непомітно ширяєте.",
            (Locale::Uk, true, true, false) => "Ви ступаєте дуже тихо.",
        }
    }

    /// C `toggle_displacement`: "You feel that monsters%s have difficulty
    /// pinpointing your location." (" no longer" off).
    pub fn displacement_toggled(on: bool, locale: Locale) -> &'static str {
        match (locale, on) {
            (Locale::En, true) => {
                "You feel that monsters have difficulty pinpointing your location."
            }
            (Locale::En, false) => {
                "You feel that monsters no longer have difficulty pinpointing your location."
            }
            (Locale::Uk, true) => "Ви відчуваєте, що чудовиськам важко вас точно знайти.",
            (Locale::Uk, false) => "Ви відчуваєте, що чудовиськам більше не важко вас знайти.",
        }
    }

    /// C `Cloak_on` (cloak of invisibility): "Suddenly you can%s yourself."
    /// (" see through" with See_invisible, else "not see"); `Cloak_off`:
    /// "Suddenly you can %s." ("no longer see through yourself", "see
    /// yourself").
    pub fn suddenly_invisible(on: bool, see_invis: bool, locale: Locale) -> &'static str {
        match (locale, on, see_invis) {
            (Locale::En, true, true) => "Suddenly you can see through yourself.",
            (Locale::En, true, false) => "Suddenly you cannot see yourself.",
            (Locale::En, false, true) => "Suddenly you can no longer see through yourself.",
            (Locale::En, false, false) => "Suddenly you can see yourself.",
            (Locale::Uk, true, true) => "Раптом ви бачите себе наскрізь.",
            (Locale::Uk, true, false) => "Раптом ви не бачите себе.",
            (Locale::Uk, false, true) => "Раптом ви більше не бачите себе наскрізь.",
            (Locale::Uk, false, false) => "Раптом ви бачите себе.",
        }
    }

    /// C `Cloak_on` (mummy wrapping): "You can %s!" ("no longer see through
    /// yourself", "see yourself"); `Cloak_off`: "You can %s." ("see through
    /// yourself", "no longer see yourself").
    pub fn wrapping_visible(on: bool, see_invis: bool, locale: Locale) -> &'static str {
        match (locale, on, see_invis) {
            (Locale::En, true, true) => "You can no longer see through yourself!",
            (Locale::En, true, false) => "You can see yourself!",
            (Locale::En, false, true) => "You can see through yourself.",
            (Locale::En, false, false) => "You can no longer see yourself.",
            (Locale::Uk, true, true) => "Ви більше не бачите себе наскрізь!",
            (Locale::Uk, true, false) => "Ви бачите себе!",
            (Locale::Uk, false, true) => "Ви бачите себе наскрізь.",
            (Locale::Uk, false, false) => "Ви більше не бачите себе.",
        }
    }

    /// C `Cloak_on` (oilskin cloak): "%s very tightly." (`Tobjnam(uarmc,
    /// "fit")`).
    pub fn fits_very_tightly(the_cloak: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{} fits very tightly.", crate::capitalize_first(the_cloak)),
            Locale::Uk => format!("{} сидить дуже щільно.", crate::capitalize_first(the_cloak)),
        }
    }

    /// C `Helmet_on` (dunce cap): "%s for a moment." (blind, `Tobjnam(uarmh,
    /// "vibrate")`) or "%s %s for a moment." (`Tobjnam(uarmh, "glow")`,
    /// `hcolor(NH_BLACK)`).
    pub fn dunce_cap_curses(the_cap: &str, blind: bool, locale: Locale) -> String {
        let cap = crate::capitalize_first(the_cap);
        match (locale, blind) {
            (Locale::En, true) => format!("{cap} vibrates for a moment."),
            (Locale::En, false) => format!("{cap} glows black for a moment."),
            (Locale::Uk, true) => format!("{cap} на мить вібрує."),
            (Locale::Uk, false) => format!("{cap} на мить світиться чорним."),
        }
    }

    /// C `Helmet_on` (dunce cap): "My brain hurts!" when hallucinating, else
    /// `You_feel("%s.")`: "like sitting in a corner" or "giddy".
    pub fn dunce_cap_feel(halluc: bool, corner: bool, locale: Locale) -> &'static str {
        match (locale, halluc, corner) {
            (Locale::En, true, _) => "My brain hurts!",
            (Locale::En, false, true) => "You feel like sitting in a corner.",
            (Locale::En, false, false) => "You feel giddy.",
            (Locale::Uk, true, _) => "Мій мозок болить!",
            (Locale::Uk, false, true) => "Вам хочеться сісти в куток.",
            (Locale::Uk, false, false) => "У вас паморочиться в голові.",
        }
    }

    /// C `uchangealign` (A_CG_HELM_ON): "Your mind oscillates %s."
    /// ("wildly" hallucinating, else "briefly"); (A_CG_HELM_OFF): "Your mind
    /// is %s." ("much of a muchness", "back in sync with your body").
    pub fn helm_mind(on: bool, halluc: bool, locale: Locale) -> &'static str {
        match (locale, on, halluc) {
            (Locale::En, true, true) => "Your mind oscillates wildly.",
            (Locale::En, true, false) => "Your mind oscillates briefly.",
            (Locale::En, false, true) => "Your mind is much of a muchness.",
            (Locale::En, false, false) => "Your mind is back in sync with your body.",
            (Locale::Uk, true, true) => "Ваш розум шалено коливається.",
            (Locale::Uk, true, false) => "Ваш розум на мить коливається.",
            (Locale::Uk, false, true) => "Ваш розум — те саме, що й був.",
            (Locale::Uk, false, false) => "Ваш розум знову в злагоді з тілом.",
        }
    }

    /// C `wielding_corpse`: "You %s %s in your bare %s." ("now wield" when
    /// gloves came off, else "are wielding"; the corpse; "hands").
    pub fn wielding_corpse_bare(gloves: bool, corpse: &str, locale: Locale) -> String {
        match (locale, gloves) {
            (Locale::En, true) => format!("You now wield {corpse} in your bare hands."),
            (Locale::En, false) => format!("You are wielding {corpse} in your bare hands."),
            (Locale::Uk, true) => format!("Тепер ви тримаєте {corpse} голими руками."),
            (Locale::Uk, false) => format!("Ви тримаєте {corpse} голими руками."),
        }
    }

    /// C `do_takeoff` (W_WEP): "You are no longer wielding either weapon."
    /// (two-weapon) or "You are %s." (`empty_handed()`: "empty handed" with
    /// gloves, else "bare handed").
    pub fn unwielded(twoweap: bool, gloves: bool, locale: Locale) -> &'static str {
        match (locale, twoweap, gloves) {
            (Locale::En, true, _) => "You are no longer wielding either weapon.",
            (Locale::En, false, true) => "You are empty handed.",
            (Locale::En, false, false) => "You are bare handed.",
            (Locale::Uk, true, _) => "Ви більше не тримаєте жодної зброї.",
            (Locale::Uk, false, true) => "Ваші руки порожні.",
            (Locale::Uk, false, false) => "Ви з голими руками.",
        }
    }

    /// C `do_takeoff` (W_SWAPWEP): "You %sno longer %s." ("are " and
    /// "wielding two weapons at once" two-weapon, else "have a second weapon
    /// readied").
    pub fn swapwep_off(twoweap: bool, locale: Locale) -> &'static str {
        match (locale, twoweap) {
            (Locale::En, true) => "You are no longer wielding two weapons at once.",
            (Locale::En, false) => "You no longer have a second weapon readied.",
            (Locale::Uk, true) => "Ви більше не б'єтеся двома зброями одночасно.",
            (Locale::Uk, false) => "У вас більше немає напоготові другої зброї.",
        }
    }

    /// C `do_takeoff` (W_QUIVER): "You no longer have ammunition readied."
    pub fn quiver_off(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You no longer have ammunition readied.",
            Locale::Uk => "У вас більше немає набоїв напоготові.",
        }
    }
}

impl Messages {
    /// C `make_hallucinated` with a mask (gold dragon scales): "Everything
    /// %s SO boring now." (on) or "Oh wow!  Everything %s so cosmic!"
    /// (off; C has two spaces), "looks" or, blind, "feels".
    pub fn halluc_toggled(cosmic: bool, blind: bool, locale: Locale) -> &'static str {
        match (locale, cosmic, blind) {
            (Locale::En, false, false) => "Everything looks SO boring now.",
            (Locale::En, false, true) => "Everything feels SO boring now.",
            (Locale::En, true, false) => "Oh wow!  Everything looks so cosmic!",
            (Locale::En, true, true) => "Oh wow!  Everything feels so cosmic!",
            (Locale::Uk, false, _) => "Усе тепер ТАКЕ нудне.",
            (Locale::Uk, true, _) => "Ого!  Усе таке космічне!",
        }
    }

    /// C `accessory_or_armor_on`: "There are no more %s%s to fill."
    /// ("ring-" and "fingers" for a humanoid).
    pub fn no_more_ring_fingers(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "There are no more ring-fingers to fill.",
            Locale::Uk => "Вільних пальців для каблучки більше немає.",
        }
    }

    /// C `accessory_or_armor_on`: "Your %s are too slippery to remove, so
    /// you cannot put on the ring."
    pub fn gloves_slippery_for_ring(gloves: &str, locale: Locale) -> String {
        match locale {
            Locale::En => {
                format!("Your {gloves} are too slippery to remove, so you cannot put on the ring.")
            }
            Locale::Uk => format!(
                "Ваші {} надто слизькі, щоб їх зняти, тож каблучку не вдягнути.",
                wear_word_uk(gloves)
            ),
        }
    }

    /// C `accessory_or_armor_on`: "You cannot remove your gloves to put on
    /// the ring." (C's `c_gloves`).
    pub fn gloves_cursed_for_ring(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You cannot remove your gloves to put on the ring.",
            Locale::Uk => "Ви не можете зняти рукавиці, щоб вдягнути каблучку.",
        }
    }

    /// C `accessory_or_armor_on`: "You cannot free your weapon %s to put on
    /// the ring." ("hand", "hands" for a two-hander).
    pub fn cannot_free_weapon_hand(hands: bool, locale: Locale) -> &'static str {
        match (locale, hands) {
            (Locale::En, false) => "You cannot free your weapon hand to put on the ring.",
            (Locale::En, true) => "You cannot free your weapon hands to put on the ring.",
            (Locale::Uk, false) => "Ви не можете звільнити руку зі зброєю, щоб вдягнути каблучку.",
            (Locale::Uk, true) => "Ви не можете звільнити руки зі зброєю, щоб вдягнути каблучку.",
        }
    }

    /// C `accessory_or_armor_on`: "Your %s is already covered by a towel."
    /// (`body_part(FACE)`).
    pub fn face_covered_by_towel(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Your face is already covered by a towel.",
            Locale::Uk => "Ваше обличчя вже вкрите рушником.",
        }
    }

    /// C `select_off`: "You cannot %s to remove the ring." (`why`: "free a
    /// weapon hand", "take off your \[slippery \]gloves").
    pub fn cannot_to_remove_ring(why: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You cannot {why} to remove the ring."),
            Locale::Uk => {
                let why = if why.starts_with("free") {
                    "звільнити руку зі зброєю"
                } else {
                    "зняти рукавиці"
                };
                format!("Ви не можете {why}, щоб зняти каблучку.")
            }
        }
    }
}
