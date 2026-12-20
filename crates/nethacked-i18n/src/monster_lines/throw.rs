//! The lines of missiles that monsters throw, shoot and spit, of knockback
//! and of hurtling (card M1): C mthrowu.c, dothrow.c `hurtle`, `mhurtle`,
//! uhitm.c `mhitm_knockback`, potion.c `make_stunned`.

use nethacked_types::Locale;

use crate::grammar::{an, cap_the, s_suffix, the};
use crate::monnam::{mon_nam, monnam_cap, MonsterView};
use crate::{capitalize_first, Messages, MonGender, MonHand, Sense};

mod hurtle;

/// C's `exclam(force)` (zap.c): "?" below zero, "." up to 4, else "!".
fn exclam(force: i32) -> &'static str {
    match force {
        f if f < 0 => "?",
        0..=4 => ".",
        _ => "!",
    }
}

/// C `mhis(mon)`; in Ukrainian the dative, "to him".
fn his(g: MonGender, locale: Locale) -> &'static str {
    match (locale, g) {
        (Locale::En, MonGender::Male) => "his",
        (Locale::En, MonGender::Female) => "her",
        (Locale::En, MonGender::Neuter) => "its",
        (Locale::En, MonGender::Group) => "their",
        (Locale::Uk, MonGender::Male | MonGender::Neuter) => "йому",
        (Locale::Uk, MonGender::Female) => "їй",
        (Locale::Uk, MonGender::Group) => "їм",
    }
}

/// C `mhim(mon)`.
fn him(g: MonGender, locale: Locale) -> &'static str {
    match (locale, g) {
        (Locale::En, MonGender::Male) => "him",
        (Locale::En, MonGender::Female) => "her",
        (Locale::En, MonGender::Neuter) => "it",
        (Locale::En, MonGender::Group) => "them",
        (Locale::Uk, MonGender::Male | MonGender::Neuter) => "нього",
        (Locale::Uk, MonGender::Female) => "неї",
        (Locale::Uk, MonGender::Group) => "них",
    }
}

fn pick(locale: Locale, en: &'static str, uk: &'static str) -> &'static str {
    match locale {
        Locale::En => en,
        Locale::Uk => uk,
    }
}

impl Messages {
    /// C `thitu`'s `onm` (mthrowu.c:101): "the Sting" for a named artifact,
    /// "2 darts" for a stack, else "a dart".
    pub fn thitu_onm(name: &str, pname: bool, plural: bool, locale: Locale) -> String {
        match (locale, pname, plural) {
            (Locale::Uk, _, _) | (Locale::En, false, true) => name.to_string(),
            (Locale::En, true, _) => the(name),
            (Locale::En, false, false) => an(name),
        }
    }

    /// C `thitu` (mthrowu.c:109): the hero does not see what misses her.
    pub fn thitu_it_misses(locale: Locale) -> &'static str {
        pick(locale, "It misses.", "Щось пролітає повз вас.")
    }

    /// C `thitu` (mthrowu.c:119): "You are hit!" by what she does not see.
    pub fn thitu_hit_unseen(dam: i32, locale: Locale) -> String {
        let force = exclam(dam);
        match locale {
            Locale::En => format!("You are hit{force}"),
            Locale::Uk => format!("У вас влучили{force}"),
        }
    }

    /// C `thitu` (mthrowu.c:124): acid venom on an acid-resistant hero.
    pub fn thitu_no_hurt(locale: Locale) -> &'static str {
        pick(
            locale,
            "It doesn't seem to hurt you.",
            "Здається, це вам не шкодить.",
        )
    }

    /// C `thitu` (mthrowu.c:132): a stone missile and a hero who passes
    /// through rock; `named` from above.
    pub fn thitu_passes(named: bool, locale: Locale) -> &'static str {
        match (locale, named) {
            (Locale::En, true) => "It passes harmlessly through you.",
            (Locale::En, false) => "It doesn't harm you.",
            (Locale::Uk, true) => "Воно безшкідно проходить крізь вас.",
            (Locale::Uk, false) => "Воно вам не шкодить.",
        }
    }

    /// C `thitu` (mthrowu.c:143).
    pub fn thitu_silver(locale: Locale) -> &'static str {
        pick(
            locale,
            "The silver sears your flesh!",
            "Срібло обпікає вашу плоть!",
        )
    }

    /// C `thitu` (mthrowu.c:147): acid venom.
    pub fn thitu_burns(locale: Locale) -> &'static str {
        pick(locale, "It burns!", "Пече!")
    }

    /// C `monshoot` (mthrowu.c:291): "The gnome lord throws 2 darts!",
    /// "The archer shoots an arrow at the newt!"
    pub fn mon_shoots(
        mon: &MonsterView,
        shoots: bool,
        onm: &str,
        target: Option<&str>,
        locale: Locale,
    ) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => {
                let verb = if shoots { "shoots" } else { "throws" };
                let at = target.map_or(String::new(), |t| format!(" at {t}"));
                format!("{who} {verb} {onm}{at}!")
            }
            Locale::Uk => {
                let verb = if shoots {
                    "стріляє"
                } else {
                    "кидає"
                };
                let at = target.map_or(String::new(), |t| format!(" у {t}"));
                format!("{who} {verb}: {onm}{at}!")
            }
        }
    }

    /// C `monshoot` (mthrowu.c:283): "2 arrows". `name` is plural.
    pub fn volley_onm(count: i32, name: &str, locale: Locale) -> String {
        let _ = locale;
        format!("{count} {name}")
    }

    /// C `ohitmon` (mthrowu.c:355): an unseen missile misses an unseen target.
    pub fn ohitmon_it_is_missed(locale: Locale) -> &'static str {
        pick(locale, "It is missed.", "Щось пролітає повз.")
    }

    /// C `ohitmon` (mthrowu.c:386): "Splat!  The newt is hit with an egg!"
    /// `egg` is "an" or "a cockatrice".
    pub fn ohitmon_splat(mon: &MonsterView, egg: &str, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("Splat!  {who} is hit with {egg} egg!"),
            Locale::Uk => format!("Хлюп!  У {who} влучає яйце!"),
        }
    }

    /// C `ohitmon` (mthrowu.c:400): the hit on a target the hero does not
    /// see the missile reach.
    pub fn ohitmon_is_hit(egg: bool, mon: &MonsterView, dam: i32, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        let force = exclam(dam);
        match locale {
            Locale::En => format!("{}{who} is hit{force}", if egg { "Splat!  " } else { "" }),
            Locale::Uk => format!("{}У {who} влучили{force}", if egg { "Хлюп!  " } else { "" }),
        }
    }

    /// C `ohitmon` (mthrowu.c:390-395): `how` the missile hits, "!" or "."
    /// by the damage, or, for a stone missile and a monster of gender
    /// `harmless` that passes through rock, " but passes harmlessly through
    /// him."
    pub fn ohitmon_how(harmless: Option<MonGender>, dam: i32, locale: Locale) -> String {
        let Some(g) = harmless else {
            return exclam(dam).to_string();
        };
        let him = him(g, locale); // %.9s
        match locale {
            Locale::En => format!(" but passes harmlessly through {him}."),
            Locale::Uk => format!(", але безшкідно проходить крізь {him}."),
        }
    }

    /// C `ohitmon` (mthrowu.c:406).
    pub fn ohitmon_poison_resisted(mon: &MonsterView, locale: Locale) -> String {
        let who = mon_nam(mon, locale);
        match locale {
            Locale::En => format!("The poison doesn't seem to affect {who}."),
            Locale::Uk => format!("Отрута, здається, не діє на {who}."),
        }
    }

    /// C `ohitmon` (mthrowu.c:413).
    pub fn ohitmon_poison_deadly(locale: Locale) -> &'static str {
        pick(
            locale,
            "The poison was deadly...",
            "Отрута була смертельною...",
        )
    }

    /// C `ohitmon` (mthrowu.c:428): "The silver sears the imp's flesh!"
    pub fn ohitmon_silver_sears(mon: &MonsterView, flesh: bool, locale: Locale) -> String {
        let who = mon_nam(mon, locale);
        match (locale, flesh) {
            (Locale::En, true) => format!("The silver sears {} flesh!", s_suffix(&who)),
            (Locale::En, false) => format!("The silver sears {who}!"),
            (Locale::Uk, true) => format!("Срібло обпікає плоть {who}!"),
            (Locale::Uk, false) => format!("Срібло обпікає {who}!"),
        }
    }

    /// C `ohitmon` (mthrowu.c:430).
    pub fn ohitmon_seared(flesh: bool, locale: Locale) -> &'static str {
        match (locale, flesh) {
            (Locale::En, true) => "Its flesh is seared!",
            (Locale::En, false) => "It is seared!",
            (Locale::Uk, true) => "Його плоть обпечено!",
            (Locale::Uk, false) => "Його обпечено!",
        }
    }

    /// C `ohitmon` (mthrowu.c:436): acid on an acid-resistant monster.
    pub fn ohitmon_unaffected(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} is unaffected."),
            Locale::Uk => format!("{who} не зазнає шкоди."),
        }
    }

    /// C `ohitmon` (mthrowu.c:439): "The acid burns the newt!"
    pub fn ohitmon_acid_burns(mon: &MonsterView, locale: Locale) -> String {
        let who = mon_nam(mon, locale);
        match locale {
            Locale::En => format!("The acid burns {who}!"),
            Locale::Uk => format!("Кислота обпікає {who}!"),
        }
    }

    /// C `ohitmon` (mthrowu.c:441).
    pub fn ohitmon_it_is_burned(locale: Locale) -> &'static str {
        pick(locale, "It is burned!", "Його обпечено!")
    }

    /// C `ohitmon` (mthrowu.c:456): "The newt is killed!"
    pub fn ohitmon_dies(mon: &MonsterView, destroyed: bool, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match (locale, destroyed) {
            (Locale::En, true) => format!("{who} is destroyed!"),
            (Locale::En, false) => format!("{who} is killed!"),
            (Locale::Uk, true) => format!("{who} знищено!"),
            (Locale::Uk, false) => format!("{who} вбито!"),
        }
    }

    /// C `ohitmon` (mthrowu.c:480): "The newt is blinded by the venom."
    /// `what` is "venom", "pie" or the object's name.
    pub fn ohitmon_blinded(mon: &MonsterView, what: &str, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} is blinded by {}.", crate::grammar::the(what)),
            Locale::Uk => format!("{who} осліплює {what}."),
        }
    }

    /// C `ucatchgem` (mthrowu.c:516): the unicorn hero catches glass.
    pub fn ucatch_glass(gem: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You catch the {gem}."),
            Locale::Uk => format!("Ви ловите {gem}."),
        }
    }

    /// C `ucatchgem` (mthrowu.c:517).
    pub fn ucatch_junk(mon: &MonsterView, locale: Locale) -> String {
        let who = mon_nam(mon, locale);
        match locale {
            Locale::En => format!("You are not interested in {} junk.", s_suffix(&who)),
            Locale::Uk => format!("Вас не цікавить мотлох {who}."),
        }
    }

    /// C `ucatchgem` (mthrowu.c:521).
    pub fn ucatch_gift(mon: &MonsterView, locale: Locale) -> String {
        let who = mon_nam(mon, locale);
        match locale {
            Locale::En => format!(
                "You accept {} gift in the spirit in which it was intended.",
                s_suffix(&who)
            ),
            Locale::Uk => format!("Ви приймаєте дарунок {who} в тому дусі, в якому його зроблено."),
        }
    }

    /// C `ucatchgem` (mthrowu.c:522): `hold_another_object`'s line when the
    /// gem falls.
    pub fn ucatch_gem_drop(gem: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You catch, but drop, {gem}."),
            Locale::Uk => format!("Ви ловите, але впускаєте {gem}."),
        }
    }

    /// C `ucatchgem` (mthrowu.c:523): `hold_another_object`'s line before
    /// the inventory line.
    pub fn ucatch_gem_hold(locale: Locale) -> &'static str {
        pick(locale, "You catch:", "Ви ловите:")
    }

    /// C `u_catch_thrown_obj` (mthrowu.c:544): "You catch the dart!"
    pub fn ucatch_thrown(name: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You catch the {name}!"),
            Locale::Uk => format!("Ви ловите {name}!"),
        }
    }

    /// C `u_catch_thrown_obj` (mthrowu.c:545).
    pub fn ucatch_thrown_drop(name: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You catch, but drop, the {name}."),
            Locale::Uk => format!("Ви ловите, але впускаєте {name}."),
        }
    }

    /// C `m_throw` (mthrowu.c:625).
    pub fn mon_misfires(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} misfires!"),
            Locale::Uk => format!("{who} схибив!"),
        }
    }

    /// C `m_throw` (mthrowu.c:627): "The dagger slips as the orc throws it!"
    /// `slips` is `Tobjnam(obj, "slip")`.
    pub fn missile_slips(slips: &str, mon: &MonsterView, locale: Locale) -> String {
        let who = mon_nam(mon, locale);
        match locale {
            Locale::En => format!("{slips} as {who} throws it!"),
            Locale::Uk => format!("{slips}, коли {who} кидає!"),
        }
    }

    /// C `m_throw` (mthrowu.c:763).
    pub fn creamed(locale: Locale) -> &'static str {
        pick(
            locale,
            "Yecch!  You've been creamed.",
            "Фу!  Вас заляпано кремом.",
        )
    }

    /// C `m_throw` (mthrowu.c:765): the blind hero's face.
    pub fn sticky_face(locale: Locale) -> &'static str {
        pick(
            locale,
            "There's something sticky all over your face.",
            "Усе ваше обличчя в чомусь липкому.",
        )
    }

    /// C `m_throw` (mthrowu.c:774).
    pub fn venom_blinds(locale: Locale) -> &'static str {
        pick(locale, "The venom blinds you.", "Отрута засліплює вас.")
    }

    /// C `m_throw` (mthrowu.c:776): "Your eyes sting."
    pub fn eyes_sting(one_eye: bool, locale: Locale) -> &'static str {
        match (locale, one_eye) {
            (Locale::En, true) => "Your eye stings.",
            (Locale::En, false) => "Your eyes sting.",
            (Locale::Uk, true) => "Ваше око пече.",
            (Locale::Uk, false) => "Ваші очі печуть.",
        }
    }

    /// C `m_throw` (mthrowu.c:813): "The 2nd dart misses." `missile` is
    /// `mshot_xname`'s name.
    pub fn missile_misses_alone(missile: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{} misses.", cap_the(missile)),
            Locale::Uk => format!("{} не влучає.", capitalize_first(missile)),
        }
    }

    /// C `return_from_mtoss` (mthrowu.c:886): "The aklys returns to the
    /// orc's hand!" `returns` is `Tobjnam(obj, "return")`.
    pub fn returns_to_hand(
        returns: &str,
        mon: &MonsterView,
        hand: MonHand,
        locale: Locale,
    ) -> String {
        let who = mon_nam(mon, locale);
        match locale {
            Locale::En => format!("{returns} to {} {}!", s_suffix(&who), hand.en()),
            Locale::Uk => format!("{returns} назад до {who}!"),
        }
    }

    /// C `return_from_mtoss` (mthrowu.c:905).
    pub fn returns_landing(
        returns: &str,
        mon: &MonsterView,
        g: MonGender,
        locale: Locale,
    ) -> String {
        let who = mon_nam(mon, locale);
        let his = his(g, locale);
        match locale {
            Locale::En => format!("{returns} back to {who}, landing at {his} feet."),
            Locale::Uk => format!("{returns} назад до {who} і падає {his} до ніг."),
        }
    }

    /// C `return_from_mtoss` (mthrowu.c:910).
    /// `dreams` is C `Unaware`, the dream form of `You_hear`; C passes
    /// `Something`, capital.
    pub fn hear_land_near(dreams: bool, mon: &MonsterView, locale: Locale) -> String {
        let you = Messages::you_sense(Sense::Hear, dreams, false, locale);
        let who = mon_nam(mon, locale);
        match locale {
            Locale::En => format!("{you} Something land near {who}."),
            Locale::Uk => format!("{you}, як щось падає біля {who}."),
        }
    }

    /// C `return_from_mtoss` (mthrowu.c:915). `flies` is `Tobjnam(obj, "fly")`.
    pub fn flies_back_hitting(
        flies: &str,
        mon: &MonsterView,
        g: MonGender,
        locale: Locale,
    ) -> String {
        let who = mon_nam(mon, locale);
        let his = his(g, locale);
        match locale {
            Locale::En => format!("{flies} back toward {who}, hitting {his} arm!"),
            Locale::Uk => format!("{flies} назад до {who} і влучає {his} в руку!"),
        }
    }

    /// C `return_from_mtoss` (mthrowu.c:919).
    /// `dreams` is C `Unaware`, the dream form of `You_hear`.
    pub fn hear_thud(dreams: bool, mon: &MonsterView, locale: Locale) -> String {
        let you = Messages::you_sense(Sense::Hear, dreams, false, locale);
        let who = mon_nam(mon, locale);
        match locale {
            Locale::En => format!("{you} something hit {who} with a thud!"),
            Locale::Uk => format!("{you}, як щось глухо б'є {who}!"),
        }
    }

    /// C `return_from_mtoss` (mthrowu.c:930).
    /// `dreams` is C `Unaware`, the dream form of `You_hear`.
    pub fn hear_loud_snap(dreams: bool, locale: Locale) -> String {
        let you = Messages::you_sense(Sense::Hear, dreams, false, locale);
        format!("{you} {}!", pick(locale, "a loud snap", "гучний тріск"))
    }

    /// C `spitmm` (mthrowu.c:1023).
    pub fn dry_rattle(mon: &MonsterView, locale: Locale) -> String {
        let who = mon_nam(mon, locale);
        match locale {
            Locale::En => format!("A dry rattle comes from {} throat.", s_suffix(&who)),
            Locale::Uk => format!("З горла {who} чути сухе хрипіння."),
        }
    }

    /// C `spitmm` (mthrowu.c:1027).
    /// `dreams` is C `Unaware`, the dream form of `You_hear`.
    pub fn hear_dry_rattle(dreams: bool, locale: Locale) -> String {
        let you = Messages::you_sense(Sense::Hear, dreams, false, locale);
        let what = pick(locale, "a dry rattle nearby", "поблизу сухе хрипіння");
        format!("{you} {what}.")
    }

    /// C `spitmm` (mthrowu.c:1052).
    pub fn spits_venom(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} spits venom!"),
            Locale::Uk => format!("{who} плює отрутою!"),
        }
    }

    /// C `thrwmu` (mthrowu.c:1222): "The orc thrusts a spear." `verb` is
    /// `mswings_verb`'s, `onm` the polearm with its article.
    pub fn pole_strike(mon: &MonsterView, verb: &str, onm: &str, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        format!("{who} {verb} {onm}.")
    }
}
