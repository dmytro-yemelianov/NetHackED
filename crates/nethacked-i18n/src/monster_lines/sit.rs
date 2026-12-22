//! The lines of sitting: on a throne, on what lies there, in a trap (sit.c),
//! card F2.
// not modelled: hliquid, a hallucinating hero's liquid, for "water" and
// "lava" (M7)

use crate::grammar::vtense;
use crate::monnam::{mon_nam, monnam_cap, MonsterView, Sex};
use crate::{makeplural, Locale, Messages};

/// What a throne says and does, in lines without a name in them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThroneLine {
    /// `throne_sit_effect`.
    Shock,
    MassiveShock,
    MuchBetter,
    LuckChanging,
    VoiceEchoes,
    Curse,
    TerribleDrone,
    ImageForms,
    VisionClear,
    Threatened,
    Wrenching,
    Insight,
    Pretzel,
    Comfortable,
    OutOfPlace,
    /// `special_throne_effect`.
    Disintegrates,
    TerribleExperience,
    GreasyLiquid,
    Amused,
    Disoriented,
    VeryOutOfPlace,
    CallsForHelp,
    Unworthy,
    NotMeant,
    ChangeComing,
    CoveredInAcid,
    StartToWarp,
}

impl ThroneLine {
    pub fn text(self, locale: Locale) -> &'static str {
        let (en, uk) = self.common().unwrap_or_else(|| self.special());
        match locale {
            Locale::En => en,
            Locale::Uk => uk,
        }
    }

    /// `throne_sit_effect`.
    fn common(self) -> Option<(&'static str, &'static str)> {
        Some(match self {
            Self::Shock => (
                "An electric shock shoots through your body!",
                "Електричний розряд пронизує ваше тіло!",
            ),
            Self::MassiveShock => (
                "A massive electric shock shoots through your body!",
                "Потужний електричний розряд пронизує ваше тіло!",
            ),
            Self::MuchBetter => (
                "You feel much, much better!",
                "Ви почуваєтеся набагато, набагато краще!",
            ),
            Self::LuckChanging => (
                "You feel your luck is changing.",
                "Ви відчуваєте, що ваша удача змінюється.",
            ),
            Self::VoiceEchoes => ("A voice echoes:", "Лунає голос:"),
            Self::Curse => (
                "\"A curse upon thee for sitting upon this most holy throne!\"",
                "\"Прокляття на тебе за те, що ти сидиш на цьому найсвятішому троні!\"",
            ),
            Self::TerribleDrone => (
                "A terrible drone fills your head!",
                "Жахливе гудіння сповнює вашу голову!",
            ),
            Self::ImageForms => ("An image forms in your mind.", "У вашій уяві постає образ."),
            Self::VisionClear => ("Your vision becomes clear.", "Ваш зір стає ясним."),
            Self::Threatened => ("You feel threatened.", "Ви відчуваєте загрозу."),
            Self::Wrenching => (
                "You feel a wrenching sensation.",
                "Ви відчуваєте, як вас щось викручує.",
            ),
            Self::Insight => ("You are granted an insight!", "Вам даровано прозріння!"),
            Self::Pretzel => (
                "Your mind turns into a pretzel!",
                "Ваш розум скручується в крендель!",
            ),
            Self::Comfortable => ("You feel very comfortable here.", "Вам тут дуже затишно."),
            Self::OutOfPlace => (
                "You feel somehow out of place...",
                "Ви почуваєтеся тут якось не на своєму місці...",
            ),
            _ => return None,
        })
    }

    /// `special_throne_effect`.
    fn special(self) -> (&'static str, &'static str) {
        match self {
            Self::Disintegrates => (
                "The throne disintegrates, having spent its power.",
                "Трон розсипається, вичерпавши свою силу.",
            ),
            Self::TerribleExperience => (
                "Sitting on the throne was a terrible experience.",
                "Сидіти на троні виявилося жахливим досвідом.",
            ),
            Self::GreasyLiquid => (
                "A greasy liquid sprays all over you!",
                "Вас усіх оббризкує масна рідина!",
            ),
            Self::Amused => (
                "The throne somehow seems to be amused.",
                "Трон чомусь здається потішеним.",
            ),
            Self::Disoriented => (
                "You feel extremely disoriented for a moment.",
                "На мить ви цілковито втрачаєте орієнтацію.",
            ),
            Self::VeryOutOfPlace => (
                "You feel extremely out of place.",
                "Ви почуваєтеся тут геть не на своєму місці.",
            ),
            Self::CallsForHelp => (
                "The throne seeems to be calling for help!",
                "Здається, трон кличе на допомогу!",
            ),
            Self::Unworthy => ("You feel unworthy.", "Ви почуваєтеся негідними."),
            Self::NotMeant => (
                "This throne was not meant for those such as you!",
                "Цей трон не призначено для таких, як ви!",
            ),
            Self::ChangeComing => (
                "You feel a change coming over you.",
                "Ви відчуваєте, що змінюєтеся.",
            ),
            Self::CoveredInAcid => ("The throne is covered in acid!", "Трон укритий кислотою!"),
            _ => (
                "As you sit on the throne, your body and mind start to warp.",
                "Поки ви сидите на троні, ваші тіло й розум починають викривлятися.",
            ),
        }
    }
}

/// The lines of `dosit` and `lay_an_egg` without a name in them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SitLine {
    /// `dosit`: she cannot reach the floor.
    NoSeats,
    Tumble,
    OnAir,
    /// On what lies there.
    Hoard,
    MeagerHoard,
    Picnic,
    Squishy,
    Squelch,
    Uncomfortable,
    /// In a trap.
    OnSpike,
    InPit,
    InWeb,
    InLava,
    CantManeuver,
    Land,
    SitDown,
    /// On the terrain.
    NoCushions,
    MuddyBottom,
    InWater,
    RumpWet,
    UndersideWet,
    LavaWarm,
    LavaBurns,
    IceCold,
    /// `lay_an_egg`.
    MalesCant,
    MalePlatypus,
    NoEnergy,
    NotSplashTetra,
    SargassoSea,
    SpawnEgg,
    LayEgg,
}

impl SitLine {
    pub fn text(self, locale: Locale) -> &'static str {
        let (en, uk) = (self.trap()).unwrap_or_else(|| self.other());
        match locale {
            Locale::En => en,
            Locale::Uk => uk,
        }
    }

    /// Objects, traps and terrain.
    fn trap(self) -> Option<(&'static str, &'static str)> {
        Some(match self {
            Self::Hoard => (
                "You coil up around your hoard.",
                "Ви згортаєтеся довкола свого скарбу.",
            ),
            Self::MeagerHoard => (
                "You coil up around your meager hoard.",
                "Ви згортаєтеся довкола свого мізерного скарбу.",
            ),
            Self::Picnic => (
                "It's probably not a good time for a picnic...",
                "Мабуть, зараз не час для пікніка...",
            ),
            Self::Squishy => ("It's squishy...", "Воно м'яке й хлюпає..."),
            Self::Squelch => ("Squelch!", "Чвак!"),
            Self::Uncomfortable => (
                "It's not very comfortable...",
                "Сидіти тут не дуже зручно...",
            ),
            Self::OnSpike => ("You sit down on a spike.  Ouch!", "Ви сідаєте на шип.  Ой!"),
            Self::InPit => ("You sit down in the pit.", "Ви сідаєте в ямі."),
            Self::InWeb => (
                "You sit in the spider web and get entangled further!",
                "Ви сідаєте в павутині й заплутуєтеся ще більше!",
            ),
            Self::InLava => ("You sit in the lava!", "Ви сідаєте в лаву!"),
            Self::CantManeuver => (
                "You can't maneuver to sit!",
                "Ви не можете повернутися, щоб сісти!",
            ),
            Self::Land => ("You land.", "Ви приземляєтеся."),
            Self::SitDown => ("You sit down.", "Ви сідаєте."),
            _ => return None,
        })
    }

    /// Out of reach, on the terrain, and the eggs.
    fn other(self) -> (&'static str, &'static str) {
        match self {
            Self::NoSeats => ("There are no seats in here!", "Тут нема де сісти!"),
            Self::Tumble => ("You tumble in place.", "Ви перекидаєтеся на місці."),
            Self::OnAir => ("You are sitting on air.", "Ви сидите в повітрі."),
            Self::NoCushions => (
                "There are no cushions floating nearby.",
                "Поблизу не плаває жодної подушки.",
            ),
            Self::MuddyBottom => (
                "You sit down on the muddy bottom.",
                "Ви сідаєте на мулисте дно.",
            ),
            Self::InWater => ("You sit in the water.", "Ви сідаєте у воду."),
            Self::RumpWet => ("Your rump gets wet.", "Ваш зад мокріє."),
            Self::UndersideWet => ("Your underside gets wet.", "Ваш низ мокріє."),
            Self::LavaWarm => ("The lava feels warm.", "Лава здається теплою."),
            Self::LavaBurns => ("The lava burns you!", "Лава обпікає вас!"),
            Self::IceCold => ("The ice feels cold.", "Лід здається холодним."),
            Self::MalesCant => ("Males can't lay eggs!", "Самці не відкладають яєць!"),
            Self::MalePlatypus => (
                "You may think you are a platypus, but a male still can't lay eggs!",
                "Ви можете вважати себе качкодзьобом, але самець однаково не відкладає яєць!",
            ),
            Self::NoEnergy => (
                "You don't have enough energy to lay an egg.",
                "Вам бракує сил, щоб відкласти яйце.",
            ),
            Self::NotSplashTetra => (
                "A splash tetra you are not.",
                "Ви аж ніяк не бризкаюча тетра.",
            ),
            Self::SargassoSea => (
                "You yearn for the Sargasso Sea.",
                "Ви тужите за Саргасовим морем.",
            ),
            Self::SpawnEgg => ("You spawn an egg.", "Ви відкладаєте ікринку."),
            _ => ("You lay an egg.", "Ви відкладаєте яйце."),
        }
    }
}

impl Messages {
    /// Case 7 of `throne_sit_effect`; `female` is C's `flags.female`.
    pub fn audience_summoned(female: bool, locale: Locale) -> &'static str {
        match (locale, female) {
            (Locale::En, true) => "\"Thine audience hath been summoned, Dame!\"",
            (Locale::En, false) => "\"Thine audience hath been summoned, Sire!\"",
            (Locale::Uk, true) => "\"Твоїх підданих скликано, пані!\"",
            (Locale::Uk, false) => "\"Твоїх підданих скликано, пане!\"",
        }
    }

    /// Case 8 of `throne_sit_effect`.
    pub fn imperious_order(female: bool, locale: Locale) -> &'static str {
        match (locale, female) {
            (Locale::En, true) => "\"By thine Imperious order, Dame...\"",
            (Locale::En, false) => "\"By thine Imperious order, Sire...\"",
            (Locale::Uk, true) => "\"За твоїм владним наказом, пані...\"",
            (Locale::Uk, false) => "\"За твоїм владним наказом, пане...\"",
        }
    }

    /// Case 10 of `throne_sit_effect` for a blind hero: `eye` and `head` are
    /// `body_part(EYE)` and `body_part(HEAD)`, `eyes` how many she has.
    pub fn eyes_tingle(eyes: i32, eye: &str, head: &str, locale: Locale) -> String {
        match (locale, eyes) {
            (Locale::En, 0) => format!("You have a very strange feeling in your {head}."),
            (Locale::Uk, 0) => "Ви маєте дуже дивне відчуття в голові.".into(),
            (Locale::En, 1) => format!("Your {eye} {}...", vtense(Some(eye), "tingle")),
            (Locale::Uk, 1) => "Ваше око поколює...".into(),
            (Locale::En, _) => {
                let eyes = makeplural(eye);
                format!("Your {eyes} {}...", vtense(Some(&eyes), "tingle"))
            }
            (Locale::Uk, _) => "Ваші очі поколює...".into(),
        }
    }

    /// The end of `throne_sit_effect`; `seen` is `cansee(tx, ty)`.
    pub fn throne_vanishes(seen: bool, locale: Locale) -> &'static str {
        match (locale, seen) {
            (Locale::En, true) => "The throne vanishes in a puff of logic.",
            (Locale::En, false) => "The throne has vanished in a puff of logic.",
            (Locale::Uk, true) => "Трон зникає в хмарці логіки.",
            (Locale::Uk, false) => "Трон зник у хмарці логіки.",
        }
    }

    /// `dosit` of a rider.
    pub fn already_sitting(steed: &MonsterView, locale: Locale) -> String {
        let steed = mon_nam(steed, locale);
        match locale {
            Locale::En => format!("You are already sitting on {steed}."),
            Locale::Uk => format!("Ви вже сидите верхи: {steed}."),
        }
    }

    /// `dosit` of a held hero: `his` is `mhis` of a humanoid holder.
    pub fn no_lap(holder: &MonsterView, his: Option<Sex>, locale: Locale) -> String {
        let who = monnam_cap(holder, locale);
        match (locale, his) {
            (Locale::En, Some(his)) => format!("{who} won't offer {} lap.", his.his(locale)),
            (Locale::En, None) => format!("{who} has no lap."),
            (Locale::Uk, Some(_)) => format!("{who} не пустить вас на коліна."),
            (Locale::Uk, None) => format!("{who} не має колін."),
        }
    }

    /// `dosit` on an object; `coils` when she has no legs (`slithy`).
    pub fn sit_on_object(the_obj: &str, coils: bool, locale: Locale) -> String {
        match (locale, coils) {
            (Locale::En, true) => format!("You coil up around {the_obj}."),
            (Locale::En, false) => format!("You sit on {the_obj}."),
            (Locale::Uk, true) => format!("Ви згортаєтеся довкола: {the_obj}."),
            (Locale::Uk, false) => format!("Ви сідаєте на: {the_obj}."),
        }
    }

    /// `dosit` in a bear trap; `foot` is `body_part(FOOT)`.
    pub fn cant_sit_in_bear_trap(foot: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You can't sit down with your {foot} in the bear trap."),
            Locale::Uk => "Ви не можете сісти, поки ваша нога в капкані.".into(),
        }
    }

    /// C `select_off` (do_wear.c:2748).
    pub fn bear_trap_keeps_boots(foot: &str, locale: Locale) -> String {
        match locale {
            Locale::En => {
                format!("The bear trap prevents you from pulling your {foot} out.")
            }
            Locale::Uk => "Капкан не дає вам витягти ногу.".into(),
        }
    }

    /// C `select_off` (do_wear.c:2752): `what` is `surface()`.
    pub fn stuck_cannot_pull_out(what: &str, feet: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You are stuck in the {what}, and cannot pull your {feet} out."),
            Locale::Uk => "Ви загрузли й не можете витягти ноги.".into(),
        }
    }

    /// C `canwearobj` (do_wear.c:2125).
    pub fn foot_is_trapped(foot: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Your {foot} is trapped!"),
            Locale::Uk => "Ваша нога в капкані!".into(),
        }
    }

    /// C `canwearobj` (do_wear.c:2128): `what` is `surface()`.
    pub fn feet_are_stuck(feet: &str, what: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Your {feet} are stuck in the {what}!"),
            Locale::Uk => "Ваші ноги загрузли!".into(),
        }
    }

    /// C `canwearobj` (do_wear.c:2132).
    pub fn leg_on_buried_ball(leg: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Your {leg} is attached to the buried ball!"),
            Locale::Uk => "Ваша нога прикута до закопаної кулі!".into(),
        }
    }

    /// C `sit_message`: `what` is the terrain's name.
    // C: sit.c dosit
    pub fn sit_on_the(what: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You sit on the {what}."),
            Locale::Uk => format!("Ви сідаєте на {}.", seat_uk(what)),
        }
    }

    /// `dosit` with nothing to sit on; `what` is `surface()`.
    pub fn fun_sitting(what: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Having fun sitting on the {what}?"),
            Locale::Uk => format!("Весело сідати на {}?", seat_uk(what)),
        }
    }
}

/// The accusative of what the hero sits on.
fn seat_uk(what: &str) -> &'static str {
    match what {
        "sink" => "раковину",
        "altar" => "вівтар",
        "grave" | "headstone" => "могилу",
        "stairs" => "сходи",
        "ladder" => "драбину",
        "lava" => "лаву",
        "ice" => "лід",
        "drawbridge" | "bridge" => "міст",
        "opulent throne" => "розкішний трон",
        "fountain" => "фонтан",
        "doorway" => "поріг",
        "water" => "воду",
        "wall" => "стіну",
        "floor" => "підлогу",
        _ => "землю",
    }
}
