//! What C pickup.c says and asks when the hero tips a container out (`dotip`,
//! `tipcontainer`, `tipcontainer_gettarget`, `tipcontainer_checks`), makemon.c
//! `bagotricks` and mkobj.c `hornoplenty`.

use nethacked_types::Locale;

use crate::equipment::surface_uk;
use crate::grammar::{otense, the, vtense};
use crate::{capitalize_first, Messages};

/// What spills out of a thing that is no container.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spillage {
    Wax,
    Oil,
    Grease,
    Crumbs,
    Venom,
}

/// What becomes of it on water or lava.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpillEnd {
    Stays,
    /// On water.
    Dissipates,
    /// On lava.
    BurnsAway,
}

/// What comes out of a horn of plenty.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HornGift {
    Potion,
    Potions,
    Food,
}

impl Messages {
    /// C `dotip`: too loaded to tip a container of the floor; `many`: there
    /// are several.
    pub fn cannot_tip_loaded(many: bool, locale: Locale) -> &'static str {
        match (locale, many) {
            (Locale::En, true) => "You can't tip one while carrying so much.",
            (Locale::En, false) => "You can't tip it while carrying so much.",
            (Locale::Uk, _) => "Із такою ношею ви нічого не перевернете.",
        }
    }

    /// C `dotip`: the two halves of "There is a chest here, tip it?".
    pub fn tip_it_question(locale: Locale) -> [&'static str; 2] {
        match locale {
            Locale::En => ["There is ", " here, tip it?"],
            Locale::Uk => ["Висипати: ", "?"],
        }
    }

    /// C `choose_tip_container_menu`: its title.
    pub fn tip_which(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Tip which container?",
            Locale::Uk => "Що висипати?",
        }
    }

    /// C `choose_tip_container_menu`: its last row.
    pub fn tip_carried(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "tip something being carried",
            Locale::Uk => "щось зі своїх речей",
        }
    }

    /// C `getobj("tip")`.
    pub fn tip_what(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "What do you want to tip?",
            Locale::Uk => "Що ви хочете висипати?",
        }
    }

    /// C `tipcontainer_gettarget`: its title.
    pub fn where_to_tip(doname: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Where to tip the contents of {doname}"),
            Locale::Uk => format!("{}: куди висипати?", capitalize_first(doname)),
        }
    }

    /// C `tipcontainer_gettarget`: its first row.
    pub fn on_the_floor(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "on the floor",
            Locale::Uk => "на підлогу",
        }
    }

    /// C `tipcontainer`: the things come out; `into`: the `xname` of the
    /// container they go into; `terse`: their names follow.
    pub fn objects_spill(many: bool, into: Option<&str>, terse: bool, locale: Locale) -> String {
        let end = if terse { ':' } else { '.' };
        match (locale, into, many) {
            (Locale::En, Some(c), true) => format!("Objects tumble into {}.", the(c)),
            (Locale::En, Some(c), false) => format!("An object tumbles into {}.", the(c)),
            (Locale::En, None, true) => format!("Objects spill out{end}"),
            (Locale::En, None, false) => format!("An object spills out{end}"),
            (Locale::Uk, Some(c), true) => format!("Речі пересипаються сюди: {c}."),
            (Locale::Uk, Some(c), false) => format!("Річ падає сюди: {c}."),
            (Locale::Uk, None, true) => format!("Речі висипаються{end}"),
            (Locale::Uk, None, false) => format!("Випадає одна річ{end}"),
        }
    }

    /// C `tipcontainer`: `Doname2`, "drops to the floor."
    pub fn tipped_drops(doname: &str, plural: bool, surface: &str, locale: Locale) -> String {
        let what = capitalize_first(doname);
        match locale {
            Locale::En => format!("{what} {} to the {surface}.", otense(plural, "drop")),
            Locale::Uk => format!("{what}: тепер на {}.", surface_uk(surface)),
        }
    }

    /// C `tipcontainer`: `doname` blows a bag of holding up.
    pub fn tumbles_and_blasts(doname: &str, plural: bool, locale: Locale) -> String {
        match locale {
            Locale::En => format!(
                "As {doname} {} inside, you are blasted by a magical explosion!",
                otense(plural, "tumble")
            ),
            Locale::Uk => {
                format!("Щойно всередину падає {doname}, вас вражає магічний вибух!")
            }
        }
    }

    /// C `tipcontainer_checks`: `name` is `thesimpleoname`.
    pub fn tipped_locked(name: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{} is locked.", capitalize_first(name)),
            Locale::Uk => format!("{}: замкнено.", capitalize_first(name)),
        }
    }

    /// C `dotip`: a useless mess from a thing that is no container.
    pub fn some_spills(what: Spillage, surface: &str, end: SpillEnd, locale: Locale) -> String {
        let (english, ukrainian) = match what {
            Spillage::Wax => ("wax", "Трохи воску"),
            Spillage::Oil => ("oil", "Трохи олії"),
            Spillage::Grease => ("grease", "Трохи мастила"),
            Spillage::Crumbs => ("crumbs", "Трохи крихт"),
            Spillage::Venom => ("venom", "Трохи отрути"),
        };
        if locale == Locale::Uk {
            let end = match end {
                SpillEnd::Stays => "",
                SpillEnd::Dissipates => " й поволі розходиться",
                SpillEnd::BurnsAway => " й одразу згоряє",
            };
            return format!("{ukrainian} опиняється на {}{end}.", surface_uk(surface));
        }
        let verb = |v| vtense(Some(english), v);
        let end = match end {
            SpillEnd::Stays => String::new(),
            SpillEnd::Dissipates => format!(" and gradually {}", verb("dissipate")),
            SpillEnd::BurnsAway => format!(" and immediately {} away", verb("burn")),
        };
        format!("Some {english} {} onto the {surface}{end}.", verb("spill"))
    }

    /// C `dotip`: a potion cannot be poured; `xname`.
    pub fn securely_sealed(xname: &str, plural: bool, locale: Locale) -> String {
        match locale {
            Locale::En => format!("The {xname} {} securely sealed.", otense(plural, "are")),
            Locale::Uk => format!("{}: щільно закорковано.", capitalize_first(xname)),
        }
    }

    /// C `dotip` of a statue.
    pub fn nothing_interesting_happens(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Nothing interesting happens.",
            Locale::Uk => "Нічого цікавого не відбувається.",
        }
    }

    /// C `nothing_seems_to_happen` (decl.c).
    pub fn nothing_seems_to_happen(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Nothing seems to happen.",
            Locale::Uk => "Здається, нічого не відбувається.",
        }
    }

    /// C `bagotricks`: a bag of tricks known to be empty.
    pub fn its_empty(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "It's empty.",
            Locale::Uk => "Порожньо.",
        }
    }

    /// C `hornoplenty`.
    pub fn horn_spills(what: HornGift, locale: Locale) -> &'static str {
        match (locale, what) {
            (Locale::En, HornGift::Potion) => "A potion spills out.",
            (Locale::En, HornGift::Potions) => "Some potions spill out.",
            (Locale::En, HornGift::Food) => "Some food spills out.",
            (Locale::Uk, HornGift::Potion) => "Звідти випадає зілля.",
            (Locale::Uk, HornGift::Potions) => "Звідти випадають зілля.",
            (Locale::Uk, HornGift::Food) => "Звідти випадає якась їжа.",
        }
    }
}
