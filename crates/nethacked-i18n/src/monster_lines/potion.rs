//! Potions that hit, are breathed and are dipped into (C potion.c
//! `potionhit`, `potionbreathe`, `H2Opotion_dip`, `make_deaf`,
//! `make_vomiting`; dothrow.c `breakobj`; lock.c `chest_shatter_msg`).

use nethacked_types::Locale;

use super::trapfx::part_uk;
use super::turn::heat_reason;
use crate::grammar::{an, makeplural, s_suffix, vtense};
use crate::monnam::{
    mon_nam, monnam_cap, x_monnam, Article, MonsterView, SUPPRESS_IT, SUPPRESS_SADDLE,
};
use crate::{capitalize_first, Messages};

/// Where a potion breaks on a monster.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrashOn {
    Saddle,
    Head,
    /// The tail of a long worm (C `gn.notonhead`).
    Body,
    /// A monster without a head.
    Whole,
}

/// A line of the potions that names nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PotionLine {
    /// The hero did not see the potion break.
    Crash,
    /// Potion of acid on the hero: blessed, uncursed, cursed.
    BurnsALittle,
    Burns,
    BurnsALot,
    /// A wet towel over her face.
    VaporPasses,
    SmellsTerrible,
    MomentaryVision,
    Dizzy,
    /// `See_invisible`, or not.
    SeeThroughYourself,
    CouldNotSeeYourself,
    SeemsToHold,
    RatherTired,
    KneesFlexible,
    GetsDark,
    HearAgain,
    HearNothing,
    LessNauseated,
}

impl PotionLine {
    pub fn text(self, locale: Locale) -> &'static str {
        let (en, uk) = match self {
            Self::Crash => ("Crash!", "Брязь!"),
            Self::BurnsALittle => ("This burns a little!", "Це трохи пече!"),
            Self::Burns => ("This burns!", "Це пече!"),
            Self::BurnsALot => ("This burns a lot!", "Це страшенно пече!"),
            Self::VaporPasses => (
                "Some vapor passes harmlessly around you.",
                "Якась пара обтікає вас, не шкодячи.",
            ),
            Self::SmellsTerrible => (
                "Ulch!  That potion smells terrible!",
                "Фу!  Це зілля жахливо смердить!",
            ),
            Self::MomentaryVision => (
                "You have a momentary vision.",
                "Вам на мить являється видіння.",
            ),
            Self::Dizzy => (
                "You feel somewhat dizzy.",
                "У вас трохи паморочиться в голові.",
            ),
            Self::SeeThroughYourself => (
                "For an instant you could see right through yourself!",
                "На мить ви бачили крізь себе!",
            ),
            Self::CouldNotSeeYourself => (
                "For an instant you couldn't see yourself!",
                "На мить ви себе не бачили!",
            ),
            Self::SeemsToHold => (
                "Something seems to be holding you.",
                "Здається, щось вас тримає.",
            ),
            Self::RatherTired => ("You feel rather tired.", "Ви почуваєтеся доволі втомлено."),
            Self::KneesFlexible => (
                "Your knees seem more flexible now.",
                "Ваші коліна тепер ніби гнучкіші.",
            ),
            Self::GetsDark => ("It suddenly gets dark.", "Раптом темніє."),
            Self::HearAgain => ("You can hear again.", "Ви знову чуєте."),
            Self::HearNothing => (
                "You are unable to hear anything.",
                "Ви не можете нічого почути.",
            ),
            Self::LessNauseated => (
                "You feel much less nauseated now.",
                "Тепер вас нудить значно менше.",
            ),
        };
        match locale {
            Locale::En => en,
            Locale::Uk => uk,
        }
    }
}

/// A monster that a potion hits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PotionOnMon {
    SoundAndHale,
    Unharmed,
    RatherIll,
    Transparent,
    Appears,
    FallsAsleep,
    Healthier,
    /// `is_silent`: it cannot shriek.
    Writhes,
    Shrieks,
}

/// "Kicker's saddle": C `s_suffix(x_monnam(mon, ARTICLE_THE, 0, SUPPRESS_IT |
/// SUPPRESS_SADDLE, FALSE))`.
fn owner(mon: &MonsterView, locale: Locale) -> String {
    let suppress = SUPPRESS_IT | SUPPRESS_SADDLE;
    let who = x_monnam(mon, Article::The, None, suppress, false, locale);
    match locale {
        Locale::En => s_suffix(&who),
        Locale::Uk => who,
    }
}

impl Messages {
    /// C `bottlenames[]` and `hbottlenames[]` in Ukrainian.
    fn bottle_uk(bottle: &str) -> &str {
        match bottle {
            "bottle" => "пляшка",
            "phial" => "фіал",
            "flagon" => "фляга",
            "carafe" => "карафа",
            "flask" => "колба",
            "jar" => "банка",
            "vial" => "пробірка",
            "jug" => "глек",
            "pitcher" => "дзбан",
            "barrel" => "бочка",
            "tin" => "бляшанка",
            "bag" => "сумка",
            "box" => "коробка",
            "glass" => "склянка",
            "beaker" => "мензурка",
            "tumbler" => "чарка",
            "vase" => "ваза",
            "flowerpot" => "горщик",
            "pan" => "каструля",
            "thingy" => "штукенція",
            "mug" => "кухоль",
            "teacup" => "чашка",
            "teapot" => "чайник",
            "keg" => "барильце",
            "bucket" => "відро",
            "thermos" => "термос",
            "amphora" => "амфора",
            "wineskin" => "бурдюк",
            "parcel" => "пакунок",
            "bowl" => "миска",
            "ampoule" => "ампула",
            other => other,
        }
    }

    /// C `potionhit` (potion.c:1637) of the hero.
    pub fn bottle_crashes_on_you(bottle: &str, head: &str, locale: Locale) -> String {
        match locale {
            Locale::En => {
                format!("The {bottle} crashes on your {head} and breaks into shards.")
            }
            Locale::Uk => format!(
                "{} падає вам на {} і розлітається на друзки.",
                capitalize_first(Self::bottle_uk(bottle)),
                part_uk(head)
            ),
        }
    }

    /// C `potionhit` (potion.c:1675) of a monster the hero sees.
    pub fn bottle_crashes_on(
        bottle: &str,
        mon: &MonsterView,
        on: CrashOn,
        locale: Locale,
    ) -> String {
        let name = mon_nam(mon, locale);
        if locale == Locale::Uk {
            let bottle = capitalize_first(Self::bottle_uk(bottle));
            let where_ = match on {
                CrashOn::Saddle => format!("сідло ({})", owner(mon, locale)),
                CrashOn::Head => format!("голову ({name})"),
                CrashOn::Body => format!("тіло ({name})"),
                CrashOn::Whole => format!("ціль ({name})"),
            };
            return format!("{bottle} влучає в {where_} і розлітається на друзки.");
        }
        let target = match on {
            CrashOn::Saddle => format!("{} saddle", owner(mon, locale)),
            CrashOn::Head => format!("{} head", s_suffix(&name)),
            CrashOn::Body => format!("{} body", s_suffix(&name)),
            CrashOn::Whole => name,
        };
        format!("The {bottle} crashes on {target} and breaks into shards.")
    }

    /// C `potionhit` (potion.c:1688): `tobjnam` is `Tobjnam(obj, "evaporate")`,
    /// without its verb in Ukrainian.
    pub fn potion_evaporates(tobjnam: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{tobjnam}."),
            Locale::Uk => format!("{tobjnam} випаровується."),
        }
    }

    /// C `potionhit` (potion.c:1697), a potion of polymorph on the hero.
    pub fn feel_a_little_strange(halluc: bool, locale: Locale) -> &'static str {
        match (locale, halluc) {
            (Locale::En, true) => "You feel a little normal.",
            (Locale::En, false) => "You feel a little strange.",
            (Locale::Uk, true) => "Ви почуваєтеся трохи звичайно.",
            (Locale::Uk, false) => "Ви почуваєтеся трохи дивно.",
        }
    }

    /// C `saddle_glows` of `potionhit` (potion.c:1732): "Kicker's saddle
    /// glows"; `saddle` is `aobjnam(saddle, "glow")`.
    pub fn saddle_glows(mon: &MonsterView, saddle: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{} {saddle}", capitalize_first(&owner(mon, locale))),
            Locale::Uk => format!(
                "{}: {saddle} світиться",
                capitalize_first(&owner(mon, locale))
            ),
        }
    }

    /// C `potionhit` (potion.c:1741): `saddle` is `aobjnam(saddle, "get")`.
    pub fn saddle_gets_wet(mon: &MonsterView, saddle: &str, locale: Locale) -> String {
        let whose = capitalize_first(&owner(mon, locale));
        match locale {
            Locale::En => format!("{whose} {saddle} wet."),
            Locale::Uk => format!("{whose}: {saddle} намокає."),
        }
    }

    /// C `potionhit` (potion.c:1744-1893): what the potion does to `mon`.
    pub fn potion_on_mon(mon: &MonsterView, what: PotionOnMon, locale: Locale) -> String {
        let (en, uk) = match what {
            PotionOnMon::SoundAndHale => {
                ("looks sound and hale again.", "знову має здоровий вигляд.")
            }
            PotionOnMon::Unharmed => ("looks unharmed.", "має неушкоджений вигляд."),
            PotionOnMon::RatherIll => ("looks rather ill.", "має доволі хворий вигляд."),
            PotionOnMon::Transparent => (
                "briefly seems to be transparent.",
                "на мить здається прозорим.",
            ),
            PotionOnMon::Appears => ("appears!", "з'являється!"),
            PotionOnMon::FallsAsleep => ("falls asleep.", "засинає."),
            PotionOnMon::Healthier => ("looks healthier.", "має здоровіший вигляд."),
            PotionOnMon::Writhes => ("writhes in pain!", "корчиться від болю!"),
            PotionOnMon::Shrieks => ("shrieks in pain!", "верещить від болю!"),
        };
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} {en}"),
            Locale::Uk => format!("{who} {uk}"),
        }
    }

    /// C `potionbreathe` (potion.c:1959) and `breakobj` (dothrow.c:2514):
    /// "Your eyes sting!", "Your eyes water."; `eye` is the hero's
    /// `body_part(EYE)`.
    pub fn eyes_smart(eye: &str, one_eye: bool, sting: bool, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let eyes = if one_eye {
                    eye.to_string()
                } else {
                    makeplural(eye)
                };
                let (verb, end) = if sting {
                    ("sting", '!')
                } else {
                    ("water", '.')
                };
                format!("Your {eyes} {}{end}", vtense(Some(&eyes), verb))
            }
            Locale::Uk => match (one_eye, sting) {
                (true, true) => "Ваше око пече!",
                (true, false) => "Ваше око сльозиться.",
                (false, true) => "Ваші очі печуть!",
                (false, false) => "Ваші очі сльозяться.",
            }
            .into(),
        }
    }

    /// C `split_mon` (potion.c:2897) of the hero; `heat` as in
    /// [`Self::mon_multiplies`] without the hero's own.
    pub fn you_multiply(heat: Option<&MonsterView>, locale: Locale) -> String {
        let reason = heat_reason(heat.map(Some), locale);
        match locale {
            Locale::En => format!("You multiply{reason}!"),
            Locale::Uk => format!("Ви розмножуєтеся{reason}!"),
        }
    }

    /// C `H2Opotion_dip` (potion.c:1561-1564): `objphrase` is "Your dagger
    /// glows"; an aura of `color`, or the color itself.
    pub fn object_glows(objphrase: &str, color: DipGlow, locale: Locale) -> String {
        let (en, uk, aura) = match color {
            DipGlow::Amber => ("amber", "бурштиновим", false),
            DipGlow::LightBlue => ("light blue", "блакитною", true),
            DipGlow::Brown => ("brown", "коричневим", false),
            DipGlow::Black => ("black", "чорною", true),
        };
        match (locale, aura) {
            (Locale::En, true) => format!("{objphrase} with {} aura.", an(en)),
            (Locale::En, false) => format!("{objphrase} {en}."),
            (Locale::Uk, true) => format!("{objphrase} {uk} аурою."),
            (Locale::Uk, false) => format!("{objphrase} {uk}."),
        }
    }

    /// The `objphrase` of [`Self::object_glows`] for an object of the pack:
    /// C `Yobjnam2(obj, "glow")`.
    pub fn yobjnam2_glows(yobjnam2: &str, plural: bool, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{yobjnam2} {}", crate::grammar::otense(plural, "glow")),
            Locale::Uk => format!("{yobjnam2} світиться"),
        }
    }

    /// C `chest_shatter_msg` (lock.c:1282): "You see a flask shatter!"
    pub fn box_bottle_shatters(bottle: &str, blind: bool, locale: Locale) -> String {
        match (locale, blind) {
            (Locale::En, true) => format!("You hear {} shatter!", an(bottle)),
            (Locale::En, false) => format!("You see {} shatter!", an(bottle)),
            (Locale::Uk, true) => {
                format!("Ви чуєте, як розбивається {}!", Self::bottle_uk(bottle))
            }
            (Locale::Uk, false) => {
                format!("Ви бачите, як розбивається {}!", Self::bottle_uk(bottle))
            }
        }
    }
}

/// The color of an object dipped into holy or unholy water.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DipGlow {
    /// C `NH_AMBER`: a curse is lifted.
    Amber,
    /// C `NH_LIGHT_BLUE`: blessed.
    LightBlue,
    /// A blessing is lifted.
    Brown,
    /// C `NH_BLACK`: cursed.
    Black,
}
