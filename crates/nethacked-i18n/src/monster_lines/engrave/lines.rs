//! The lines of engraving that name nothing, and what each wand writes.

use nethacked_types::Locale;
use serde::{Deserialize, Serialize};

use super::tr;

/// A line of engraving that names nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngraveLine {
    /// `u_can_engrave` inside an animal.
    Jonah,
    CloudVapor,
    ThinAir,
    NotHere,
    CantHold,
    /// The jello.
    MessageDissolves,
    TooLarge,
    WandWornOut,
    MarkerDriedOut,
    WipeOutHere,
    BitDifficult,
    PoisonPen,
    MarkerDriesOut,
    NoRoomToAdd,
    WillOverwrite,
    UnableToContinue,
    RunOutOfRoom,
    CannotWriteMore,
}

impl EngraveLine {
    pub fn text(self, locale: Locale) -> &'static str {
        let (en, uk) = self.both();
        match locale {
            Locale::En => en,
            Locale::Uk => uk,
        }
    }

    fn both(self) -> (&'static str, &'static str) {
        match self {
            Self::Jonah => (
                "What would you write?  \"Jonah was here\"?",
                "Що б ви написали?  \"Тут був Йона\"?",
            ),
            Self::CloudVapor => (
                "You can't write in cloud vapor!",
                "На хмарній парі писати не можна!",
            ),
            Self::ThinAir => ("You can't write in thin air!", "У повітрі писати не можна!"),
            Self::NotHere => ("You can't write here.", "Тут писати не можна."),
            Self::CantHold => (
                "You can't even hold anything!",
                "Ви навіть тримати нічого не можете!",
            ),
            Self::MessageDissolves => ("Your message dissolves...", "Ваше послання тане..."),
            Self::TooLarge => (
                "You can't engrave with such a large object!",
                "Такою великою річчю не пишуть!",
            ),
            Self::WandWornOut => (
                "The wand is too worn out to engrave.",
                "Паличка надто виснажена, щоб писати.",
            ),
            Self::MarkerDriedOut => ("Your marker has dried out.", "Ваш маркер висох."),
            Self::WipeOutHere => (
                "You wipe out the message here.",
                "Ви витираєте напис, що був тут.",
            ),
            Self::BitDifficult => (
                "That is a bit difficult to engrave with, don't you think?",
                "Цим писати важкувато, вам не здається?",
            ),
            Self::PoisonPen => (
                "Writing a poison pen letter?",
                "Пишете листа отруйним пером?",
            ),
            Self::MarkerDriesOut => ("Your marker dries out.", "Ваш маркер висихає."),
            Self::NoRoomToAdd => (
                "There is no room to add anything else here.",
                "Тут більше немає місця, щоб щось дописати.",
            ),
            Self::WillOverwrite => (
                "You will overwrite the current message.",
                "Ви напишете поверх того, що тут є.",
            ),
            Self::UnableToContinue => (
                "You are unable to continue engraving.",
                "Ви не можете писати далі.",
            ),
            Self::RunOutOfRoom => (
                "You run out of room to write.",
                "Вам бракує місця для письма.",
            ),
            Self::CannotWriteMore => ("You cannot write any more.", "Ви більше не можете писати."),
        }
    }
}

/// What the wand does as she writes (`post_engr_text`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WandWrites {
    FightsYou,
    BugsSlowDown,
    BugsSpeedUp,
    BugsStop,
    BulletHoles,
    IceCubes,
    /// The wand of digging, by what it writes on.
    TremorsFelt,
    DrillingHeard,
    ChipsOfHeadstone,
    ChipsOfIce,
    SplintersOfBridge,
    Gravel,
    HeatsUp,
    Flames,
    Lightning,
    CracklingHeard,
    HairStandsUp,
}

/// "на підлозі", "в пилу": where she writes; `what` is C's `eloc`.
pub(super) fn on_uk(what: &str) -> &'static str {
    match what {
        "dust" => "у пилу",
        "frost" => "на інеї",
        "floor" => "на підлозі",
        "ice" => "на льоду",
        "water" => "на воді",
        "lava" => "на лаві",
        "bridge" => "на мості",
        "altar" => "на вівтарі",
        "headstone" => "на надгробку",
        "fountain" => "на фонтані",
        "stairs" => "на сходах",
        "doorway" => "на порозі",
        "wall" => "на стіні",
        "air" | "air bubble" => "у повітрі",
        "cloud" => "на хмарі",
        "maw" => "у пащі",
        "husk" => "в оболонці",
        _ => "на землі",
    }
}

impl WandWrites {
    /// The bugs on the `surface`, or else its bullet holes.
    fn on_the(self, surface: &str) -> (String, String) {
        let on = on_uk(surface);
        match self {
            Self::BugsSlowDown => (
                format!("The bugs on the {surface} slow down!"),
                format!("Комахи {on} сповільнюються!"),
            ),
            Self::BugsSpeedUp => (
                format!("The bugs on the {surface} speed up!"),
                format!("Комахи {on} пришвидшуються!"),
            ),
            Self::BugsStop => (
                format!("The bugs on the {surface} stop moving!"),
                format!("Комахи {on} завмирають!"),
            ),
            _ => (
                format!("The {surface} is riddled by bullet holes!"),
                format!("Повсюди {on} з'являються дірки від куль!"),
            ),
        }
    }

    /// `surface` is `surface(u.ux, u.uy)`.
    pub fn text(self, surface: &str, locale: Locale) -> String {
        let (en, uk) = match self {
            Self::BugsSlowDown | Self::BugsSpeedUp | Self::BugsStop | Self::BulletHoles => {
                self.on_the(surface)
            }
            Self::FightsYou => (
                "The wand unsuccessfully fights your attempt to write!".into(),
                "Паличка марно опирається вашій спробі писати!".into(),
            ),
            Self::IceCubes => (
                "A few ice cubes drop from the wand.".into(),
                "З палички падає кілька кубиків льоду.".into(),
            ),
            Self::TremorsFelt => ("You feel tremors.".into(), "Ви відчуваєте дрижання.".into()),
            Self::DrillingHeard => ("You hear drilling!".into(), "Ви чуєте свердління!".into()),
            Self::ChipsOfHeadstone => (
                "Chips fly out from the headstone.".into(),
                "З надгробка летять скалки.".into(),
            ),
            Self::ChipsOfIce => (
                "Ice chips fly up from the ice surface!".into(),
                "З поверхні льоду летять крижані скалки!".into(),
            ),
            Self::SplintersOfBridge => (
                "Splinters fly up from the bridge.".into(),
                "З мосту летять тріски.".into(),
            ),
            Self::Gravel => (
                "Gravel flies up from the floor.".into(),
                "З підлоги летить щебінь.".into(),
            ),
            Self::HeatsUp => (
                "You feel the wand heat up.".into(),
                "Ви відчуваєте, як паличка нагрівається.".into(),
            ),
            Self::Flames => (
                "Flames fly from the wand.".into(),
                "З палички летить полум'я.".into(),
            ),
            Self::Lightning => (
                "Lightning arcs from the wand.".into(),
                "З палички б'є блискавка.".into(),
            ),
            Self::CracklingHeard => ("You hear crackling!".into(), "Ви чуєте тріск!".into()),
            Self::HairStandsUp => (
                "Your hair stands up!".into(),
                "Ваше волосся стає дибки!".into(),
            ),
        };
        tr(locale, en, uk)
    }
}
