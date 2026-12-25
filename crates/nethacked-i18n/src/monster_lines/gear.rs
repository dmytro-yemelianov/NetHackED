//! What a monster does with objects: armor, the saddle, weapons, what lies on
//! the floor (C worn.c, weapon.c, mon.c).

use nethacked_types::Locale;

use crate::grammar::{cap_the, makeplural, otense, s_suffix, the};
use crate::monnam::{mon_nam, monnam_cap, MonsterView};
use crate::{capitalize_first, Messages};

/// C `arti_light_description` (light.c): how strongly an artifact light shines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtiLight {
    /// Radius 4.
    Radiantly,
    /// Radius 3.
    Brilliantly,
    /// Radius 2.
    Brightly,
    /// Radius 1.
    Dimly,
    /// No light at all.
    Strangely,
}

impl ArtiLight {
    pub(crate) fn word(self, locale: Locale) -> &'static str {
        match (self, locale) {
            (Self::Radiantly, Locale::En) => "radiantly",
            (Self::Brilliantly, Locale::En) => "brilliantly",
            (Self::Brightly, Locale::En) => "brightly",
            (Self::Dimly, Locale::En) => "dimly",
            (Self::Strangely, Locale::En) => "strangely",
            (Self::Radiantly, Locale::Uk) => "променисто",
            (Self::Brilliantly, Locale::Uk) => "сліпучо",
            (Self::Brightly, Locale::Uk) => "яскраво",
            (Self::Dimly, Locale::Uk) => "тьмяно",
            (Self::Strangely, Locale::Uk) => "дивно",
        }
    }
}

/// What the hero saw of a monster whose armor lights up (C `m_dowear_type`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shines {
    /// She could already see the monster.
    Begins,
    /// She did not see it until the new light.
    Revealed,
    /// She saw the place, but not the invisible monster.
    SomethingBegins,
    /// She did not see the place until the new light.
    Something,
}

/// C `mbodypart(mon, HAND)` (polyself.c): what a monster holds a thing in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum MonHand {
    Hand,
    Paw,
    Claw,
    Tentacle,
    Wing,
    Forehoof,
    Ray,
    PectoralFin,
    Segment,
    Pedipalp,
    ScaleGap,
    Grasp,
    Swirl,
    Strand,
    Foreclaw,
}

impl MonHand {
    /// C's word.
    pub fn en(self) -> &'static str {
        match self {
            Self::Hand => "hand",
            Self::Paw => "paw",
            Self::Claw => "claw",
            Self::Tentacle => "tentacle",
            Self::Wing => "wing",
            Self::Forehoof => "forehoof",
            Self::Ray => "ray",
            Self::PectoralFin => "pectoral fin",
            Self::Segment => "segment",
            Self::Pedipalp => "pedipalp",
            Self::ScaleGap => "scale gap",
            Self::Grasp => "grasp",
            Self::Swirl => "swirl",
            Self::Strand => "strand",
            Self::Foreclaw => "foreclaw",
        }
    }

    /// "in the hand", in Ukrainian.
    fn in_uk(self) -> &'static str {
        match self {
            Self::Hand => "у руці",
            Self::Paw => "у лапі",
            Self::Claw | Self::Foreclaw => "у пазурах",
            _ => "у кінцівці",
        }
    }

    /// "with the hand", in Ukrainian.
    pub(crate) fn with_uk(self) -> &'static str {
        match self {
            Self::Hand => "рукою",
            Self::Paw => "лапою",
            Self::Claw | Self::Foreclaw => "пазурами",
            _ => "кінцівкою",
        }
    }
}

/// C `pronoun_gender` (mondata.c): which of `genders[]` a monster is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum MonGender {
    Male,
    Female,
    Neuter,
    /// For a hallucinating hero.
    Group,
}

/// A weapon that is welded to a monster's hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Welded {
    /// C `is_plural` of the weapon.
    pub plural: bool,
    /// For C `mhis(mon)`.
    pub his: MonGender,
    /// What holds it.
    pub hand: MonHand,
    /// C `bimanual`: it takes both hands.
    pub both: bool,
}

impl Welded {
    /// C `mon_hand`, plural for a two-handed weapon.
    fn hand_en(self) -> String {
        if self.both {
            makeplural(self.hand.en())
        } else {
            self.hand.en().to_owned()
        }
    }

    /// C `welded_buf`: "is welded to his hand".
    fn phrase_en(self) -> String {
        let his = match self.his {
            MonGender::Male => "his",
            MonGender::Female => "her",
            MonGender::Neuter => "its",
            MonGender::Group => "their",
        };
        let are = otense(self.plural, "are");
        format!("{are} welded to {his} {}", self.hand_en())
    }

    /// "to the hand", in Ukrainian.
    fn hand_uk(self) -> &'static str {
        match (self.hand, self.both) {
            (MonHand::Hand, false) => "руки",
            (MonHand::Hand, true) => "рук",
            (MonHand::Paw, false) => "лапи",
            (MonHand::Paw, true) => "лап",
            (MonHand::Claw | MonHand::Foreclaw, _) => "пазурів",
            (_, false) => "кінцівки",
            (_, true) => "кінцівок",
        }
    }
}

impl Messages {
    /// C `setmnotwielded` (weapon.c:1822): "The Sunsword in the orc's hand
    /// stops shining.". `name` is `xname(obj)`.
    pub fn mon_weapon_stops_shining(
        name: &str,
        plural: bool,
        mon: &MonsterView,
        hand: MonHand,
        locale: Locale,
    ) -> String {
        let who = mon_nam(mon, locale);
        match locale {
            Locale::En => {
                let (the, whose) = (cap_the(name), s_suffix(&who));
                let stop = otense(plural, "stop");
                format!("{the} in {whose} {} {stop} shining.", hand.en())
            }
            Locale::Uk => {
                let name = capitalize_first(name);
                format!("{name} {} істоти ({who}) перестає сяяти.", hand.in_uk())
            }
        }
    }

    /// C `m_dowear_type` (worn.c:950): "The orc removes a dented pot and puts
    /// on an orcish helm." The same words twice say "another" the second time.
    pub fn mon_puts_on(mon: &MonsterView, old: Option<&str>, new: &str, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        let same = old.is_some_and(|old| old.eq_ignore_ascii_case(new));
        match locale {
            Locale::En => {
                let removes = old.map_or(String::new(), |old| format!(" removes {old} and"));
                let rest = new.strip_prefix("a ").or_else(|| new.strip_prefix("an "));
                match rest.filter(|_| same) {
                    Some(rest) => format!("{who}{removes} puts on another {rest}."),
                    None => format!("{who}{removes} puts on {new}."),
                }
            }
            Locale::Uk => match old {
                None => format!("{who} вдягає {new}."),
                Some(old) if same => format!("{who} знімає {old} і вдягає ще один такий предмет."),
                Some(old) => format!("{who} знімає {old} і вдягає {new}."),
            },
        }
    }

    /// C `m_dowear_type` (worn.c:952): "The orc's dunce cap glows black for a
    /// moment.", by `simpleonames` and `NH_BLACK`.
    pub fn mon_armor_glows_black(
        mon: &MonsterView,
        item: &str,
        plural: bool,
        locale: Locale,
    ) -> String {
        // not modelled: hcolor, another color for a hallucinating hero (M7)
        match locale {
            Locale::En => {
                let whose = s_suffix(&monnam_cap(mon, locale));
                let glow = otense(plural, "glow");
                format!("{whose} {item} {glow} black for a moment.")
            }
            Locale::Uk => {
                let who = monnam_cap(mon, locale);
                format!("{who} вдягає {item}, що на мить світиться чорним.")
            }
        }
    }

    /// C `m_dowear_type` (worn.c:981-989): the armor lights up. `item` is
    /// `Yname2(best)`, which only the first two lines use.
    pub fn mon_armor_shines(
        seen: Shines,
        item: &str,
        plural: bool,
        light: ArtiLight,
        locale: Locale,
    ) -> String {
        let how = light.word(locale);
        match (seen, locale) {
            (Shines::Begins, Locale::En) => {
                format!("{item} {} to shine {how}.", otense(plural, "begin"))
            }
            (Shines::Revealed, Locale::En) => {
                format!("{item} {} shining {how}.", otense(plural, "are"))
            }
            (Shines::SomethingBegins, Locale::En) => format!("Something begins to shine {how}."),
            (Shines::Something, Locale::En) => format!("Something is shining {how}."),
            (Shines::Begins, Locale::Uk) => format!("{item} починає {how} сяяти."),
            (Shines::Revealed, Locale::Uk) => format!("{item} {how} сяє."),
            (Shines::SomethingBegins, Locale::Uk) => format!("Щось починає {how} сяяти."),
            (Shines::Something, Locale::Uk) => format!("Щось {how} сяє."),
        }
    }

    /// C `Yname2(obj)` of an object a monster carries: "The orc's orcish
    /// helm"; `item` is `cxname(obj)`.
    // C: shk.c mon_owns, objnam.c Yname2
    pub fn mon_yname2(owner: &str, item: &str, locale: Locale) -> String {
        match locale {
            Locale::En => capitalize_first(&format!("{} {item}", s_suffix(owner))),
            Locale::Uk => format!("{} ({owner})", capitalize_first(item)),
        }
    }

    /// C `m_dowear_type` (worn.c:996): it put on a cloak of invisibility. The
    /// name is the one from before.
    pub fn suddenly_cannot_see(mon: &MonsterView, locale: Locale) -> String {
        let who = mon_nam(mon, locale);
        match locale {
            Locale::En => format!("Suddenly you cannot see {who}."),
            Locale::Uk => format!("Раптом ви не бачите істоти: {who}."),
        }
    }

    /// C `mon_adjust_speed` (worn.c:543): its petrification begins.
    pub fn mon_is_slowing_down(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} is slowing down."),
            Locale::Uk => format!("{who} сповільнюється."),
        }
    }

    /// C `mon_adjust_speed` (worn.c:545-549); `much` for a step from fast to
    /// slow or back.
    pub fn mon_changes_speed(
        mon: &MonsterView,
        faster: bool,
        much: bool,
        locale: Locale,
    ) -> String {
        let who = monnam_cap(mon, locale);
        let much = match (much, locale) {
            (false, _) => "",
            (true, Locale::En) => "much ",
            (true, Locale::Uk) => "значно ",
        };
        match (locale, faster) {
            (Locale::En, true) => format!("{who} is suddenly moving {much}faster."),
            (Locale::En, false) => format!("{who} seems to be moving {much}slower."),
            (Locale::Uk, true) => format!("{who} раптом рухається {much}швидше."),
            (Locale::Uk, false) => {
                let who = mon_nam(mon, locale);
                format!("Здається, {who} рухається {much}повільніше.")
            }
        }
    }

    /// C `possibly_unwield` (weapon.c:764): "The orc drops an orcish dagger."
    pub fn mon_drops(mon: &MonsterView, item: &str, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} drops {item}."),
            Locale::Uk => format!("{who} впускає {item}."),
        }
    }

    /// C `mon_wield_item` (weapon.c:896): "The orc wields a scimitar!", with a
    /// full stop for one that only wants to dig.
    pub fn mon_wields(mon: &MonsterView, item: &str, exclaim: bool, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        let end = if exclaim { '!' } else { '.' };
        match locale {
            Locale::En => format!("{who} wields {item}{end}"),
            Locale::Uk => format!("{who} бере до рук {item}{end}"),
        }
    }

    /// C `mon_wield_item` (weapon.c:900); `item` is `xname(obj)`.
    pub fn mon_secures_tether(mon: &MonsterView, item: &str, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} secures the tether on {}.", the(item)),
            Locale::Uk => format!("{who} закріплює прив'язь: {item}."),
        }
    }

    /// C `mon_wield_item` (weapon.c:917): "The long sword welds itself to the
    /// orc's hand!". `item` is `Tobjnam(obj, 0)`.
    pub fn mon_weapon_welds(
        mon: &MonsterView,
        item: &str,
        welded: Welded,
        locale: Locale,
    ) -> String {
        let who = mon_nam(mon, locale);
        match locale {
            Locale::En => {
                let weld = otense(welded.plural, "weld");
                let itself = if welded.plural {
                    "themselves"
                } else {
                    "itself"
                };
                let (whose, hand) = (s_suffix(&who), welded.hand_en());
                format!("{item} {weld} {itself} to {whose} {hand}!")
            }
            Locale::Uk => {
                let hand = welded.hand_uk();
                format!("{item} прикипає до {hand} істоти ({who})!")
            }
        }
    }

    /// C `mon_wield_item` (weapon.c:863-866): what it holds is welded to its
    /// hand, and it wants a pick-axe. `several` adds the "s" of "weapons",
    /// `pick` is `xname(obj)`.
    pub fn mon_cannot_wield_pick(
        mon: &MonsterView,
        several: bool,
        welded: Welded,
        pick: &str,
        locale: Locale,
    ) -> [String; 2] {
        let who = mon_nam(mon, locale);
        match locale {
            Locale::En => {
                let s = if several { "s" } else { "" };
                let (whose, stuck) = (s_suffix(&who), welded.phrase_en());
                [
                    format!("Since {whose} weapon{s} {stuck},"),
                    format!("{who} cannot wield that {pick}."),
                ]
            }
            Locale::Uk => [
                format!("Зброя істоти ({who}) прикипіла до {},", welded.hand_uk()),
                format!("тож {who} не може взяти до рук {pick}."),
            ],
        }
    }

    /// C `mon_wield_item` (weapon.c:868-869): "The orc tries to wield a
    /// scimitar." and "The orc's dagger is welded to his hand!". `held` is
    /// `Yname2(mw_tmp)`.
    pub fn mon_tries_to_wield(
        mon: &MonsterView,
        item: &str,
        held: &str,
        welded: Welded,
        locale: Locale,
    ) -> [String; 2] {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => [
                format!("{who} tries to wield {item}."),
                format!("{held} {}!", welded.phrase_en()),
            ],
            Locale::Uk => [
                format!("{who} намагається взяти до рук {item}."),
                format!("{held}: зброя прикипіла до {}!", welded.hand_uk()),
            ],
        }
    }

    /// C `mon_wield_item` (weapon.c:927): "The Sunsword shines brightly in the
    /// orc's hand!". `item` is `Tobjnam(obj, 0)`.
    pub fn mon_weapon_shines(
        mon: &MonsterView,
        item: &str,
        plural: bool,
        light: ArtiLight,
        hand: MonHand,
        locale: Locale,
    ) -> String {
        let (who, how) = (mon_nam(mon, locale), light.word(locale));
        match locale {
            Locale::En => {
                let shine = otense(plural, "shine");
                format!("{item} {shine} {how} in {} {}!", s_suffix(&who), hand.en())
            }
            Locale::Uk => format!("{item} {how} сяє {} істоти ({who})!", hand.in_uk()),
        }
    }

    /// C `mon_wield_item` (weapon.c:932): nobody is seen to hold it.
    pub fn light_begins_shining(nearby: bool, locale: Locale) -> &'static str {
        match (locale, nearby) {
            (Locale::En, true) => "Light begins shining nearby.",
            (Locale::En, false) => "Light begins shining in the distance.",
            (Locale::Uk, true) => "Поруч спалахує світло.",
            (Locale::Uk, false) => "Удалині спалахує світло.",
        }
    }
}
