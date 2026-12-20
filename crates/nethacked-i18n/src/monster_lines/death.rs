//! The lines of a monster's death, its saved life, its growth and its change
//! of shape (C mon.c, makemon.c, worn.c).

use nethacked_types::Locale;

use crate::grammar::{an, s_suffix};
use crate::monnam::{
    mon_nam, monnam_cap, noit_mon_nam, noname_monnam, x_monnam, y_monnam_cap, Article, MonsterView,
    Sex, AUGMENT_IT, SUPPRESS_INVISIBLE, SUPPRESS_IT, SUPPRESS_NAME, SUPPRESS_SADDLE,
};
use crate::{capitalize_first, Messages, Sense};

/// What a pet golem's death did to it (C `monkilled`, mon.c:3410).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GolemEnd {
    /// It burned up.
    Roast,
    /// It rusted away.
    Rust,
    /// It rotted away.
    Rot,
}

impl Messages {
    /// C `corpse_chance` (mon.c:3194): a lich or Vlad leaves no corpse.
    pub fn body_crumbles(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{} body crumbles into dust.", s_suffix(&who)),
            Locale::Uk => format!("Тіло, яким був {who}, розсипається на порох."),
        }
    }

    /// C `lifesaved_monster` (mon.c:2850): "But wait...".
    pub fn but_wait(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "But wait...",
            Locale::Uk => "Але зачекайте...",
        }
    }

    /// C `lifesaved_monster` (mon.c:2851): "The orc's medallion begins to glow!"
    pub fn mon_medallion_glows(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{} medallion begins to glow!", s_suffix(&who)),
            Locale::Uk => format!("Медальйон, що його носить {who}, починає світитися!"),
        }
    }

    /// C `lifesaved_monster` (mon.c:2857, 2859): "The gas spore
    /// reconstitutes!", "The orc looks much better!"
    pub fn mon_lifesaved(mon: &MonsterView, explodes: bool, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match (locale, explodes) {
            (Locale::En, true) => format!("{who} reconstitutes!"),
            (Locale::En, false) => format!("{who} looks much better!"),
            (Locale::Uk, true) => format!("{who} відновлюється!"),
            (Locale::Uk, false) => format!("{who} має значно кращий вигляд!"),
        }
    }

    /// C `lifesaved_monster` (mon.c:2861): "The medallion crumbles to dust!"
    pub fn medallion_crumbles(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "The medallion crumbles to dust!",
            Locale::Uk => "Медальйон розсипається на порох!",
        }
    }

    /// C `lifesaved_monster` (mon.c:2879).
    pub fn mon_still_genocided(mon: &MonsterView, locale: Locale) -> String {
        let who = mon_nam(mon, locale);
        match locale {
            Locale::En => format!("Unfortunately, {who} is still genocided..."),
            Locale::Uk => format!("На жаль, {who} усе ще під геноцидом..."),
        }
    }

    /// C `xkilled` (mon.c:3559): an unseen monster was saved.
    pub fn maybe_not(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Maybe not...",
            Locale::Uk => "Можливо, й ні...",
        }
    }

    /// C `xkilled` (mon.c:3660).
    pub fn you_murderer(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You murderer!",
            Locale::Uk => "Ви вбивця!",
        }
    }

    /// C `xkilled` (mon.c:3668): a unicorn of the hero's own alignment.
    pub fn you_feel_guilty(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You feel guilty...",
            Locale::Uk => "Ви почуваєтеся винними...",
        }
    }

    /// C `xkilled` (mon.c:3695): a guardian killed by a hallucinating hero.
    pub fn whoopsie_daisy(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Whoopsie-daisy!",
            Locale::Uk => "Ой-йой!",
        }
    }

    /// C `xkilled` (mon.c:3711): a pet killed by a hallucinating hero.
    /// `dreams` is C `Unaware`, the dream form of `You_hear`.
    pub fn studio_audience(dreams: bool, locale: Locale) -> String {
        let you = Messages::you_sense(Sense::Hear, dreams, false, locale);
        match locale {
            Locale::En => format!("{you} the studio audience applaud!"),
            Locale::Uk => format!("{you} оплески глядачів у студії!"),
        }
    }

    /// C `monkilled` (mon.c:3386): "The newt is killed!", "The straw golem
    /// is destroyed by the fire!"; `fltxt` is what killed it, "" for none.
    pub fn is_killed_by(destroy: bool, who: &MonsterView, fltxt: &str, locale: Locale) -> String {
        let line = Messages::is_killed(destroy, &mon_nam(who, locale), locale);
        if fltxt.is_empty() {
            return line;
        }
        let line = line.trim_end_matches('!');
        match locale {
            Locale::En => format!("{line} by the {fltxt}!"),
            Locale::Uk => format!("{line} від: {fltxt}!"),
        }
    }

    /// C `monkilled` (mon.c:3415): "May the paper golem roast in peace."
    pub fn rest_in_peace(mon: &MonsterView, end: GolemEnd, locale: Locale) -> String {
        let who = noit_mon_nam(mon, locale);
        match locale {
            Locale::En => {
                let rxt = match end {
                    GolemEnd::Roast => "roast",
                    GolemEnd::Rust => "rust",
                    GolemEnd::Rot => "rot",
                };
                format!("May {who} {rxt} in peace.")
            }
            Locale::Uk => {
                let rxt = match end {
                    GolemEnd::Roast => "згоріти",
                    GolemEnd::Rust => "заіржавіти",
                    GolemEnd::Rot => "зотліти",
                };
                format!("Хай {who} спочиває, встигнувши {rxt}.")
            }
        }
    }
}

/// How a monster that grows up is said to change (C `grow_up`,
/// makemon.c:2140).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Growth {
    /// A female becomes a male form: "changes into a male gnome lord".
    ChangesIntoMale,
    /// A male becomes a female form.
    ChangesIntoFemale,
    /// A humanoid: "becomes".
    Becomes,
    /// Any other: "grows up into".
    GrowsUpInto,
}

/// What happens to a monster's armor when it changes shape (C
/// `mon_break_armor`, worn.c:1177). `cloak` is the cloak's simple name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Burst {
    /// "%s breaks out of %s armor!"
    BreaksArmor,
    /// "%s %s falls off!": an artifact cloak.
    CloakFallsOff(String),
    /// "%s %s tears apart!"
    CloakTears(String),
    /// "%s shirt rips to shreds!"
    ShirtRips,
    /// "%s armor falls around %s!"
    ArmorFallsAround,
    /// "%s %s falls, unsupported!": a whirly one's cloak.
    CloakFallsUnsupported(String),
    /// "%s shrinks out of %s %s!"
    ShrinksOutOf(String),
    /// "%s seeps right through %s shirt!"
    SeepsThroughShirt,
    /// "%s becomes much too small for %s shirt!"
    TooSmallForShirt,
    /// "%s drops %s gloves%s!", with its weapon or not.
    DropsGloves(bool),
    /// "%s can no longer hold %s shield!"
    DropsShield,
    /// "%s helmet falls to the %s!", with the surface.
    HelmetFalls(String),
    /// "%s boots fall away!"
    BootsFallAway,
    /// "%s boots %s off %s feet!": they slide off a very small one.
    BootsOff(bool),
    /// "%s saddle falls off."
    SaddleFalls,
}

/// What the hero hears of armor that bursts out of her sight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BurstSound {
    /// "a cracking sound."
    Cracking,
    /// "a ripping sound."
    Ripping,
    /// "a thud."
    Thud,
    /// "a clank."
    Clank,
}

/// A door under a vampire that rises (C `vamprises`, mon.c:2950).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DoorSmash {
    /// She does not see the door: "You hear ...".
    Heard,
    /// She sees the door but not the vampire: "You see ...".
    Seen,
    /// "The door is smashed".
    Told,
}

impl Messages {
    /// C `grow_up` (makemon.c:2147): "Your kitten grows up into a housecat.";
    /// `name` is the new species' name by the new sex.
    pub fn grows_up(mon: &MonsterView, how: Growth, name: &str, locale: Locale) -> String {
        let who = y_monnam_cap(mon, locale);
        match locale {
            Locale::En => {
                let (verb, sex) = match how {
                    Growth::ChangesIntoMale => ("changes into", "male "),
                    Growth::ChangesIntoFemale => ("changes into", "female "),
                    Growth::Becomes => ("becomes", ""),
                    Growth::GrowsUpInto => ("grows up into", ""),
                };
                format!("{who} {verb} {}.", an(&format!("{sex}{name}")))
            }
            Locale::Uk => {
                let verb = match how {
                    Growth::ChangesIntoMale | Growth::ChangesIntoFemale => "перетворюється на",
                    Growth::Becomes => "стає",
                    Growth::GrowsUpInto => "виростає в",
                };
                format!("{who} {verb}: {name}.")
            }
        }
    }

    /// C `grow_up` (makemon.c:2127): the bigger species is genocided. `he` is
    /// C's `mhe(mtmp)`.
    pub fn grows_up_and_dies(
        mon: &MonsterView,
        name: &str,
        he: Sex,
        expires: bool,
        locale: Locale,
    ) -> String {
        let who = mon_nam(mon, locale);
        match locale {
            Locale::En => {
                let he = he.he(locale);
                let dies = if expires { "expires" } else { "dies" };
                format!("As {who} grows up into {}, {he} {dies}!", an(name))
            }
            Locale::Uk => format!("Виростаючи в {name}, {who} гине!"),
        }
    }

    /// C `newcham`'s old name (mon.c:5309): "Your kitten", "The newt",
    /// never with its saddle.
    pub fn newcham_oldname(mon: &MonsterView, locale: Locale) -> String {
        let article = if mon.tame {
            Article::Your
        } else {
            Article::The
        };
        capitalize_first(&x_monnam(
            mon,
            article,
            None,
            SUPPRESS_SADDLE,
            false,
            locale,
        ))
    }

    /// C `newcham` (mon.c:5464): "The chameleon disappears!"
    pub fn mon_disappears(oldname: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{oldname} disappears!"),
            Locale::Uk => format!("{oldname} зникає!"),
        }
    }

    /// C `newcham` (mon.c:5470): "A jackal appears!"
    pub fn mon_appears(mon: &MonsterView, locale: Locale) -> String {
        let article = if mon.tame { Article::Your } else { Article::A };
        let who = capitalize_first(&x_monnam(mon, article, None, 0, false, locale));
        match locale {
            Locale::En => format!("{who} appears!"),
            Locale::Uk => format!("{who} з'являється!"),
        }
    }

    /// C `newcham` (mon.c:5472): "The chameleon turns into a jackal!"
    pub fn mon_turns_into(oldname: &str, mon: &MonsterView, locale: Locale) -> String {
        let new = noname_monnam(mon, Article::A, locale);
        match locale {
            Locale::En => format!("{oldname} turns into {new}!"),
            Locale::Uk => format!("{oldname} перетворюється: {new}!"),
        }
    }

    /// C `vamprises` (mon.c:2941): "The seemingly dead vampire bat suddenly
    /// transforms and rises as a vampire!". `old` is the shape it died in,
    /// `new` the one it rises as; `spec_mon` drops "seemingly dead",
    /// `spec_death` says "reconstitutes", `unaware` is a dream.
    pub fn vampire_rises(
        old: &MonsterView,
        new: &MonsterView,
        (spec_mon, spec_death, unaware): (bool, bool, bool),
        locale: Locale,
    ) -> String {
        let adj = (!spec_mon).then_some("seemingly dead");
        let suppress = SUPPRESS_INVISIBLE | AUGMENT_IT;
        let was = x_monnam(old, Article::The, adj, suppress, false, locale);
        let suppress = SUPPRESS_NAME | SUPPRESS_IT | SUPPRESS_INVISIBLE;
        let now = x_monnam(new, Article::A, None, suppress, false, locale);
        match locale {
            Locale::En => {
                let dream = if unaware { "you dream that " } else { "" };
                let suddenly = if unaware { "" } else { "suddenly " };
                let how = if spec_death {
                    "reconstitutes"
                } else {
                    "transforms"
                };
                let action = format!("{dream}{was} {suddenly}{how} and rises as");
                format!("{} {now}!", capitalize_first(&action))
            }
            Locale::Uk => {
                let how = if spec_death {
                    "відновлюється"
                } else {
                    "перетворюється"
                };
                capitalize_first(&format!("{was} {how} й постає як {now}!"))
            }
        }
    }

    /// C `vamprises` (mon.c:2959-2964): the door a risen vampire breaks.
    /// `you` opens a heard or a seen door: [`Messages::you_sense`].
    pub fn door_smashed(you: &str, how: DoorSmash, trapped: bool, locale: Locale) -> String {
        match (locale, how, trapped) {
            (Locale::En, DoorSmash::Heard, true) => format!("{you} an explosion."),
            (Locale::En, DoorSmash::Heard, false) => format!("{you} a door being smashed."),
            (Locale::En, DoorSmash::Seen, true) => format!("{you} a door exploding."),
            (Locale::En, DoorSmash::Seen, false) => format!("{you} a door being smashed."),
            (Locale::En, DoorSmash::Told, true) => "The door is smashed and it explodes!".into(),
            (Locale::En, DoorSmash::Told, false) => "The door is smashed.".into(),
            (Locale::Uk, DoorSmash::Heard, true) => format!("{you} вибух."),
            (Locale::Uk, DoorSmash::Heard, false) => format!("{you}, як вибивають двері."),
            (Locale::Uk, DoorSmash::Seen, true) => format!("{you}, як вибухають двері."),
            (Locale::Uk, DoorSmash::Seen, false) => format!("{you}, як вибивають двері."),
            (Locale::Uk, DoorSmash::Told, true) => "Двері вибито, і вони вибухають!".into(),
            (Locale::Uk, DoorSmash::Told, false) => "Двері вибито.".into(),
        }
    }

    /// C `vamprises` (mon.c:2980): "The vampire is destroyed!"
    pub fn mon_is_destroyed(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} is destroyed!"),
            Locale::Uk => format!("{who} знищено!"),
        }
    }

    /// C `mon_break_armor` (worn.c:1196-1317): what the hero sees of armor
    /// that no longer fits; `his` and `him` are C's `mhis` and `mhim`.
    pub fn armor_bursts(
        mon: &MonsterView,
        what: &Burst,
        (his, him): (Sex, Sex),
        locale: Locale,
    ) -> String {
        let who = monnam_cap(mon, locale);
        let whose = s_suffix(&who);
        let (his, him) = (his.his(locale), him.him(locale));
        match locale {
            Locale::En => match what {
                Burst::BreaksArmor => format!("{who} breaks out of {his} armor!"),
                Burst::CloakFallsOff(c) => format!("{whose} {c} falls off!"),
                Burst::CloakTears(c) => format!("{whose} {c} tears apart!"),
                Burst::ShirtRips => format!("{whose} shirt rips to shreds!"),
                Burst::ArmorFallsAround => format!("{whose} armor falls around {him}!"),
                Burst::CloakFallsUnsupported(c) => format!("{whose} {c} falls, unsupported!"),
                Burst::ShrinksOutOf(c) => format!("{who} shrinks out of {his} {c}!"),
                Burst::SeepsThroughShirt => format!("{who} seeps right through {his} shirt!"),
                Burst::TooSmallForShirt => format!("{who} becomes much too small for {his} shirt!"),
                Burst::DropsGloves(w) => {
                    let wep = if *w { " and weapon" } else { "" };
                    format!("{who} drops {his} gloves{wep}!")
                }
                Burst::DropsShield => format!("{who} can no longer hold {his} shield!"),
                Burst::HelmetFalls(s) => format!("{whose} helmet falls to the {s}!"),
                Burst::BootsFallAway => format!("{whose} boots fall away!"),
                Burst::BootsOff(slide) => {
                    let how = if *slide { "slide" } else { "are pushed" };
                    format!("{whose} boots {how} off {his} feet!")
                }
                Burst::SaddleFalls => format!("{whose} saddle falls off."),
            },
            Locale::Uk => match what {
                Burst::BreaksArmor => format!("{who} розриває свій обладунок!"),
                Burst::CloakFallsOff(c) | Burst::CloakFallsUnsupported(c) => {
                    format!("{who} втрачає: {c}!")
                }
                Burst::CloakTears(c) => format!("{who} розриває: {c}!"),
                Burst::ShirtRips => format!("Сорочка, яку носить {who}, рветься на клапті!"),
                Burst::ArmorFallsAround => format!("Обладунок спадає з істоти: {who}!"),
                Burst::ShrinksOutOf(c) => format!("{who} вислизає з: {c}!"),
                Burst::SeepsThroughShirt => format!("{who} просочується крізь свою сорочку!"),
                Burst::TooSmallForShirt => format!("{who} стає замалим для своєї сорочки!"),
                Burst::DropsGloves(w) => {
                    let wep = if *w { " і зброю" } else { "" };
                    format!("{who} впускає рукавиці{wep}!")
                }
                Burst::DropsShield => format!("{who} більше не може тримати щит!"),
                Burst::HelmetFalls(s) => format!("Шолом, який носить {who}, падає на {s}!"),
                Burst::BootsFallAway | Burst::BootsOff(_) => format!("{who} втрачає чоботи!"),
                Burst::SaddleFalls => format!("Сідло, яке носить {who}, спадає."),
            },
        }
    }

    /// C `mon_break_armor`'s `You_hear`: armor that bursts out of her sight;
    /// `you` is [`Messages::you_sense`].
    pub fn burst_heard(you: &str, sound: BurstSound, locale: Locale) -> String {
        match (locale, sound) {
            (Locale::En, BurstSound::Cracking) => format!("{you} a cracking sound."),
            (Locale::En, BurstSound::Ripping) => format!("{you} a ripping sound."),
            (Locale::En, BurstSound::Thud) => format!("{you} a thud."),
            (Locale::En, BurstSound::Clank) => format!("{you} a clank."),
            (Locale::Uk, BurstSound::Cracking) => format!("{you} тріск."),
            (Locale::Uk, BurstSound::Ripping) => format!("{you}, як щось рветься."),
            (Locale::Uk, BurstSound::Thud) => format!("{you} глухий удар."),
            (Locale::Uk, BurstSound::Clank) => format!("{you} брязкіт."),
        }
    }
}
