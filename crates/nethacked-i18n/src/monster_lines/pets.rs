//! Pets: their sounds, their taming, their meals and their hunger (C dog.c,
//! dogmove.c, sounds.c, muse.c `mon_reflects`).

use nethacked_types::Locale;

use crate::grammar::vtense;
use crate::monnam::{monnam_cap, noit_monnam_cap, noit_or_your_monnam_cap, MonsterView};
use crate::Messages;

/// C `h_sounds[]` (sounds.c:341): what a hallucinating hero hears; the
/// callers draw `rn2` of its length.
pub use nethacked_data::shop_tables::H_SOUNDS as HALLU_SOUNDS;

/// C `Exclam[]` of `maybe_gasp` (sounds.c:549): English, then Ukrainian.
const GASPS: [(&str, &str); 5] = [
    ("Gasp!", "Ах!"),
    ("Uh-oh.", "Ой-ой."),
    ("Oh my!", "Боже мій!"),
    ("What?", "Що?"),
    ("Why?", "Чому?"),
];

/// What `domonnoise` says of an animal (sounds.c:837-955), the words after
/// its name; `Nevermore` is the raven's speech.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum AnimalNoise {
    Howls,
    Whines,
    Yips,
    Barks,
    Growls,
    Yowls,
    Meows,
    Purrs,
    Mews,
    Snarls,
    GrowlsAngrily,
    Roars,
    Squeaks,
    Nevermore,
    Squawks,
    Hisses,
    Drones,
    BuzzesAngrily,
    Grunts,
    Neighs,
    Whinnies,
    Whickers,
    Moos,
    Bellows,
    Chirps,
    WailsMournfully,
    Gurgles,
    Burbles,
    Trumpets,
}

impl AnimalNoise {
    fn words(self, locale: Locale) -> &'static str {
        use AnimalNoise::*;
        let (en, uk) = match self {
            Howls => ("howls.", "виє."),
            Whines => ("whines.", "скиглить."),
            Yips => ("yips.", "дзявкає."),
            Barks => ("barks.", "гавкає."),
            Growls => ("growls.", "гарчить."),
            Yowls => ("yowls.", "завиває."),
            Meows => ("meows.", "нявкає."),
            Purrs => ("purrs.", "муркоче."),
            Mews => ("mews.", "м'явкає."),
            Snarls => ("snarls.", "гаркає."),
            GrowlsAngrily => ("growls!", "гарчить!"),
            Roars => ("roars!", "реве!"),
            Squeaks => ("squeaks.", "пищить."),
            Nevermore => ("Nevermore!", "Ніколи більше!"),
            Squawks => ("squawks.", "скрекоче."),
            Hisses => ("hisses!", "шипить!"),
            Drones => ("drones.", "гуде."),
            BuzzesAngrily => ("buzzes angrily.", "сердито дзижчить."),
            Grunts => ("grunts.", "рохкає."),
            Neighs => ("neighs.", "ірже."),
            Whinnies => ("whinnies.", "тихо ірже."),
            Whickers => ("whickers.", "фиркає."),
            Moos => ("moos.", "мукає."),
            Bellows => ("bellows!", "ричить!"),
            Chirps => ("chirps.", "цвірінькає."),
            WailsMournfully => ("wails mournfully.", "жалібно голосить."),
            Gurgles => ("gurgles.", "булькоче."),
            Burbles => ("burbles.", "бурмоче."),
            Trumpets => ("trumpets!", "сурмить!"),
        };
        match locale {
            Locale::En => en,
            Locale::Uk => uk,
        }
    }
}

/// What makes a monster reflect (C `mon_reflects`, muse.c:2803-2829).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Reflector {
    Shield,
    Weapon,
    Amulet,
    Armor,
    Scales,
}

impl Reflector {
    /// The word C passes to the caller's line.
    pub fn name(self, locale: Locale) -> &'static str {
        match (locale, self) {
            (Locale::En, Self::Shield) => "shield",
            (Locale::En, Self::Weapon) => "weapon",
            (Locale::En, Self::Amulet) => "amulet",
            (Locale::En, Self::Armor) => "armor",
            (Locale::En, Self::Scales) => "scales",
            (Locale::Uk, Self::Shield) => "щит",
            (Locale::Uk, Self::Weapon) => "зброя",
            (Locale::Uk, Self::Amulet) => "амулет",
            (Locale::Uk, Self::Armor) => "обладунок",
            (Locale::Uk, Self::Scales) => "луска",
        }
    }
}

/// A verb of `growl_sound`, `yelp`, `whimper` or `h_sounds`, in the third
/// person: its own form in Ukrainian.
fn noise_uk(verb: &str) -> &'static str {
    match verb {
        "hiss" => "шипить",
        "growl" => "гарчить",
        "roar" | "bellow" => "реве",
        "buzz" => "дзижчить",
        "squeal" => "верещить",
        "screech" | "screak" => "пронизливо кричить",
        "neigh" => "ірже",
        "wail" => "голосить",
        "groan" => "стогне",
        "low" | "moo" => "мукає",
        "commotion" => "зчиняє гамір",
        "yowl" => "завиває",
        "arch" => "вигинає спину",
        "yelp" => "скавучить",
        "recoil" => "відсахується",
        "snarl" => "гаркає",
        "bluff" => "вдає погрозу",
        "quiver" => "тремтить",
        "thrash" => "б'ється",
        "cringe" => "зіщулюється",
        "whimper" => "скиглить",
        "whine" => "скавчить",
        _ => hallu_uk(verb),
    }
}

/// The Ukrainian of the rest of [`HALLU_SOUNDS`]; "scream" for any other.
fn hallu_uk(verb: &str) -> &'static str {
    match verb {
        "beep" => "бібікає",
        "boing" => "бумкає",
        "sing" => "співає",
        "belche" | "burp" => "відригує",
        "creak" => "рипить",
        "cough" => "кашляє",
        "rattle" => "деренчить",
        "ululate" => "завиває",
        "pop" => "лускає",
        "jingle" => "дзеленчить",
        "sniffle" => "шмигає носом",
        "tinkle" => "дзенькає",
        "eep" => "пищить",
        "clatter" => "гуркоче",
        "hum" => "гуде",
        "sizzle" => "шкварчить",
        "twitter" => "щебече",
        "wheeze" => "хрипить",
        "rustle" => "шелестить",
        "honk" => "гудить",
        "lisp" => "шепелявить",
        "yodel" => "йодлює",
        "coo" => "воркує",
        "boom" => "бухкає",
        "murmur" => "бурмоче",
        "oink" => "рохкає",
        "quack" => "крякає",
        "rumble" => "гуркотить",
        "twang" => "бренькає",
        "toot" => "дудить",
        "gargle" => "булькоче",
        "hoot" => "ухкає",
        "warble" => "виспівує",
        _ => "кричить",
    }
}

impl Messages {
    /// C `growl` (sounds.c:416) and `yelp` (sounds.c:467), "%s %s!", and
    /// `whimper` (sounds.c:507), "%s %s.": `verb` is C's word.
    pub fn mon_noise(mon: &MonsterView, verb: &str, bang: bool, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        let end = if bang { '!' } else { '.' };
        match locale {
            Locale::En => format!("{who} {}{end}", vtense(None, verb)),
            Locale::Uk => format!("{who} {}{end}", noise_uk(verb)),
        }
    }

    /// C `domonnoise` (sounds.c:1223, 1238): "%s %s" with an animal's words,
    /// or what it says aloud.
    pub fn animal_noise(mon: &MonsterView, noise: AnimalNoise, locale: Locale) -> String {
        let words = noise.words(locale);
        match noise {
            AnimalNoise::Nevermore => format!("\"{words}\""),
            _ => format!("{} {words}", monnam_cap(mon, locale)),
        }
    }

    /// C `beg` (sounds.c:532): `verbalize("I'm hungry.")`.
    pub fn pet_says_hungry(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "\"I'm hungry.\"",
            Locale::Uk => "\"Їсти хочу.\"",
        }
    }

    /// C `beg` (sounds.c:539).
    pub fn mon_seems_famished(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} seems famished."),
            Locale::Uk => format!("{who} помітно голодує."),
        }
    }

    /// C `maybe_gasp` (sounds.c:549): the exclamation `i` of `rn2(5)`.
    pub fn gasp(i: usize, locale: Locale) -> &'static str {
        let (en, uk) = GASPS[i % GASPS.len()];
        match locale {
            Locale::En => en,
            Locale::Uk => uk,
        }
    }

    /// The number of C's exclamations: `SIZE(Exclam)`.
    pub fn gasps() -> u32 {
        GASPS.len() as u32
    }

    /// C `tamedog` (dog.c:1170): "seems more amiable", or "really chill".
    pub fn mon_seems_amiable(mon: &MonsterView, halluc: bool, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match (locale, halluc) {
            (Locale::En, false) => format!("{who} seems more amiable."),
            (Locale::En, true) => format!("{who} seems really chill."),
            (Locale::Uk, false) => format!("{who} поводиться приязніше."),
            (Locale::Uk, true) => format!("{who} геть розслабляється."),
        }
    }

    /// C `tamedog` (dog.c:1205): `obj` is `the(xname(obj))`; a big corpse
    /// catches the pet, "or vice versa!".
    pub fn mon_catches(mon: &MonsterView, obj: &str, big: bool, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match (locale, big) {
            (Locale::En, false) => format!("{who} catches {obj}."),
            (Locale::En, true) => format!("{who} catches {obj}, or vice versa!"),
            (Locale::Uk, false) => format!("{who} ловить {obj}."),
            (Locale::Uk, true) => format!("{who} ловить {obj}, чи навпаки!"),
        }
    }

    /// C `tamedog` (dog.c:1209): the verb of `Tobjnam(obj, "stop")`.
    pub fn stop_verb(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "stop",
            Locale::Uk => "зупиняється",
        }
    }

    /// C `tamedog` (dog.c:1209): "%s." of `Tobjnam(obj, "stop")`.
    pub fn obj_stops(tobjnam: &str) -> String {
        format!("{tobjnam}.")
    }

    /// C `tamedog` (dog.c:1271): "seems quite friendly", or "approachable".
    pub fn mon_seems_friendly(mon: &MonsterView, halluc: bool, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match (locale, halluc) {
            (Locale::En, false) => format!("{who} seems quite friendly."),
            (Locale::En, true) => format!("{who} seems quite approachable."),
            (Locale::Uk, false) => format!("{who} поводиться цілком дружньо."),
            (Locale::Uk, true) => format!("{who} поводиться зовсім невимушено."),
        }
    }

    /// C `wary_dog` (dog.c:1318): "seems unable" (peaceful) or "refuses" to
    /// look the hero in the eye.
    pub fn mon_wont_look_at_you(mon: &MonsterView, peaceful: bool, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match (locale, peaceful) {
            (Locale::En, true) => format!("{who} seems unable to look you in the eye."),
            (Locale::En, false) => format!("{who} refuses to look you in the eye."),
            (Locale::Uk, true) => format!("{who} не може подивитися вам у вічі."),
            (Locale::Uk, false) => format!("{who} відмовляється дивитися вам у вічі."),
        }
    }

    /// C `wary_dog` (dog.c:1323).
    pub fn mon_avoids_your_gaze(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} avoids your gaze."),
            Locale::Uk => format!("{who} уникає вашого погляду."),
        }
    }

    /// C `wary_dog` (dog.c:1335): "is no longer tame" (peaceful) or "has
    /// become feral".
    pub fn mon_no_longer_tame(mon: &MonsterView, peaceful: bool, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match (locale, peaceful) {
            (Locale::En, true) => format!("{who} is no longer tame."),
            (Locale::En, false) => format!("{who} has become feral."),
            (Locale::Uk, true) => format!("{who} більше вас не слухається."),
            (Locale::Uk, false) => format!("{who} дичавіє."),
        }
    }

    /// C `dog_eat` (dogmove.c:287): a pet that tunnels.
    pub fn pet_digs_in(mon: &MonsterView, locale: Locale) -> String {
        let who = noit_monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} digs in."),
            Locale::Uk => format!("{who} береться до їжі."),
        }
    }

    /// C `dog_eat` (dogmove.c:289, 293): "The kitten devours a tripe
    /// ration.", or "It eats ..." with no name (`mon` is `None`).
    pub fn pet_eats(mon: Option<&MonsterView>, devour: bool, obj: &str, locale: Locale) -> String {
        let who = match (mon, locale) {
            (Some(m), _) if devour => noit_or_your_monnam_cap(m, locale),
            (Some(m), _) => noit_monnam_cap(m, locale),
            (None, Locale::En) => "It".into(),
            (None, Locale::Uk) => "Щось".into(),
        };
        let verb = match (locale, devour) {
            (Locale::En, true) => "devours",
            (Locale::En, false) => "eats",
            (Locale::Uk, true) => "пожирає",
            (Locale::Uk, false) => "їсть",
        };
        format!("{who} {verb} {obj}.")
    }

    /// C `dog_eat` (dogmove.c:336): "That %s will cost you %ld %s.", the
    /// price with its `currency()`.
    pub fn pet_food_costs(obj: &str, price: i64, cur: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("That {obj} will cost you {price} {cur}."),
            Locale::Uk => format!("Це {obj} коштуватиме вам {price} {cur}."),
        }
    }

    /// C `dog_starve` (dogmove.c:353).
    pub fn mon_starves(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} starves."),
            Locale::Uk => format!("{who} помирає з голоду."),
        }
    }

    /// C `dog_starve` (dogmove.c:355): "sad", or "bummed".
    pub fn you_feel_sad_for_a_moment(halluc: bool, locale: Locale) -> &'static str {
        match (locale, halluc) {
            (Locale::En, false) => "You feel sad for a moment.",
            (Locale::En, true) => "You feel bummed for a moment.",
            (Locale::Uk, false) => "Ви на мить відчуваєте смуток.",
            (Locale::Uk, true) => "Вам на мить стає геть кепсько.",
        }
    }

    /// C `dog_hunger` (dogmove.c:381).
    pub fn mon_confused_from_hunger(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} is confused from hunger."),
            Locale::Uk => format!("{who} тямить погано від голоду."),
        }
    }

    /// C `dog_hunger` (dogmove.c:385): `pet` is `y_monnam`.
    pub fn you_feel_worried_about(pet: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You feel worried about {pet}."),
            Locale::Uk => format!("Ви непокоїтеся за {pet}."),
        }
    }

    /// C `dog_move` (dogmove.c:1307): "Your dog steps reluctantly onto a
    /// cursed dagger.". `verb` is `locomotion(ptr, "step")` (the third person
    /// in Ukrainian), `over` for one that flies or floats.
    pub fn pet_steps_reluctantly(
        mon: &MonsterView,
        verb: &str,
        over: bool,
        what: Option<&str>,
        locale: Locale,
    ) -> String {
        let who = noit_monnam_cap(mon, locale);
        match locale {
            Locale::En => {
                let onto = if over { "over" } else { "onto" };
                let what = what.unwrap_or("something");
                format!("{who} {} reluctantly {onto} {what}.", vtense(None, verb))
            }
            Locale::Uk => {
                let onto = if over { "над" } else { "на" };
                let what = what.unwrap_or("щось");
                format!("{who} неохоче {verb} {onto} {what}.")
            }
        }
    }

    /// The `def` of `locomotion(ptr, "step")` for [`Self::pet_steps_reluctantly`].
    pub fn step_verb(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "step",
            Locale::Uk => "ступає",
        }
    }
}
