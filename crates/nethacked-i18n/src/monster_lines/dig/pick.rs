//! The lines of a hero who applies a pick or an axe (dig.c `use_pick_axe`,
//! `use_pick_axe2`, `dig`).

use nethacked_types::Locale;

use super::surface_nom_uk;
use crate::Messages;

/// What she digs into, C's `DIGTYP_` numbers 1 to 5.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DigTarget {
    Rock,
    Statue,
    Boulder,
    Door,
    Tree,
}

/// C `use_pick_axe2`: what comes of a tool swung where nothing is dug.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Swing {
    /// The edge of the map.
    Clash,
    /// `There("is a spider web there!")`.
    Web,
    IronBars,
    /// A wall of water or of lava.
    Splash,
    NeedAxe,
    NeedPick,
    /// An axe on a boulder (else a statue); the handle vibrates.
    Sparks {
        boulder: bool,
        vibrate: bool,
    },
    ClearDebris,
    NoLeverage,
    /// Underwater, digging or (`chopping`) with an axe.
    Turbulence {
        chopping: bool,
    },
    /// Down into water, or into lava.
    CannotStayUnder {
        lava: bool,
    },
}

/// C `dig`, Fumbling: `rn2(3)`'s lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fumble<'a> {
    /// The tool, by `yname`, falls.
    Drop(&'a str),
    /// A welded tool, by `Yobjnam2` with "bounce" (Ukrainian: the name
    /// alone); `plural` is C `is_plural`.
    Bounce {
        tool: &'a str,
        plural: bool,
        /// `mon_nam(u.usteed)`, which it hits in her place.
        steed: Option<&'a str>,
    },
    /// `the(xname(uwep))`.
    BroadSide(&'a str),
    Miss,
}

/// C `dig`: what the finished dig says (`digtxt`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DigDone<'a> {
    Statue,
    Tree,
    Rock,
    Wall,
    SecretDoor,
    /// The tool, by `simpleonames`.
    Door(&'a str),
}

impl Messages {
    /// C `use_pick_axe`'s question; `dirs` are the keys it offers.
    pub fn dig_direction(chopping: bool, dirs: &str, locale: Locale) -> String {
        let verb = match (locale, chopping) {
            (Locale::En, false) => "dig",
            (Locale::En, true) => "chop",
            (Locale::Uk, false) => "копати",
            (Locale::Uk, true) => "рубати",
        };
        match locale {
            Locale::En => format!("In what direction do you want to {verb}? [{dirs}]"),
            Locale::Uk => format!("У якому напрямку ви хочете {verb}? [{dirs}]"),
        }
    }

    /// C `use_pick_axe` of a hero caught in a web.
    pub fn dig_in_a_web(chopping: bool, locale: Locale) -> &'static str {
        match (locale, chopping) {
            (Locale::En, false) => "Unfortunately, you can't dig while entangled in a web.",
            (Locale::En, true) => "Unfortunately, you can't chop while entangled in a web.",
            (Locale::Uk, false) => "На жаль, ви не можете копати, заплутавшись у павутинні.",
            (Locale::Uk, true) => "На жаль, ви не можете рубати, заплутавшись у павутинні.",
        }
    }

    /// C `use_pick_axe2`: the tool turned on the hero, by `yname`.
    pub fn hit_yourself_with(tool: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You hit yourself with {tool}."),
            Locale::Uk => format!("Ви б'єте себе: {tool}."),
        }
    }

    /// C `use_pick_axe2`: the lines that name no object.
    pub fn swing_in_vain(what: Swing, locale: Locale) -> &'static str {
        match locale {
            Locale::En => swing_en(what),
            Locale::Uk => swing_uk(what),
        }
    }

    /// C `use_pick_axe2`: the tool sticks in a web; `tool` is `Yobjnam2` with
    /// "become" (Ukrainian: the name alone).
    pub fn entangled_in_the_web(tool: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{tool} entangled in the web."),
            Locale::Uk => format!("{tool}: заплуталося в павутинні."),
        }
    }

    /// C `use_pick_axe2`: `tool` (`yobjnam`) swung out of a pit, whose
    /// `rubble` has no place to go, or through the air.
    pub fn swing_tool(tool: &str, rubble: bool, locale: Locale) -> String {
        match (locale, rubble) {
            (Locale::En, true) => {
                format!("You swing {tool}, but the rubble has no place to go.")
            }
            (Locale::En, false) => format!("You swing {tool} through thin air."),
            (Locale::Uk, true) => {
                format!("Ви замахуєтеся ({tool}), але уламкам нікуди подітися.")
            }
            (Locale::Uk, false) => format!("Ви розсікаєте повітря: {tool}."),
        }
    }

    /// C `use_pick_axe2`: "You start digging.", or "begin" (after a `chew`)
    /// and "continue" as `word` says.
    pub fn start_digging(word: &str, target: DigTarget, locale: Locale) -> String {
        let (en, uk) = match target {
            DigTarget::Rock => ("digging", "копати"),
            DigTarget::Statue => ("chipping the statue", "довбати статую"),
            DigTarget::Boulder => ("hitting the boulder", "бити валун"),
            DigTarget::Door => ("chopping at the door", "рубати двері"),
            DigTarget::Tree => ("cutting the tree", "рубати дерево"),
        };
        match locale {
            Locale::En => format!("You {word} {en}."),
            Locale::Uk if word == "continue" => format!("Ви продовжуєте {uk}."),
            Locale::Uk => format!("Ви починаєте {uk}."),
        }
    }

    /// C `use_pick_axe2`: "You start digging downward." or "continue".
    pub fn dig_downward(chopping: bool, again: bool, locale: Locale) -> &'static str {
        match (locale, chopping, again) {
            (Locale::En, false, false) => "You start digging downward.",
            (Locale::En, false, true) => "You continue digging downward.",
            (Locale::En, true, false) => "You start chopping downward.",
            (Locale::En, true, true) => "You continue chopping downward.",
            (Locale::Uk, false, false) => "Ви починаєте копати вниз.",
            (Locale::Uk, false, true) => "Ви продовжуєте копати вниз.",
            (Locale::Uk, true, false) => "Ви починаєте рубати вниз.",
            (Locale::Uk, true, true) => "Ви продовжуєте рубати вниз.",
        }
    }

    /// C `use_pick_axe2`: an axe on the ground; `tool` is `Yobjnam2`.
    pub fn merely_scratches(tool: &str, surface: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{tool} merely scratches the {surface}."),
            Locale::Uk => format!("{tool}: {} лише подряпана.", surface_nom_uk(surface)),
        }
    }

    /// C `dig`: a tree with `W_NONDIGGABLE`.
    pub fn petrified_tree(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "This tree seems to be petrified.",
            Locale::Uk => "Це дерево, здається, скам'яніло.",
        }
    }

    /// C `dig`: "This wall is too hard to dig into." (`seems` in a shop:
    /// "seems too hard"), `what` "wall", "door" or "drawbridge".
    pub fn wall_too_hard(what: &str, seems: bool, chopping: bool, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let is = if seems { "seems" } else { "is" };
                let verb = if chopping { "chop through" } else { "dig into" };
                format!("This {what} {is} too hard to {verb}.")
            }
            Locale::Uk => {
                let subject = match what {
                    "door" => "Ці двері надто міцні",
                    "drawbridge" => "Цей звідний міст надто міцний",
                    _ => "Ця стіна надто міцна",
                };
                let looks = if seems {
                    ", як на вигляд"
                } else {
                    ""
                };
                format!("{subject}{looks}.")
            }
        }
    }

    /// C `dig` of a fumbling hero.
    pub fn dig_fumble(what: Fumble<'_>, locale: Locale) -> String {
        match (locale, what) {
            (Locale::En, Fumble::Drop(tool)) => format!("You fumble and drop {tool}."),
            (
                Locale::En,
                Fumble::Bounce {
                    tool,
                    plural,
                    steed,
                },
            ) => {
                let hit = if plural { "hit" } else { "hits" };
                match steed {
                    Some(steed) => format!("{tool} and {hit} {steed}!"),
                    None => format!("Ouch!  {tool} and {hit} you!"),
                }
            }
            (Locale::En, Fumble::BroadSide(tool)) => {
                format!("Bang!  You hit with the broad side of {tool}!")
            }
            (Locale::En, Fumble::Miss) => "Your swing misses its mark.".into(),
            (Locale::Uk, Fumble::Drop(tool)) => format!("Ви незграбно впускаєте: {tool}."),
            (Locale::Uk, Fumble::Bounce { tool, steed, .. }) => match steed {
                Some(steed) => format!("{tool}: відскік, і удар приймає {steed}!"),
                None => format!("Ой!  {tool}: відскік, і удар дістається вам!"),
            },
            (Locale::Uk, Fumble::BroadSide(tool)) => format!("Бах!  Ви б'єте плазом: {tool}!"),
            (Locale::Uk, Fumble::Miss) => "Ваш замах не влучає в ціль.".into(),
        }
    }

    /// C `dig` in a bear trap that holds the hero: her foot is hit.
    pub fn hit_your_foot(foot: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You hit yourself in the {foot}."),
            Locale::Uk => "Ви влучаєте собі в ногу.".into(),
        }
    }

    /// C `dig` in a bear trap that holds the hero; `tool` is `yobjnam`.
    pub fn destroy_the_bear_trap(tool: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You destroy the bear trap with {tool}."),
            Locale::Uk => format!("Ви знищуєте капкан: {tool}."),
        }
    }

    /// C `dig`: `digtxt` of a finished dig.
    pub fn dig_done(what: DigDone<'_>, locale: Locale) -> String {
        match (locale, what) {
            (Locale::En, DigDone::Statue) => "The statue shatters.".into(),
            (Locale::En, DigDone::Tree) => "You cut down the tree.".into(),
            (Locale::En, DigDone::Rock) => "You succeed in cutting away some rock.".into(),
            (Locale::En, DigDone::Wall) => "You make an opening in the wall.".into(),
            (Locale::En, DigDone::SecretDoor) => "You break through a secret door!".into(),
            (Locale::En, DigDone::Door(tool)) => {
                format!("You break through the door with your {tool}.")
            }
            (Locale::Uk, DigDone::Statue) => "Статуя розлітається на друзки.".into(),
            (Locale::Uk, DigDone::Tree) => "Ви зрубуєте дерево.".into(),
            (Locale::Uk, DigDone::Rock) => "Вам вдається вирубати трохи каменю.".into(),
            (Locale::Uk, DigDone::Wall) => "Ви робите отвір у стіні.".into(),
            (Locale::Uk, DigDone::SecretDoor) => "Ви проламуєте потаємні двері!".into(),
            (Locale::Uk, DigDone::Door(tool)) => format!("Ви проламуєте двері: {tool}."),
        }
    }

    /// C `dig`: "You hit the %s with all your might." (`d_target`).
    pub fn hit_with_all_might(target: DigTarget, locale: Locale) -> &'static str {
        match (locale, target) {
            (Locale::En, DigTarget::Rock) => "You hit the rock with all your might.",
            (Locale::En, DigTarget::Statue) => "You hit the statue with all your might.",
            (Locale::En, DigTarget::Boulder) => "You hit the boulder with all your might.",
            (Locale::En, DigTarget::Door) => "You hit the door with all your might.",
            (Locale::En, DigTarget::Tree) => "You hit the tree with all your might.",
            (Locale::Uk, DigTarget::Rock) => "Ви щосили б'єте по скелі.",
            (Locale::Uk, DigTarget::Statue) => "Ви щосили б'єте по статуї.",
            (Locale::Uk, DigTarget::Boulder) => "Ви щосили б'єте по валуну.",
            (Locale::Uk, DigTarget::Door) => "Ви щосили б'єте по дверях.",
            (Locale::Uk, DigTarget::Tree) => "Ви щосили б'єте по дереву.",
        }
    }

    /// C `dig` on the Plane of Earth.
    pub fn debris_comes_to_life(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "The debris from your digging comes to life!",
            Locale::Uk => "Уламки від вашого копання оживають!",
        }
    }
}

fn swing_en(what: Swing) -> &'static str {
    match what {
        Swing::Clash => "Clash!",
        Swing::Web => "There is a spider web there!",
        Swing::IronBars => "Clang!",
        Swing::Splash => "Splash!",
        Swing::NeedAxe => "You need an axe to cut down a tree.",
        Swing::NeedPick => "You need a pick to dig rock.",
        Swing::Sparks { boulder, vibrate } => match (boulder, vibrate) {
            (true, true) => {
                "Sparks fly as you whack the boulder.  The axe-handle vibrates violently!"
            }
            (true, false) => "Sparks fly as you whack the boulder.",
            (false, true) => {
                "Sparks fly as you whack the statue.  The axe-handle vibrates violently!"
            }
            (false, false) => "Sparks fly as you whack the statue.",
        },
        Swing::ClearDebris => "You clear some debris from between the pits.",
        Swing::NoLeverage => "You don't have enough leverage.",
        Swing::Turbulence { chopping: false } => "Turbulence torpedoes your digging attempts.",
        Swing::Turbulence { chopping: true } => "Turbulence torpedoes your chopping attempts.",
        Swing::CannotStayUnder { lava: false } => "You cannot stay underwater long enough.",
        Swing::CannotStayUnder { lava: true } => "You cannot stay under the lava long enough.",
    }
}

fn swing_uk(what: Swing) -> &'static str {
    match what {
        Swing::Clash => "Брязь!",
        Swing::Web => "Там павутиння!",
        Swing::IronBars => "Дзень!",
        Swing::Splash => "Хлюп!",
        Swing::NeedAxe => "Щоб зрубати дерево, потрібна сокира.",
        Swing::NeedPick => "Щоб копати скелю, потрібне кайло.",
        Swing::Sparks { boulder, vibrate } => match (boulder, vibrate) {
            (true, true) => "Від удару по валуну летять іскри.  Руків'я сокири шалено дрижить!",
            (true, false) => "Від удару по валуну летять іскри.",
            (false, true) => "Від удару по статуї летять іскри.  Руків'я сокири шалено дрижить!",
            (false, false) => "Від удару по статуї летять іскри.",
        },
        Swing::ClearDebris => "Ви розчищаєте уламки між ямами.",
        Swing::NoLeverage => "Вам бракує опори.",
        Swing::Turbulence { chopping: false } => "Вирування води зриває ваші спроби копати.",
        Swing::Turbulence { chopping: true } => "Вирування води зриває ваші спроби рубати.",
        Swing::CannotStayUnder { lava: false } => "Ви не можете так довго бути під водою.",
        Swing::CannotStayUnder { lava: true } => "Ви не можете так довго бути під лавою.",
    }
}

/// The killers of a hero who digs (dig.c `dig`, `use_pick_axe2`) in
/// Ukrainian; `None` for any other.
pub(crate) fn dig_killer_uk(name: &str) -> Option<String> {
    if name == "axing a hard object" {
        return Some("удар сокирою об твердий предмет".into());
    }
    let own = ["his own ", "her own "];
    if let Some(chopped) = name.strip_prefix("chopping off ") {
        let _foot = own.iter().find_map(|own| chopped.strip_prefix(own))?;
        return Some("відрубування власної ноги".into());
    }
    let tool = own.iter().find_map(|own| name.strip_prefix(own))?;
    Some(format!(
        "власний предмет: {}",
        crate::t_item(tool, Locale::Uk)
    ))
}
