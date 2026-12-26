//! The lines of `#monster` (C cmd.c `domonability`, polyself.c, insight.c
//! `youhiding`).
use crate::equipment::surface_uk;
use crate::grammar::{an, s_suffix};
use crate::monnam::{l_monnam, mon_nam, monnam_cap, y_monnam, MonsterView};
use crate::monster_lines::WaterPlace;
use crate::{t_monster, Messages};
use nethacked_types::{DamageType, Locale};

/// A line of a power that names nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerLine {
    HideOrWeb,
    NoFountainHere,
    YouShriek,
    SoundInRock,
    PurelyReflexive,
    NoAbility,
    CantBreathe,
    NoEnergyToBreathe,
    NotChained,
    TrapHoldsSpinner,
    PitCovered,
    BoardMuffled,
    WebbingVanishes,
    WebThicker,
    WebOverTrapDoor,
    WebOverHole,
    TriggerJammed,
    TriggeredTrap,
    SpinAWeb,
    NoEnergyToCall,
    CallBrethren,
    NoneArrive,
    NothingToSee,
    CantGazeHallu,
    NoEnergyToGaze,
    GazeAtNothing,
    FountainNotDeep,
    NothingToHideUnder,
    NowhereAbove,
    NowhereBeneath,
    NoEnergyToConcentrate,
    Concentrate,
    PsychicWave,
}

impl PowerLine {
    /// The line in `locale`.
    pub const fn text(self, locale: Locale) -> &'static str {
        let (en, uk) = self.lines();
        match locale {
            Locale::En => en,
            Locale::Uk => uk,
        }
    }

    #[rustfmt::skip]
    const fn lines(self) -> (&'static str, &'static str) {
        match self {
            Self::HideOrWeb => ("Hide [h] or spin a web [s]?", "Сховатися [h] чи сплести павутину [s]?"),
            Self::NoFountainHere => ("There is no fountain here.", "Тут немає фонтана."),
            Self::YouShriek => ("You shriek.", "Ви верещите."),
            Self::SoundInRock => ("Unfortunately sound does not carry well through rock.", "На жаль, крізь камінь звук розходиться погано."),
            Self::PurelyReflexive => ("Any special ability you may have is purely reflexive.", "Якщо ви й маєте особливу здатність, вона діє лише сама собою."),
            Self::NoAbility => ("You don't have a special ability in your normal form!", "У своїй звичайній подобі ви не маєте особливих здатностей!"),
            Self::CantBreathe => ("You can't breathe.  Sorry.", "Ви не можете дихати.  Шкода."),
            Self::NoEnergyToBreathe => ("You don't have enough energy to breathe!", "Вам бракує енергії, щоб дихнути!"),
            Self::NotChained => ("You are not chained to anything!", "Ви ні до чого не прикуті!"),
            Self::TrapHoldsSpinner => ("You cannot spin webs while stuck in a trap.", "Ви не можете плести павутину, поки сидите в пастці."),
            Self::PitCovered => ("You spin a web, covering up the pit.", "Ви плетете павутину й затягуєте нею яму."),
            Self::BoardMuffled => ("The squeaky board is muffled.", "Скрипуча дошка замовкає."),
            Self::WebbingVanishes => ("Your webbing vanishes!", "Ваше павутиння зникає!"),
            Self::WebThicker => ("You make the web thicker.", "Ви робите павутину густішою."),
            Self::WebOverTrapDoor => ("You web over the trap door.", "Ви затягуєте люк павутиною."),
            Self::WebOverHole => ("You web over the hole.", "Ви затягуєте діру павутиною."),
            Self::TriggerJammed => ("You spin a web, jamming the trigger.", "Ви плетете павутину, і вона заклинює спуск."),
            Self::TriggeredTrap => ("You have triggered a trap!", "Ви привели в дію пастку!"),
            Self::SpinAWeb => ("You spin a web.", "Ви плетете павутину."),
            Self::NoEnergyToCall => ("You lack the energy to send forth a call for help!", "Вам бракує енергії, щоб покликати на допомогу!"),
            Self::CallBrethren => ("You call upon your brethren for help!", "Ви кличете побратимів на допомогу!"),
            Self::NoneArrive => ("But none arrive.", "Але ніхто не приходить."),
            Self::NothingToSee => ("You can't see anything to gaze at.", "Ви не бачите, на що дивитися."),
            Self::CantGazeHallu => ("You can't gaze at anything you can see.", "Ви не можете вдивитися в те, що бачите."),
            Self::NoEnergyToGaze => ("You lack the energy to use your special gaze!", "Вам бракує енергії для свого особливого погляду!"),
            Self::GazeAtNothing => ("You gaze at no place in particular.", "Ви дивитеся в нікуди."),
            Self::FountainNotDeep => ("The fountain is not deep enough to hide in.", "Фонтан замілкий, щоб у ньому сховатися."),
            Self::NothingToHideUnder => ("There is nothing to hide under here.", "Тут немає під чим сховатися."),
            Self::NowhereAbove => ("There is nowhere to hide above you.", "Над вами немає де сховатися."),
            Self::NowhereBeneath => ("There is nowhere to hide beneath you.", "Під вами немає де сховатися."),
            Self::NoEnergyToConcentrate => ("You concentrate but lack the energy to maintain doing so.", "Ви зосереджуєтеся, але вам бракує на це енергії."),
            Self::Concentrate => ("You concentrate.", "Ви зосереджуєтеся."),
            Self::PsychicWave => ("A wave of psychic energy pours out.", "Від вас розходиться хвиля психічної енергії."),
        }
    }
}

/// What `dogaze` says of the monster she looks at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GazeLine {
    SeemsNotToNotice,
    CantSeeWhere,
    AvoidGazing,
    Confuses,
    MoreConfused,
    Fiery,
    DoesntBurn,
    Stiffen,
    BadIdea,
}

/// How the hero hides (C `youhiding`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hiding {
    /// An object, by its simple name.
    Mimicking(String),
    MimickingSomething,
    MimickingSomeone,
    InWater(WaterPlace),
    Underneath(String),
    OnCeiling(&'static str),
    InPit {
        spiked: bool,
    },
    OnSurface(&'static str),
    Plainly,
}

impl Hiding {
    fn en(&self) -> String {
        match self {
            Self::Mimicking(what) => format!("mimicking {}", an(what)),
            Self::MimickingSomething => "mimicking something".into(),
            Self::MimickingSomeone => "mimicking someone".into(),
            Self::InWater(place) => format!("hiding in the {}", place.en()),
            Self::Underneath(what) => format!("hiding underneath {what}"),
            Self::OnCeiling(what) | Self::OnSurface(what) => format!("hiding on the {what}"),
            Self::InPit { spiked: true } => "hiding in a spiked pit".into(),
            Self::InPit { spiked: false } => "hiding in a pit".into(),
            Self::Plainly => "hiding".into(),
        }
    }

    fn uk(&self) -> String {
        match self {
            Self::Mimicking(what) => format!("вдаєте предмет: {what}"),
            Self::MimickingSomething => "вдаєте щось інше".into(),
            Self::MimickingSomeone => "вдаєте когось іншого".into(),
            Self::InWater(_) => "ховаєтеся у воді".into(),
            Self::Underneath(what) => format!("ховаєтеся під предметом: {what}"),
            Self::OnCeiling(_) => "ховаєтеся вгорі".into(),
            Self::OnSurface(what) => format!("ховаєтеся на {}", surface_uk(what)),
            Self::InPit { spiked: true } => "ховаєтеся в ямі з шипами".into(),
            Self::InPit { spiked: false } => "ховаєтеся в ямі".into(),
            Self::Plainly => "ховаєтеся".into(),
        }
    }
}

/// Why a hero who is held cannot hide (C `dohide`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CantHide {
    Trapped,
    Swallowed,
    Engulfed,
    BeingHeld,
    HoldingSomeone,
    HoldingCreature,
}

impl Messages {
    /// C `dogaze`: the line about `mon`.
    pub fn gaze_line(line: GazeLine, mon: &MonsterView, locale: Locale) -> String {
        let (who, whom) = (monnam_cap(mon, locale), mon_nam(mon, locale));
        let uk = locale == Locale::Uk;
        match line {
            GazeLine::SeemsNotToNotice if uk => format!("{who} наче не помічає вашого погляду."),
            GazeLine::SeemsNotToNotice => format!("{who} seems not to notice your gaze."),
            GazeLine::CantSeeWhere if uk => format!("Ви не бачите, куди дивитися: {whom}."),
            GazeLine::CantSeeWhere => format!("You can't see where to gaze at {who}."),
            GazeLine::AvoidGazing if uk => {
                format!("Ви відводите погляд: {}.", y_monnam(mon, locale))
            }
            GazeLine::AvoidGazing => format!("You avoid gazing at {}.", y_monnam(mon, locale)),
            GazeLine::Confuses if uk => format!("Ваш погляд збиває з пантелику: {whom}!"),
            GazeLine::Confuses => format!("Your gaze confuses {whom}!"),
            GazeLine::MoreConfused if uk => format!("{who} дедалі більше бентежиться."),
            GazeLine::MoreConfused => format!("{who} is getting more and more confused."),
            GazeLine::Fiery if uk => format!("Ви вражаєте вогненним поглядом: {whom}!"),
            GazeLine::Fiery => format!("You attack {whom} with a fiery gaze!"),
            GazeLine::DoesntBurn if uk => format!("Вогонь не обпікає: {whom}!"),
            GazeLine::DoesntBurn => format!("The fire doesn't burn {whom}!"),
            GazeLine::Stiffen if uk => format!("Ви на мить ціпенієте під поглядом: {whom}."),
            GazeLine::Stiffen => {
                format!("You stiffen momentarily under {} gaze.", s_suffix(&whom))
            }
            GazeLine::BadIdea if uk => {
                let who = l_monnam(mon, locale);
                format!("Дивитися на того, хто не спить, — не найкраща думка: {who}.")
            }
            GazeLine::BadIdea => format!(
                "Gazing at the awake {} is not a very good idea.",
                l_monnam(mon, locale)
            ),
        }
    }

    /// C `dogaze`: "Really confuse the peaceful gnome?", or "attack".
    pub fn really_gaze(confuse: bool, mon: &MonsterView, locale: Locale) -> String {
        let whom = mon_nam(mon, locale);
        match (locale, confuse) {
            (Locale::En, true) => format!("Really confuse {whom}?"),
            (Locale::En, false) => format!("Really attack {whom}?"),
            (Locale::Uk, true) => format!("Справді збити з пантелику: {whom}?"),
            (Locale::Uk, false) => format!("Справді напасти: {whom}?"),
        }
    }

    /// C `domindblast`: "You lock in on the gnome's mind."
    pub fn you_lock_in(mon: &MonsterView, sensed: bool, latent: bool, locale: Locale) -> String {
        let whom = mon_nam(mon, locale);
        let (en, uk) = match (sensed, latent) {
            (true, _) => ("telepathy", "чужої телепатії"),
            (false, true) => ("latent telepathy", "чужої прихованої телепатії"),
            (false, false) => ("mind", "чужого розуму"),
        };
        match locale {
            Locale::En => format!("You lock in on {} {en}.", s_suffix(&whom)),
            Locale::Uk => format!("Ви дотягуєтеся до {uk}: {whom}."),
        }
    }

    /// C `doremove`: "The ball and chain are buried firmly in the floor."
    pub fn ball_buried_firmly(surface: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("The ball and chain are buried firmly in the {surface}."),
            Locale::Uk => format!("Куля й ланцюг міцно засіли в {}.", surface_uk(surface)),
        }
    }

    /// C `dospinweb`: she floats, or the place holds no web (`solid`).
    pub fn must_be_on_ground(solid: bool, locale: Locale) -> &'static str {
        match (locale, solid) {
            (Locale::En, true) => "You must be on solid ground to spin a web.",
            (Locale::En, false) => "You must be on the ground to spin a web.",
            (Locale::Uk, true) => "Щоб сплести павутину, треба стояти на твердій землі.",
            (Locale::Uk, false) => "Щоб сплести павутину, треба стояти на землі.",
        }
    }

    /// C `dospinweb` inside an engulfer.
    pub fn web_fluid_inside(mon: &MonsterView, locale: Locale) -> String {
        let whom = mon_nam(mon, locale);
        match locale {
            Locale::En => format!("You release web fluid inside {whom}."),
            Locale::Uk => format!("Ви випускаєте павутинну рідину всередині: {whom}."),
        }
    }

    /// C `dospinweb` inside a vortex, whose own attack is `adtyp`.
    pub fn web_swept_away(adtyp: DamageType, locale: Locale) -> &'static str {
        match (locale, adtyp) {
            (Locale::En, DamageType::Fire) => "The web ignites and is swept away!",
            (Locale::En, DamageType::Elec) => "The web fries and is swept away!",
            (Locale::En, DamageType::Cold) => "The web freezes, shatters and is swept away!",
            (Locale::En, _) => "The web is swept away!",
            (Locale::Uk, DamageType::Fire) => "Павутина спалахує, і її відносить геть!",
            (Locale::Uk, DamageType::Elec) => "Павутина обвуглюється, і її відносить геть!",
            (Locale::Uk, DamageType::Cold) => {
                "Павутина замерзає, розсипається, і її відносить геть!"
            }
            (Locale::Uk, _) => "Павутину відносить геть!",
        }
    }

    /// C `dospinweb` inside any other engulfer.
    pub fn web_dissolves_into(mon: &MonsterView, locale: Locale) -> String {
        let whom = mon_nam(mon, locale);
        match locale {
            Locale::En => format!("The web dissolves into {whom}."),
            Locale::Uk => format!("Павутина розчиняється всередині: {whom}."),
        }
    }

    /// C `dospinweb` on the stairs, or on a ladder.
    pub fn web_fails_on_stairs(ladder: bool, locale: Locale) -> &'static str {
        match (locale, ladder) {
            (Locale::En, false) => "Your web fails to impede access to the stairs.",
            (Locale::En, true) => "Your web fails to impede access to the ladder.",
            (Locale::Uk, false) => "Ваша павутина не перекриває сходів.",
            (Locale::Uk, true) => "Ваша павутина не перекриває драбини.",
        }
    }

    /// C `dohide`: "You can't hide while you're trapped."
    pub const fn cant_hide(why: CantHide, locale: Locale) -> &'static str {
        match (locale, why) {
            (Locale::En, CantHide::Trapped) => "You can't hide while you're trapped.",
            (Locale::En, CantHide::Swallowed) => "You can't hide while you're swallowed.",
            (Locale::En, CantHide::Engulfed) => "You can't hide while you're engulfed.",
            (Locale::En, CantHide::BeingHeld) => "You can't hide while you're being held.",
            (Locale::En, CantHide::HoldingSomeone) => {
                "You can't hide while you're holding someone."
            }
            (Locale::En, CantHide::HoldingCreature) => {
                "You can't hide while you're holding that creature."
            }
            (Locale::Uk, CantHide::Trapped) => "Ви не можете сховатися: ви в пастці.",
            (Locale::Uk, CantHide::Swallowed) => "Ви не можете сховатися: вас проковтнуто.",
            (Locale::Uk, CantHide::Engulfed) => "Ви не можете сховатися: вас поглинуто.",
            (Locale::Uk, CantHide::BeingHeld) => "Ви не можете сховатися: вас тримають.",
            (Locale::Uk, CantHide::HoldingSomeone) => "Ви не можете сховатися: ви когось тримаєте.",
            (Locale::Uk, CantHide::HoldingCreature) => {
                "Ви не можете сховатися: ви тримаєте цю істоту."
            }
        }
    }

    /// C `dohide` of an eel on land; `water` is C's `hliquid("water")`.
    pub fn no_water_to_hide_in(water: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("There is no {water} to hide in here."),
            Locale::Uk => "Тут немає води, щоб сховатися.".into(),
        }
    }

    /// C `dohide`: "Hiding under a cockatrice corpse is a fatal mistake..."
    pub fn hiding_is_fatal(corpses: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Hiding under {corpses} is a fatal mistake..."),
            Locale::Uk => format!("Ховатися під цим — фатальна помилка: {corpses}..."),
        }
    }

    /// C `youhiding`: "You are now hiding on the ceiling."
    pub fn you_are_hiding(how: &Hiding, already: bool, locale: Locale) -> String {
        match (locale, already) {
            (Locale::En, true) => format!("You are already {}.", how.en()),
            (Locale::En, false) => format!("You are now {}.", how.en()),
            (Locale::Uk, true) => format!("Ви вже {}.", how.uk()),
            (Locale::Uk, false) => format!("Тепер ви {}.", how.uk()),
        }
    }

    /// C `dopoly`: "You transform into a vampire bat."
    pub fn you_transform_into(form: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You transform into {}.", an(form)),
            Locale::Uk => format!("Ви перетворюєтеся: {}.", t_monster(form, locale)),
        }
    }
}
