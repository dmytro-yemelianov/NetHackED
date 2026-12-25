//! The lines of the items monsters use (cards U1, U2): C muse.c and the bugle
//! of music.c `awaken_soldiers`.

use nethacked_types::Locale;

mod offense;

pub(super) use offense::ceiling_uk;

use super::turn::Hearing;
use crate::grammar::{an, s_suffix};
use crate::monnam::{a_monnam, mon_nam, monnam_cap, monverbself, pronoun_gender, MonsterView, Sex};
use crate::Messages;

/// What the hero hears of a monster she does not see use an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MuseSound {
    /// A cursed wand that explodes (C `precheck`).
    ZapExplosion,
    /// A wand zapped (C `mzapwand`).
    Zap,
    /// A horn played (C `mplayhorn`).
    Horn,
}

/// Which line of a healing potion a monster drinks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Healed {
    Better,
    MuchBetter,
    Completely,
}

/// How a monster escapes by the stairs (C `use_defensive`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Escape {
    Upstairs,
    Downstairs,
    /// `MUSE_SSTAIRS`: "up" or "down" the branch stairs.
    Branch {
        up: bool,
    },
    /// `MUSE_UP_LADDER`, `MUSE_DN_LADDER`.
    Ladder {
        up: bool,
    },
    /// Out of the dungeon (C `mon_escape`).
    Dungeon,
}

fn pick(locale: Locale, en: &'static str, uk: &'static str) -> &'static str {
    match locale {
        Locale::En => en,
        Locale::Uk => uk,
    }
}

impl Messages {
    /// C `precheck`'s `empty` (muse.c:69).
    pub fn potion_turns_out_empty(locale: Locale) -> &'static str {
        pick(
            locale,
            "The potion turns out to be empty.",
            "Зілля виявляється порожнім.",
        )
    }

    /// C `precheck` (muse.c:85): a ghost from a milky potion; `halluc` is
    /// the random name a hallucinating hero sees instead.
    pub fn bottle_ghost_emerges(mon: &MonsterView, halluc: Option<&str>, locale: Locale) -> String {
        let who = mon_nam(mon, locale);
        let ghost = halluc.unwrap_or(pick(locale, "ghost", "привид"));
        match locale {
            Locale::En => format!("As {who} opens the bottle, an enormous {ghost} emerges!"),
            Locale::Uk => {
                format!("Коли {who} відкорковує пляшку, з неї виходить величезний {ghost}!")
            }
        }
    }

    /// C `precheck` (muse.c:90).
    pub fn frightened_to_death(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} is frightened to death, and unable to move."),
            Locale::Uk => format!("{who} до смерті наляканий і не може рухатися."),
        }
    }

    /// C `precheck` (muse.c:112): a djinni from a smoky potion.
    pub fn djinni_emerges_in_smoke(djinni: &MonsterView, locale: Locale) -> String {
        let who = a_monnam(djinni, locale);
        match locale {
            Locale::En => format!("In a cloud of smoke, {who} emerges!"),
            Locale::Uk => format!("У хмарі диму з'являється {who}!"),
        }
    }

    /// C `precheck` (muse.c:113): `who` is the djinni's `Monnam`, `None`
    /// where the hero does not see it ("Something").
    pub fn mon_speaks(who: Option<&MonsterView>, locale: Locale) -> String {
        let who = match who {
            Some(view) => monnam_cap(view, locale),
            None => pick(locale, "Something", "Щось").to_string(),
        };
        match locale {
            Locale::En => format!("{who} speaks."),
            Locale::Uk => format!("{who} промовляє."),
        }
    }

    /// C `precheck`'s `verbalize` (muse.c:118, 122): a freed djinni.
    pub fn djinni_freed_line(freed: bool, locale: Locale) -> &'static str {
        match (locale, freed) {
            (Locale::En, true) => "\"You freed me!\"",
            (Locale::En, false) => "\"It is about time.\"",
            (Locale::Uk, true) => "\"Ти звільнив мене!\"",
            (Locale::Uk, false) => "\"Нарешті.\"",
        }
    }

    /// C `precheck` (muse.c:124).
    pub fn muse_mon_vanishes(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} vanishes."),
            Locale::Uk => format!("{who} зникає."),
        }
    }

    /// C `precheck` (muse.c:138): `wand` is C `xname`.
    pub fn zaps_and_explodes(mon: &MonsterView, wand: &str, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} zaps {}, which suddenly explodes!", an(wand)),
            Locale::Uk => format!("{who} застосовує {wand}, і та раптом вибухає!"),
        }
    }

    /// C `You_hear` of an unseen monster's wand or horn (muse.c:146, 179,
    /// 207): `near` within C's `range`. `how`: the form of `You_hear`.
    pub fn you_hear_muse(sound: MuseSound, near: bool, how: Hearing, locale: Locale) -> String {
        let you = Messages::you_hear(how, locale);
        let what = match (locale, sound, near) {
            (Locale::En, MuseSound::ZapExplosion, true) => "a zap and an explosion nearby",
            (Locale::En, MuseSound::ZapExplosion, false) => {
                "a zap and an explosion in the distance"
            }
            (Locale::En, MuseSound::Zap, true) => "a nearby zap",
            (Locale::En, MuseSound::Zap, false) => "a distant zap",
            (Locale::En, MuseSound::Horn, true) => "a horn being played nearby",
            (Locale::En, MuseSound::Horn, false) => "a horn being played in the distance",
            (Locale::Uk, MuseSound::ZapExplosion, true) => "поблизу змах палички і вибух",
            (Locale::Uk, MuseSound::ZapExplosion, false) => "вдалині змах палички і вибух",
            (Locale::Uk, MuseSound::Zap, true) => "змах палички поблизу",
            (Locale::Uk, MuseSound::Zap, false) => "далекий змах палички",
            (Locale::Uk, MuseSound::Horn, true) => "як поблизу грає ріг",
            (Locale::Uk, MuseSound::Horn, false) => "як вдалині грає ріг",
        };
        format!("{you} {what}.")
    }

    /// C `mzapwand` (muse.c:183): "The gnome lord zaps himself with a wand
    /// of teleportation (0:4)!"; `wand` is C `doname`.
    pub fn zaps_himself_with(mon: &MonsterView, wand: &str, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        let sex = pronoun_gender(mon, false);
        match locale {
            Locale::En => format!("{} with {wand}!", monverbself(&who, "zap", None, sex)),
            Locale::Uk => format!("{who} застосовує {wand} на {}!", sex.himself(locale)),
        }
    }

    /// C `mzapwand` (muse.c:187): `wand` is C `xname`.
    pub fn mon_zaps(mon: &MonsterView, wand: &str, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} zaps {}!", an(wand)),
            Locale::Uk => format!("{who} застосовує {wand}!"),
        }
    }

    /// C `mplayhorn` (muse.c:218, 225): a horn directed at the monster
    /// itself or at the hero; `horn` is C `xname`.
    pub fn plays_horn_at(mon: &MonsterView, horn: &str, at_self: bool, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        let sex = pronoun_gender(mon, false);
        match (locale, at_self) {
            (Locale::En, true) => {
                let objbuf = format!("a {horn} directed at");
                format!("{}!", monverbself(&who, "play", Some(&objbuf), sex))
            }
            (Locale::En, false) => format!("{who} plays {} directed at you!", an(horn)),
            (Locale::Uk, true) => format!(
                "{who} грає на {horn}, спрямувавши його на {}!",
                sex.himself(locale)
            ),
            (Locale::Uk, false) => format!("{who} грає на {horn}, спрямувавши його на вас!"),
        }
    }

    /// C `mreadmsg` (muse.c:252): `scroll` is C `doname`.
    pub fn mon_reads(mon: &MonsterView, scroll: &str, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} reads {scroll}!"),
            Locale::Uk => format!("{who} читає {scroll}!"),
        }
    }

    /// C `mreadmsg` (muse.c:278-281): "You hear a gnome incant DUAM XNAHT."
    /// `who` is C's `x_monnam`, `scroll` C's `ansimpleoname`.
    pub fn you_hear_reading(
        who: &str,
        scroll: &str,
        confused: bool,
        how: Hearing,
        locale: Locale,
    ) -> String {
        let you = Messages::you_hear(how, locale);
        match locale {
            Locale::En => {
                let blindbuf = format!("reading {scroll}");
                let incant = if confused {
                    "attempting to incant"
                } else {
                    "incant"
                };
                // C strsubst: the first one only
                let blindbuf = blindbuf.replacen("reading a scroll labeled", incant, 1);
                format!("{you} {who} {blindbuf}.")
            }
            Locale::Uk => format!("{you}, як {who} читає {scroll}."),
        }
    }

    /// C `mreadmsg` (muse.c:288): `who` is C `mon_nam`, or `mhe` of an unseen
    /// monster.
    pub fn mispronounces(who: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Being confused, {who} mispronounces the magic words..."),
            Locale::Uk => format!("Розгубившись, {who} перекручує чарівні слова..."),
        }
    }

    /// C `mquaffmsg` (muse.c:297): `potion` is C `singular(doname)`.
    pub fn mon_drinks(mon: &MonsterView, potion: &str, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} drinks {potion}!"),
            Locale::Uk => format!("{who} випиває {potion}!"),
        }
    }

    /// C `mquaffmsg` (muse.c:300).
    pub fn you_hear_chugging(how: Hearing, locale: Locale) -> String {
        let you = Messages::you_hear(how, locale);
        format!(
            "{you} {}.",
            pick(locale, "a chugging sound", "звук жадібних ковтків")
        )
    }

    /// C `m_tele` (muse.c:398) and the cursed scroll (muse.c:896): `very`.
    pub fn muse_seems_disoriented(mon: &MonsterView, very: bool, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match (locale, very) {
            (Locale::En, false) => format!("{who} seems disoriented for a moment."),
            (Locale::En, true) => format!("{who} seems very disoriented for a moment."),
            (Locale::Uk, false) => format!("{who} на мить здається розгубленим."),
            (Locale::Uk, true) => format!("{who} на мить здається зовсім розгубленим."),
        }
    }

    /// C `use_defensive` (muse.c:900).
    pub fn shudders_for_a_moment(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} shudders for a moment."),
            Locale::Uk => format!("{who} на мить здригається."),
        }
    }

    /// C `mon_escape` (muse.c:786) and the stairs of `use_defensive`
    /// (muse.c:1087, 1098, 1131).
    pub fn mon_escapes(mon: &MonsterView, way: Escape, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match (locale, way) {
            (Locale::En, Escape::Dungeon) => format!("{who} escapes the dungeon!"),
            (Locale::En, Escape::Upstairs) => format!("{who} escapes upstairs!"),
            (Locale::En, Escape::Downstairs) => format!("{who} escapes downstairs!"),
            (Locale::En, Escape::Branch { up }) => {
                format!("{who} escapes {}stairs!", if up { "up" } else { "down" })
            }
            (Locale::En, Escape::Ladder { up: true }) => format!("{who} escapes up the ladder!"),
            (Locale::En, Escape::Ladder { up: false }) => {
                format!("{who} escapes down the ladder!")
            }
            (Locale::Uk, Escape::Ladder { up: true }) => format!("{who} тікає вгору драбиною!"),
            (Locale::Uk, Escape::Ladder { up: false }) => format!("{who} тікає вниз драбиною!"),
            (Locale::Uk, Escape::Dungeon) => format!("{who} тікає з підземелля!"),
            (Locale::Uk, Escape::Upstairs | Escape::Branch { up: true }) => {
                format!("{who} тікає сходами нагору!")
            }
            (Locale::Uk, Escape::Downstairs | Escape::Branch { up: false }) => {
                format!("{who} тікає сходами донизу!")
            }
        }
    }

    /// C `use_defensive` (muse.c:824, 826): with a horn it carries, or its
    /// own.
    pub fn uses_unicorn_horn(mon: &MonsterView, carried: bool, locale: Locale) -> String {
        match (locale, carried) {
            (Locale::En, true) => format!("{} uses a unicorn horn!", monnam_cap(mon, locale)),
            (Locale::En, false) => {
                format!("The tip of {} horn glows!", s_suffix(&mon_nam(mon, locale)))
            }
            (Locale::Uk, true) => {
                format!("{} використовує ріг єдинорога!", monnam_cap(mon, locale))
            }
            (Locale::Uk, false) => format!("Кінчик рогу {} світиться!", mon_nam(mon, locale)),
        }
    }

    /// C `use_defensive` (muse.c:833).
    pub fn seems_steadier(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} seems steadier now."),
            Locale::Uk => format!("{who} тепер здається стійкішим."),
        }
    }

    /// C `use_defensive` (muse.c:842): `bugle` is C `doname`.
    pub fn mon_plays(mon: &MonsterView, bugle: &str, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} plays {bugle}!"),
            Locale::Uk => format!("{who} грає на {bugle}!"),
        }
    }

    /// C `use_defensive` (muse.c:845).
    pub fn you_hear_reveille(how: Hearing, locale: Locale) -> String {
        let you = Messages::you_hear(how, locale);
        format!(
            "{you} {}!",
            pick(locale, "a bugle playing reveille", "як горн сурмить підйом")
        )
    }

    /// C `use_defensive` (muse.c:928).
    pub fn digging_ray_ineffective(locale: Locale) -> &'static str {
        pick(
            locale,
            "The digging ray is ineffective.",
            "Промінь копання не діє.",
        )
    }

    /// C `use_defensive` (muse.c:937): `surface` is C `surface`.
    pub fn too_hard_to_dig(surface: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("The {surface} here is too hard to dig in."),
            Locale::Uk => "Тут надто твердо, щоб копати.".to_string(),
        }
    }

    /// C `use_defensive` (muse.c:1076): the Amulet's force on Gehennom's
    /// stairs.
    pub fn mysterious_force_on_stairs(mon: &MonsterView, him: Sex, locale: Locale) -> String {
        let who = mon_nam(mon, locale);
        let him = him.him(locale);
        match locale {
            Locale::En => {
                format!(
                    "As {who} climbs the stairs, a mysterious force momentarily surrounds {him}..."
                )
            }
            Locale::Uk => {
                format!("Коли {who} підіймається сходами, загадкова сила на мить оточує {him}...")
            }
        }
    }

    /// C `use_defensive` (muse.c:1144): "The gnome jumps onto a teleportation
    /// trap!" `verb` is C's `vtense(locomotion(..., "jump"))` (in Ukrainian
    /// the third person), `trap` C `trapname`.
    pub fn moves_onto_trap(mon: &MonsterView, verb: &str, trap: &str, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} {verb} onto a {trap}!"),
            Locale::Uk => {
                let trap = match trap {
                    "teleportation trap" => "пастку телепортації",
                    other => other,
                };
                format!("{who} {verb} на {trap}!")
            }
        }
    }

    /// C `use_defensive` (muse.c:1170, 1184, 1199).
    pub fn mon_looks_healed(mon: &MonsterView, how: Healed, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match (locale, how) {
            (Locale::En, Healed::Better) => format!("{who} looks better."),
            (Locale::En, Healed::MuchBetter) => format!("{who} looks much better."),
            (Locale::En, Healed::Completely) => format!("{who} looks completely healed."),
            (Locale::Uk, Healed::Better) => format!("{who} виглядає краще."),
            (Locale::Uk, Healed::MuchBetter) => format!("{who} виглядає значно краще."),
            (Locale::Uk, Healed::Completely) => format!("{who} виглядає повністю здоровим."),
        }
    }

    /// C `mbhitm` (muse.c:1616, 1635).
    pub fn boing(locale: Locale) -> &'static str {
        pick(locale, "Boing!", "Бойнг!")
    }

    /// C `mbhitm` (muse.c:1621, 1628).
    pub fn the_wand_hits_you(hits: bool, locale: Locale) -> &'static str {
        match (locale, hits) {
            (Locale::En, true) => "The wand hits you!",
            (Locale::En, false) => "The wand misses you.",
            (Locale::Uk, true) => "Паличка влучає у вас!",
            (Locale::Uk, false) => "Паличка не влучає у вас.",
        }
    }

    /// C `mbhitm` (muse.c:1660): a priest in his temple.
    pub fn resists_the_magic(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} resists the magic!"),
            Locale::Uk => format!("{who} опирається магії!"),
        }
    }

    /// C `shieldeff_mon` (mon.c:6058): magic does nothing to it.
    pub fn mon_resists(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} resists!"),
            Locale::Uk => format!("{who} опирається!"),
        }
    }

    /// C `rndcurse` (sit.c): `it` is `Tobjnam(otmp, "resist")`, an artifact of a mind.
    pub fn it_resists(it: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{it}!"),
            Locale::Uk => format!("{it} опирається!"),
        }
    }

    /// C `awaken_soldiers` (music.c:181).
    pub fn ready_for_battle(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} is now ready for battle!"),
            Locale::Uk => format!("{who} тепер готовий до бою!"),
        }
    }

    /// C `awaken_soldiers` (music.c:183), a `Norep`.
    pub fn you_hear_battle_gear(how: Hearing, locale: Locale) -> String {
        let you = Messages::you_hear(how, locale);
        let what = pick(
            locale,
            "the rattle of battle gear being readied",
            "брязкіт бойового спорядження",
        );
        format!("{you} {what}.")
    }
}
