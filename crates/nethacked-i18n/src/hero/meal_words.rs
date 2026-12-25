//! What a meal says of a thing, a taste or a gift (C eat.c), beside the fixed
//! lines of `meal.rs`. Names come from the engine, in the nominative.
use crate::{capitalize_first, Messages};
use nethacked_types::Locale;

/// What a corpse gives (C `givit`), as the hero feels it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Conveyed {
    Fire,
    Sleep,
    Cold,
    Disintegration,
    Shock,
    /// She resisted poison already.
    Poison(bool),
    Teleport,
    TeleportControl,
    Telepathy,
    Acid,
    Stone,
}

/// How the hero finds the taste of a corpse (C `eatcorpse`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Taste {
    /// `yummy`; `true` in the form of a tiger.
    Yummy(bool),
    /// `palatable`: C's word, by its index.
    Palatable(usize),
    /// Neither.
    Terrible,
}

impl Messages {
    /// C `givit`.
    pub fn conveyed(what: Conveyed, hallu: bool, locale: Locale) -> &'static str {
        use Conveyed as C;
        match (locale, what, hallu) {
            (Locale::En, C::Fire, true) => "You be chillin'.",
            (Locale::En, C::Fire, false) => "You feel a momentary chill.",
            (Locale::En, C::Sleep, _) => "You feel wide awake.",
            (Locale::En, C::Cold, _) => "You feel full of hot air.",
            (Locale::En, C::Disintegration, true) => "You feel totally together, man.",
            (Locale::En, C::Disintegration, false) => "You feel very firm.",
            (Locale::En, C::Shock, true) => "You feel grounded in reality.",
            (Locale::En, C::Shock, false) => "Your health currently feels amplified!",
            (Locale::En, C::Poison(true), _) => "You feel especially healthy.",
            (Locale::En, C::Poison(false), _) => "You feel healthy.",
            (Locale::En, C::Teleport, true) => "You feel diffuse.",
            (Locale::En, C::Teleport, false) => "You feel very jumpy.",
            (Locale::En, C::TeleportControl, true) => "You feel centered in your personal space.",
            (Locale::En, C::TeleportControl, false) => "You feel in control of yourself.",
            (Locale::En, C::Telepathy, true) => "You feel in touch with the cosmos.",
            (Locale::En, C::Telepathy, false) => "You feel a strange mental acuity.",
            (Locale::En, C::Acid, true) => "You feel secure from flashbacks.",
            (Locale::En, C::Acid, false) => "You feel less concerned about being harmed by acid.",
            (Locale::En, C::Stone, true) => "You feel unusually limber.",
            (Locale::En, C::Stone, false) => "You feel less concerned about becoming petrified.",
            (Locale::Uk, C::Fire, true) => "Ви на чилі.",
            (Locale::Uk, C::Fire, false) => "На мить вас проймає холод.",
            (Locale::Uk, C::Sleep, _) => "Сну ні в одному оці.",
            (Locale::Uk, C::Cold, _) => "Вас розпирає гаряче повітря.",
            (Locale::Uk, C::Disintegration, true) => "Ви єдині з собою, чуваче.",
            (Locale::Uk, C::Disintegration, false) => "Ви почуваєтеся дуже міцно.",
            (Locale::Uk, C::Shock, true) => "Ви відчуваєте, що заземлені в реальності.",
            (Locale::Uk, C::Shock, false) => "Ви відчуваєте, як здоров'я підсилює струм!",
            (Locale::Uk, C::Poison(true), _) => "Ви почуваєтеся особливо здорово.",
            (Locale::Uk, C::Poison(false), _) => "Ви почуваєтеся здорово.",
            (Locale::Uk, C::Teleport, true) => "Ви відчуваєте, що розпливаєтеся.",
            (Locale::Uk, C::Teleport, false) => "Вам не сидиться на місці.",
            (Locale::Uk, C::TeleportControl, true) => {
                "Ви відчуваєте себе в центрі особистого простору."
            }
            (Locale::Uk, C::TeleportControl, false) => "Ви відчуваєте, що володієте собою.",
            (Locale::Uk, C::Telepathy, true) => "Ви відчуваєте зв'язок із космосом.",
            (Locale::Uk, C::Telepathy, false) => "Ви відчуваєте дивну гостроту розуму.",
            (Locale::Uk, C::Acid, true) => "Флешбеки вам більше не страшні.",
            (Locale::Uk, C::Acid, false) => "Вас менше непокоїть, що кислота вам зашкодить.",
            (Locale::Uk, C::Stone, true) => "Ви почуваєтеся надзвичайно гнучко.",
            (Locale::Uk, C::Stone, false) => "Вас менше непокоїть, що ви скам'янієте.",
        }
    }

    /// C `rottenfood`: `word` is `foodword`'s; a thing that cannot rot is awful.
    pub fn blecch(rotten: bool, word: &str, locale: Locale) -> String {
        match (locale, rotten) {
            (Locale::En, true) => format!("Blecch!  Rotten {word}!"),
            (Locale::En, false) => format!("Blecch!  Awful {word}!"),
            (Locale::Uk, true) => format!("Тьху!  Гнилля: {}!", foodword_uk(word)),
            (Locale::Uk, false) => format!("Тьху!  Гидота: {}!", foodword_uk(word)),
        }
    }

    /// C `rottenfood`: `head` is `body_part(LIGHT_HEADED)`.
    pub fn rather_light_headed(head: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You feel rather {head}."),
            Locale::Uk => "Вам трохи паморочиться.".into(),
        }
    }

    /// C `rottenfood`, passing out: a blind hero slaps against `surface`, or
    /// loses control of herself where there is none.
    pub fn world_spins(blind: bool, surface: Option<&str>, locale: Locale) -> String {
        match (locale, blind, surface) {
            (Locale::En, false, _) => "The world spins and goes dark.".into(),
            (Locale::En, true, None) => "The world spins and you lose control of yourself.".into(),
            (Locale::En, true, Some(at)) => {
                format!("The world spins and you slap against the {at}.")
            }
            (Locale::Uk, false, _) => "Світ обертається й темніє.".into(),
            (Locale::Uk, true, None) => "Світ обертається, і ви втрачаєте над собою владу.".into(),
            (Locale::Uk, true, Some("saddle")) => "Світ обертається, і ви падаєте на сідло.".into(),
            (Locale::Uk, true, Some(at)) => format!(
                "Світ обертається, і ви падаєте на {}.",
                crate::equipment::surface_onto_uk(at)
            ),
        }
    }

    /// C `eatcorpse`: "fungoid vegetation", "protoplasm" or "meat".
    pub fn was_tainted(what: &str, cannibal: bool, locale: Locale) -> String {
        match (locale, cannibal) {
            (Locale::En, true) => format!("Ulch - that {what} was tainted, you cannibal!"),
            (Locale::En, false) => format!("Ulch - that {what} was tainted!"),
            (Locale::Uk, _) => {
                let what = match what {
                    "fungoid vegetation" => "ця грибна рослинність була зіпсута",
                    "protoplasm" => "ця протоплазма була зіпсута",
                    _ => "це м'ясо було зіпсуте",
                };
                let you = if cannibal {
                    ", і це канібалізм"
                } else {
                    ""
                };
                format!("Бе, {what}{you}!")
            }
        }
    }

    /// C `eatcorpse`: "This newt corpse tastes okay."; `article` is "This ",
    /// "The " or empty before a proper name.
    pub fn corpse_taste(
        article: &str,
        corpse: &str,
        taste: Taste,
        hallu: bool,
        locale: Locale,
    ) -> String {
        const TASTES: [(&str, &str, &str); 5] = [
            ("tastes", "okay", "нічого собі"),
            ("is", "stringy", "жилаво"),
            ("is", "gamey", "відгонить дичиною"),
            ("is", "fatty", "жирно"),
            ("is", "tough", "жорстко"),
        ];
        let (verb, en, uk) = match (taste, hallu) {
            (Taste::Yummy(true), true) => ("is", "gr-r-reat", "чудово-о-о"),
            (Taste::Yummy(false), true) => ("is", "gnarly", "відпадно"),
            (Taste::Palatable(_), true) => ("is", "copacetic", "усе пучком"),
            (Taste::Terrible, true) => ("is", "grody", "гидота"),
            (Taste::Yummy(_), false) => ("tastes", "delicious", "смачно"),
            (Taste::Palatable(i), false) => TASTES[i],
            (Taste::Terrible, false) => ("tastes", "terrible", "жахливо"),
        };
        let end = if matches!(taste, Taste::Palatable(_)) {
            '.'
        } else {
            '!'
        };
        match locale {
            Locale::En => format!("{article}{corpse} {verb} {en}{end}"),
            Locale::Uk => format!("{}: {uk}{end}", capitalize_first(corpse)),
        }
    }

    /// C `cprefx` of a dog or a cat: `pet` is the species' name.
    pub fn eating_was_bad_idea(pet: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You feel that eating the {pet} was a bad idea."),
            Locale::Uk => format!(
                "Ви відчуваєте, що їсти це було поганою ідеєю: {}.",
                crate::t_monster(pet, locale)
            ),
        }
    }

    /// C `choke`: `word` is `foodword`'s.
    pub fn choke_over(word: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You choke over your {word}."),
            Locale::Uk => format!("Ви давитеся: {}.", foodword_uk(word)),
        }
    }

    /// C `done_eating` of a fire elemental, which consumes.
    pub fn finish_consuming(food: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You finish consuming {food}."),
            Locale::Uk => format!("Ви дожираєте: {food}."),
        }
    }

    /// C `fprefx` of the hero's own fruit.
    pub fn yummy_fruit(fruit: &str, hallu: bool, locale: Locale) -> String {
        match (locale, hallu) {
            (Locale::En, true) => format!("My, this is a primo {fruit}!"),
            (Locale::En, false) => format!("My, this is a yummy {fruit}!"),
            (Locale::Uk, true) => format!("Ого, вищий клас: {fruit}!"),
            (Locale::Uk, false) => format!("Ох, яка смакота: {fruit}!"),
        }
    }

    /// C `doeat_nonfood`: `this` before a name that is no proper one.
    pub fn is_delicious(this: bool, food: &str, locale: Locale) -> String {
        match (locale, this) {
            (Locale::En, true) => format!("This {food} is delicious!"),
            (Locale::En, false) => format!("{food} is delicious!"),
            (Locale::Uk, _) => {
                format!("{}: смакота!", capitalize_first(foodword_uk(food)))
            }
        }
    }

    /// C `accessory_has_effect`.
    pub fn magic_spreads(ring: bool, locale: Locale) -> &'static str {
        match (locale, ring) {
            (Locale::En, true) => "Magic spreads through your body as you digest the ring.",
            (Locale::En, false) => "Magic spreads through your body as you digest the amulet.",
            (Locale::Uk, true) => "Ви перетравлюєте перстень, і тілом розходиться магія.",
            (Locale::Uk, false) => "Ви перетравлюєте амулет, і тілом розходиться магія.",
        }
    }

    /// C `doeat` once detected food was judged: `nose` is `body_part(NOSE)`.
    pub fn nose_stops_tingling(nose: &str, locale: Locale) -> String {
        match locale {
            Locale::En => {
                format!("Your {nose} stops tingling and your sense of smell returns to normal.")
            }
            Locale::Uk => "Вам більше не лоскоче в носі, і нюх повертається до норми.".into(),
        }
    }

    /// C `doeat` of a rust monster's rustproof meal.
    pub fn was_rustproofed(item: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Ulch - that {item} was rustproofed!"),
            Locale::Uk => format!("Бе, це захищено від іржі: {item}!"),
        }
    }

    /// C `doeat`: spat out, onto `surface` unless it sticks to her. `the_item`
    /// is `the(xname(otmp))`.
    pub fn spit_out(the_item: &str, surface: Option<&str>, locale: Locale) -> String {
        match (locale, surface) {
            (Locale::En, None) => format!("You spit out {the_item}."),
            (Locale::En, Some(at)) => format!("You spit {the_item} out onto the {at}."),
            (Locale::Uk, None) => format!("Ви випльовуєте: {the_item}."),
            (Locale::Uk, Some(at)) => format!(
                "Ви випльовуєте на {}: {the_item}.",
                crate::equipment::surface_onto_uk(at)
            ),
        }
    }

    /// C `floorfood` of a bear trap she has no room for.
    pub fn only_disarm_bear_trap(held: bool, locale: Locale) -> &'static str {
        match (locale, held) {
            (Locale::En, true) => "You only manage to free yourself from the bear trap.",
            (Locale::En, false) => "You only manage to disarm the bear trap.",
            (Locale::Uk, true) => "Вам вдається тільки звільнитися з ведмежого капкана.",
            (Locale::Uk, false) => "Вам вдається тільки знешкодити ведмежий капкан.",
        }
    }

    /// C `floorfood` of iron bars that cannot be eaten, or not now.
    pub fn bars_uneaten(nodig: bool, locale: Locale) -> &'static str {
        match (locale, nodig) {
            (Locale::En, true) => "There are iron bars here but you cannot eat them.",
            (Locale::En, false) => "There are iron bars here but you are too full to eat them.",
            (Locale::Uk, true) => "Тут залізні ґрати, але ви не можете їх з'їсти.",
            (Locale::Uk, false) => "Тут залізні ґрати, але ви надто ситі, щоб їх їсти.",
        }
    }

    /// C `nh_timeout`: a timed invisibility ends.
    pub fn invisible_no_more(see_invisible: bool, locale: Locale) -> &'static str {
        match (locale, see_invisible) {
            (Locale::En, false) => "You are no longer invisible.",
            (Locale::En, true) => "You can no longer see through yourself.",
            (Locale::Uk, false) => "Ви більше не невидимі.",
            (Locale::Uk, true) => "Ви більше не бачите крізь себе.",
        }
    }

    /// C `floorfood`: no corpse, or one that cannot be tinned.
    pub fn cant_tin_that(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You can't tin that!",
            Locale::Uk => "Це не можна законсервувати!",
        }
    }
}

/// C `foodword` in Ukrainian, nominative; another name stays as it is.
fn foodword_uk(word: &str) -> &str {
    match word {
        "meal" => "страва",
        "liquid" => "рідина",
        "wax" => "віск",
        "food" => "їжа",
        "meat" => "м'ясо",
        "paper" => "папір",
        "cloth" => "тканина",
        "leather" => "шкіра",
        "wood" => "деревина",
        "bone" => "кістка",
        "scale" => "луска",
        "metal" => "метал",
        "silver" => "срібло",
        "gold" => "золото",
        "platinum" => "платина",
        "mithril" => "міфрил",
        "plastic" => "пластик",
        "glass" => "скло",
        "rich food" => "вишукана їжа",
        "stone" => "камінь",
        other => other,
    }
}
