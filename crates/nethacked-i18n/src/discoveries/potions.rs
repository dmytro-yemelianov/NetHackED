//! The texts of the potions: what C's `peffect_*` (`potion.c`) print when
//! the effect shows nothing, or only by the potion's blessing.

use nethacked_types::{Buc, Locale};

use crate::objnam::fruitname;
use crate::Messages;

impl Messages {
    /// C `peffect_water` (potion.c) of plain water.
    // not modelled: hliquid, a hallucinated liquid (M7)
    pub fn tastes_like_water(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "This tastes like water.",
            Locale::Uk => "На смак як вода.",
        }
    }

    /// C `peffect_booze` (potion.c).
    pub fn tastes_like_booze(diluted: bool, halluc: bool, locale: Locale) -> String {
        match locale {
            Locale::En => format!(
                "Ooph!  This tastes like {}{}!",
                if diluted { "watered down " } else { "" },
                if halluc {
                    "dandelion wine"
                } else {
                    "liquid fire"
                }
            ),
            Locale::Uk => format!(
                "Ух!  На смак як {}{}!",
                if diluted { "розбавлене " } else { "" },
                if halluc {
                    "вино з кульбаб"
                } else {
                    "рідке полум'я"
                }
            ),
        }
    }

    /// C `peffect_enlightenment` (potion.c) of a cursed potion.
    pub fn enlightenment_uneasy(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You have an uneasy feeling...",
            Locale::Uk => "Вас охоплює тривожне відчуття...",
        }
    }

    /// C `peffect_see_invisible` (potion.c), of fruit juice too.
    pub fn tastes_like_juice(cursed: bool, diluted: bool, halluc: bool, locale: Locale) -> String {
        let juice = fruitname(true);
        let juice_uk = crate::t_item(&juice, Locale::Uk);
        match (locale, cursed, halluc) {
            (Locale::En, true, true) => "Yecch!  This tastes overripe.".into(),
            (Locale::En, true, false) => "Yecch!  This tastes rotten.".into(),
            (Locale::En, false, _) => {
                let mixed = if diluted { "reconstituted " } else { "" };
                if halluc {
                    format!("This tastes like 10% real {mixed}{juice} all-natural beverage.")
                } else {
                    format!("This tastes like {mixed}{juice}.")
                }
            }
            (Locale::Uk, true, true) => "Фе!  На смак перестигле.".into(),
            (Locale::Uk, true, false) => "Фе!  На смак гниле.".into(),
            (Locale::Uk, false, _) => {
                let mixed = if diluted {
                    "відновлений "
                } else {
                    ""
                };
                if halluc {
                    format!("На смак як цілком природний напій, 10% {mixed}{juice_uk}.")
                } else {
                    format!("На смак як {mixed}{juice_uk}.")
                }
            }
        }
    }

    /// C `peffect_paralysis` (potion.c) of a hero it cannot hold.
    pub fn you_stiffen(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You stiffen momentarily.",
            Locale::Uk => "Ви на мить ціпенієте.",
        }
    }

    /// C `monster_detect` (detect.c) that finds no monster.
    pub fn you_feel_threatened(halluc: bool, locale: Locale) -> &'static str {
        match (locale, halluc) {
            (Locale::En, true) => "You get the heebie jeebies.",
            (Locale::En, false) => "You feel threatened.",
            (Locale::Uk, true) => "Вас бере дрож.",
            (Locale::Uk, false) => "Ви відчуваєте загрозу.",
        }
    }

    /// C `peffect_monster_detection` (potion.c), blessed, on a level without
    /// a monster.
    pub fn you_feel_lonely(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You feel lonely.",
            Locale::Uk => "Вам самотньо.",
        }
    }

    /// C `peffect_invisibility` (potion.c), cursed.
    pub fn your_presence_is_known(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "For some reason, you feel your presence is known.",
            Locale::Uk => "Чомусь вам здається, що про вашу присутність знають.",
        }
    }

    /// C `object_detect` (detect.c) that finds no object.
    pub fn you_feel_a_lack(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You feel a lack of something.",
            Locale::Uk => "Ви відчуваєте, що чогось бракує.",
        }
    }

    /// C `peffect_sickness` (potion.c).
    pub fn tastes_like_poison(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Yecch!  This stuff tastes like poison.",
            Locale::Uk => "Фе!  На смак як отрута.",
        }
    }

    /// C `peffect_oil` (potion.c) of oil that does not burn.
    pub fn oil_goes_down(cursed: bool, locale: Locale) -> &'static str {
        match (locale, cursed) {
            (Locale::En, true) => "This tastes like castor oil.",
            (Locale::En, false) => "That was smooth!",
            (Locale::Uk, true) => "На смак як рицинова олія.",
            (Locale::Uk, false) => "Пішло як по маслу!",
        }
    }

    /// C `peffect_acid` (potion.c).
    pub fn acid_burns(buc: Buc, locale: Locale) -> &'static str {
        match (locale, buc) {
            (Locale::En, Buc::Blessed) => "This burns a little!",
            (Locale::En, Buc::Cursed) => "This burns a lot!",
            (Locale::En, Buc::Uncursed) => "This burns like acid!",
            (Locale::Uk, Buc::Blessed) => "Це трохи пече!",
            (Locale::Uk, Buc::Cursed) => "Це страшенно пече!",
            (Locale::Uk, Buc::Uncursed) => "Це пече як кислота!",
        }
    }

    /// C `peffect_acid` (potion.c) of a hero acid cannot hurt.
    pub fn acid_tastes(halluc: bool, locale: Locale) -> &'static str {
        match (locale, halluc) {
            (Locale::En, true) => "This tastes tangy.",
            (Locale::En, false) => "This tastes sour.",
            (Locale::Uk, true) => "На смак пікантне.",
            (Locale::Uk, false) => "На смак кисле.",
        }
    }

    /// C `fix_petrification` (eat.c); `fine`: Charisma above 15.
    pub fn no_longer_stoned(halluc: bool, fine: bool, locale: Locale) -> &'static str {
        match (locale, halluc, fine) {
            (Locale::En, false, _) => "You feel limber!",
            (Locale::En, true, true) => "What a pity--you just ruined a future piece of fine art!",
            (Locale::En, true, false) => "What a pity--you just ruined a future piece of art!",
            (Locale::Uk, false, _) => "Ви відчуваєте гнучкість!",
            (Locale::Uk, true, true) => {
                "Як шкода: ви щойно зіпсували майбутній витвір образотворчого мистецтва!"
            }
            (Locale::Uk, true, false) => "Як шкода: ви щойно зіпсували майбутній витвір мистецтва!",
        }
    }
}
