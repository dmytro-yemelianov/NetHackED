//! The lines of the other touches (card G2): uhitm.c `mhitm_ad_tlpt`,
//! `_curs`, `_drin`, `_poly`, `_halu`, `_legs`, `_pest`, `m_slips_free`;
//! eat.c `eat_brains`, mhitm.c `mon_poly`, mhitu.c `diseasemu`, sit.c
//! `attrcurse`, weapon.c `drain_weapon_skill` and teleport.c `u_teleport_mon`.

use nethacked_types::Locale;

use crate::Messages;

/// C `attrcurse`'s lines (sit.c:652-752), by the case that took the
/// intrinsic: fire, teleportation, poison, telepathy, cold, invisibility,
/// see invisible, speed, stealth, protection, aggravation.
const ATTRCURSE: [(&str, &str); 11] = [
    ("You feel warmer.", "Вам тепліше."),
    ("You feel less jumpy.", "Ви вже не такі стрибучі."),
    ("You feel a little sick!", "Вам трохи млосно!"),
    ("Your senses fail!", "Ваші чуття згасають!"),
    ("You feel cooler.", "Вам прохолодніше."),
    ("You feel paranoid.", "Вас охоплює параноя."),
    ("", ""),
    ("You feel slower.", "Ви повільнішаєте."),
    ("You feel clumsy.", "Ви незграбнішаєте."),
    ("You feel vulnerable.", "Ви почуваєтеся вразливими."),
    (
        "You feel less attractive.",
        "Ви почуваєтеся менш привабливими.",
    ),
];

fn pick(locale: Locale, (en, uk): (&'static str, &'static str)) -> &'static str {
    match locale {
        Locale::En => en,
        Locale::Uk => uk,
    }
}

impl Messages {
    /// C `mhitm_ad_tlpt`, `_poly` and `_drin`: the touch does nothing;
    /// `who` is C's `Monnam(mdef)`, `None` for the hero. `what`: 0 "not
    /// affected" (uhitm.c:2868, 2890), 1 "not transformed" (3742, 3757),
    /// 2 "doesn't seem harmed" (3190, 3226).
    pub fn touch_fails(who: Option<&str>, what: usize, locale: Locale) -> String {
        let en = [
            ("You are not affected.", "is not affected."),
            ("You aren't transformed.", "is not transformed."),
            ("You don't seem harmed.", "doesn't seem harmed."),
        ];
        let uk = [
            ("Це на вас не діє.", "не зазнає впливу."),
            ("Ви не змінюєтеся.", "не змінюється."),
            ("Вам це, здається, не шкодить.", "здається, неушкоджений."),
        ];
        match (locale, who) {
            (Locale::En, None) => en[what].0.to_string(),
            (Locale::En, Some(m)) => format!("{m} {}", en[what].1),
            (Locale::Uk, None) => uk[what].0.to_string(),
            (Locale::Uk, Some(m)) => format!("{m} {}", uk[what].1),
        }
    }

    /// C `mhitm_ad_tlpt` (uhitm.c:2893): "Your position suddenly seems
    /// %suncertain!", "very " unless the hero controls her teleport.
    pub fn position_uncertain(very: bool, locale: Locale) -> String {
        match (locale, very) {
            (Locale::En, _) => {
                let v = if very { "very " } else { "" };
                format!("Your position suddenly seems {v}uncertain!")
            }
            (Locale::Uk, true) => "Ваше місце раптом здається дуже непевним!".into(),
            (Locale::Uk, false) => "Ваше місце раптом здається непевним!".into(),
        }
    }

    /// C `mhitm_ad_curs` (uhitm.c:3027, 3052, 3070): a clay golem loses its
    /// word; `whose` is C's `s_suffix(mon_nam(mdef))`, `None` for the hero.
    pub fn writing_vanishes(whose: Option<&str>, locale: Locale) -> String {
        match (locale, whose) {
            (Locale::En, None) => "Some writing vanishes from your head!".into(),
            (Locale::En, Some(w)) => format!("Some writing vanishes from {w} head!"),
            (Locale::Uk, None) => "З вашої голови зникає якийсь напис!".into(),
            (Locale::Uk, Some(w)) => format!("З голови {w} зникає якийсь напис!"),
        }
    }

    /// C `mhitm_ad_curs`: "You chuckle." (uhitm.c:3033) or "You have a
    /// strangely sad feeling for a moment, then it passes." (3080,
    /// `brief_feeling`); `what` 0, 1.
    pub fn curse_line(what: usize, locale: Locale) -> &'static str {
        let lines = [
            ("You chuckle.", "Ви хихочете."),
            (
                "You have a strangely sad feeling for a moment, then it passes.",
                "На мить вам стає незвично сумно, та це минає.",
            ),
        ];
        pick(locale, lines[what])
    }

    /// C `mhitm_ad_curs`'s `You_hear("laughter.")` (uhitm.c:3046, 3090)
    /// after the opening of `You_hear` (pline.c:441).
    pub fn hear_laughter(opening: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{opening} laughter."),
            Locale::Uk => format!("{opening} сміх."),
        }
    }

    /// C `mhitm_ad_drin` (uhitm.c:3198): the hero's tentacles meet a green
    /// slime.
    pub fn suck_in_slime(locale: Locale) -> &'static str {
        let line = (
            "You suck in some slime and don't feel very well.",
            "Ви всмоктуєте трохи слизу, і вам недобре.",
        );
        pick(locale, line)
    }

    /// C `mhitm_ad_drin`: a helmet blocks a brain drain. `None` attacker:
    /// the hero's ("%s %s blocks your attack to %s head.", uhitm.c:3208);
    /// `None` defender: hers ("Your %s blocks the attack to your head.",
    /// 3237); both: "%s helmet blocks %s attack to %s head." (3289).
    /// `mdef` and `magr` are C's `s_suffix(Monnam)`, `s_suffix(mon_nam)`.
    pub fn helmet_blocks(
        mdef: Option<&str>,
        magr: Option<&str>,
        (helm, his): (&str, &str),
        locale: Locale,
    ) -> String {
        match (locale, mdef, magr) {
            (Locale::En, Some(d), None) => format!("{d} {helm} blocks your attack to {his} head."),
            (Locale::En, None, _) => format!("Your {helm} blocks the attack to your head."),
            (Locale::En, Some(d), Some(a)) => {
                format!("{d} helmet blocks {a} attack to {his} head.")
            }
            (Locale::Uk, Some(d), None) => format!("{helm} ({d}) захищає голову від вашого удару."),
            (Locale::Uk, None, _) => format!("Ваш {helm} захищає вашу голову від удару."),
            (Locale::Uk, Some(d), Some(a)) => {
                format!("Шолом ({d}) захищає голову від удару ({a}).")
            }
        }
    }

    /// C `m_slips_free` (uhitm.c:2076): "You %s %s %s %s!"; `wrap` is
    /// `AD_WRAP`, `whose` C's `s_suffix(mon_nam(mdef))`, `what` the
    /// garment.
    pub fn you_slip_free(
        wrap: bool,
        whose: &str,
        greased: bool,
        what: &str,
        locale: Locale,
    ) -> String {
        match locale {
            Locale::En => {
                let verb = if wrap {
                    "slip off of"
                } else {
                    "grab, but cannot hold onto"
                };
                let how = if greased { "greased" } else { "slippery" };
                format!("You {verb} {whose} {how} {what}!")
            }
            Locale::Uk => {
                let how = if greased {
                    "змащений"
                } else {
                    "слизький"
                };
                format!("Ви не можете втримати {how} {what} ({whose})!")
            }
        }
    }

    /// C `eat_brains` (eat.c:621-743). `whose` is "Your"'s owner: `None`
    /// for the hero, else C's `s_suffix(Monnam(mdef))`. `what`: 0 "brain
    /// is unharmed.", 1 "brain is eaten!", 2 "last thought fades away"
    /// (the hero's ends in ".", a monster's in "...").
    pub fn brain_line(whose: Option<&str>, what: usize, locale: Locale) -> String {
        let en = [
            "brain is unharmed.",
            "brain is eaten!",
            "last thought fades away",
        ];
        let uk = [
            "мозок неушкоджений.",
            "мозок з'їдено!",
            "остання думка згасає",
        ];
        let end = if whose.is_some() { "..." } else { "." };
        let end = if what == 2 { end } else { "" };
        match (locale, whose) {
            (Locale::En, None) => format!("Your {}{end}", en[what]),
            (Locale::En, Some(w)) => format!("{w} {}{end}", en[what]),
            (Locale::Uk, None) => format!("Ваш {}{end}", uk[what]),
            (Locale::Uk, Some(w)) => format!("{w}: {}{end}", uk[what]),
        }
    }

    /// C `eat_brains` (eat.c:625): "You eat %s brain!".
    pub fn you_eat_brain(whose: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You eat {whose} brain!"),
            Locale::Uk => format!("Ви з'їдаєте мозок ({whose})!"),
        }
    }

    /// C `eat_brains`: 0 "You have a sad thought for a moment, then it
    /// passes." (eat.c:653), 1 "Ingesting that is fatal." (669), 2
    /// "Unfortunately your brain is still gone." (706), 3 "You feel like a
    /// scarecrow." (719).
    pub fn brain_aside(what: usize, locale: Locale) -> &'static str {
        let lines = [
            (
                "You have a sad thought for a moment, then it passes.",
                "На мить вас огортає сумна думка, та це минає.",
            ),
            ("Ingesting that is fatal.", "Ковтати таке смертельно."),
            (
                "Unfortunately your brain is still gone.",
                "На жаль, мозку у вас досі немає.",
            ),
            ("You feel like a scarecrow.", "Ви почуваєтеся опудалом."),
        ];
        pick(locale, lines[what])
    }

    /// C `eat_brains` (eat.c:665, 731): "%s doesn't notice.".
    pub fn doesnt_notice(who: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{who} doesn't notice."),
            Locale::Uk => format!("{who} нічого не помічає."),
        }
    }

    /// C `drain_weapon_skill` (weapon.c:1511): "You forget %syour training
    /// in %s.", "some of " while the skill stays Basic or better.
    pub fn forget_training(some: bool, skill: &str, locale: Locale) -> String {
        match (locale, some) {
            (Locale::En, _) => {
                let some = if some { "some of " } else { "" };
                format!("You forget {some}your training in {skill}.")
            }
            (Locale::Uk, true) => format!("Ви забуваєте частину навичок: {skill}."),
            (Locale::Uk, false) => format!("Ви забуваєте свої навички: {skill}."),
        }
    }

    /// C `mon_poly` on the hero (mhitm.c:1135-1141): 0 "You are subjected
    /// to a freakish metamorphosis.", 1 "You feel an unnatural urge coming
    /// on.", 2 "You feel a natural urge coming on.".
    pub fn hero_metamorphosis(what: usize, locale: Locale) -> &'static str {
        let lines = [
            (
                "You are subjected to a freakish metamorphosis.",
                "Вас спіткала химерна метаморфоза.",
            ),
            (
                "You feel an unnatural urge coming on.",
                "Вас охоплює неприродний потяг.",
            ),
            (
                "You feel a natural urge coming on.",
                "Вас охоплює природний потяг.",
            ),
        ];
        pick(locale, lines[what])
    }

    /// C `mon_poly` (mhitm.c:1163): "%s shudders!".
    pub fn mon_shudders(before: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{before} shudders!"),
            Locale::Uk => format!("{before} здригається!"),
        }
    }

    /// C `mon_poly` (mhitm.c:1180, 1186): `new` the new form when seen
    /// ("%s%s%s turns into %s.", the freakish words when `verbosely`),
    /// else "%s undergoes a freakish metamorphosis%s." (" and disappears"
    /// when `was_seen`).
    pub fn mon_metamorphosis(
        before: &str,
        new: Option<&str>,
        (verbosely, was_seen): (bool, bool),
        locale: Locale,
    ) -> String {
        let freaky = " undergoes a freakish metamorphosis";
        match (locale, new) {
            (Locale::En, Some(n)) if verbosely => format!("{before}{freaky} and turns into {n}."),
            (Locale::En, Some(n)) => format!("{before} turns into {n}."),
            (Locale::En, None) => {
                let gone = if was_seen { " and disappears" } else { "" };
                format!("{before}{freaky}{gone}.")
            }
            (Locale::Uk, Some(n)) => format!("{before} обертається на: {n}."),
            (Locale::Uk, None) if was_seen => format!("{before} химерно змінюється і зникає."),
            (Locale::Uk, None) => format!("{before} химерно змінюється."),
        }
    }

    /// C `mhitm_ad_halu` (uhitm.c:3914): "%s looks %sconfused.".
    pub fn looks_confused(who: &str, more: bool, locale: Locale) -> String {
        match (locale, more) {
            (Locale::En, _) => {
                let more = if more { "more " } else { "" };
                format!("{who} looks {more}confused.")
            }
            (Locale::Uk, true) => format!("{who} здається ще більш спантеличеним."),
            (Locale::Uk, false) => format!("{who} здається спантеличеним."),
        }
    }

    /// C `mhitm_ad_legs` (uhitm.c:4451-4473), by `how`: 0 tries to reach,
    /// 1 nuzzles, 2 pricks the exposed part, 3 pricks through the boot, 4
    /// scratches the boot, 5 pricks; `side` "right" or "left", `leg` C's
    /// `body_part(LEG)`.
    pub fn leg_hit(how: usize, who: &str, (side, leg): (&str, &str), locale: Locale) -> String {
        match (locale, how) {
            (Locale::En, 0) => format!("{who} tries to reach your {side} {leg}!"),
            (Locale::En, 1) => format!("{who} nuzzles against your {side} {leg}!"),
            (Locale::En, 2) => format!("{who} pricks the exposed part of your {side} {leg}!"),
            (Locale::En, 3) => format!("{who} pricks through your {side} boot!"),
            (Locale::En, 4) => format!("{who} scratches your {side} boot!"),
            (Locale::En, _) => format!("{who} pricks your {side} {leg}!"),
            (Locale::Uk, 0) => format!("{who} намагається дістати вашу ногу ({side})!"),
            (Locale::Uk, 1) => format!("{who} притуляється до вашої ноги ({side})!"),
            (Locale::Uk, 2) => format!("{who} коле відкриту частину вашої ноги ({side})!"),
            (Locale::Uk, 3) => format!("{who} коле крізь ваш чобіт ({side})!"),
            (Locale::Uk, 4) => format!("{who} дряпає ваш чобіт ({side})!"),
            (Locale::Uk, _) => format!("{who} коле вашу ногу ({side})!"),
        }
    }

    /// C `heal_legs` (do.c:2468): "Your %s %s better.", all the `leg`s of
    /// her form when both were wounded.
    pub fn legs_feel_better(leg: &str, both: bool, locale: Locale) -> String {
        match (locale, both) {
            (Locale::En, true) => format!("Your {} feel better.", crate::makeplural(leg)),
            (Locale::En, false) => format!("Your {leg} feels better."),
            (Locale::Uk, true) => "Вашим ногам краще.".to_string(),
            (Locale::Uk, false) => "Вашій нозі краще.".to_string(),
        }
    }

    /// C `mhitm_ad_pest` (uhitm.c:3822): "%s reaches out, and you feel
    /// fever and chills.".
    pub fn fever_and_chills(who: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{who} reaches out, and you feel fever and chills."),
            Locale::Uk => format!("{who} простягає руку, і вас охоплює гарячка й озноб."),
        }
    }

    /// C `diseasemu` (mhitu.c:1036): "You feel a slight illness.".
    pub fn slight_illness(locale: Locale) -> &'static str {
        pick(
            locale,
            ("You feel a slight illness.", "Вам трохи нездужається."),
        )
    }

    /// C `attrcurse`'s line of `case` (1..=11, sit.c:652-752); case 7's
    /// "You %s!" reads `Hallucination`.
    pub fn attrcurse_line(case: usize, halluc: bool, locale: Locale) -> &'static str {
        match (case, locale, halluc) {
            (7, Locale::En, true) => "You tawt you taw a puttie tat!",
            (7, Locale::En, false) => "You thought you saw something!",
            (7, Locale::Uk, true) => "Вам здалося, що ви бачили кицю!",
            (7, Locale::Uk, false) => "Вам здалося, що ви щось бачили!",
            _ => pick(locale, ATTRCURSE[case - 1]),
        }
    }

    /// C `u_teleport_mon` (teleport.c:2271-2280): 0 "A mysterious force
    /// prevents you teleporting %s!" (`mon_nam`), 1 "%s resists your
    /// magic!" (`Monnam`), 2 "You are no longer inside %s!" (`mon_nam`).
    pub fn teleport_mon_fails(what: usize, who: &str, locale: Locale) -> String {
        match (locale, what) {
            (Locale::En, 0) => format!("A mysterious force prevents you teleporting {who}!"),
            (Locale::En, 1) => format!("{who} resists your magic!"),
            (Locale::En, _) => format!("You are no longer inside {who}!"),
            (Locale::Uk, 0) => format!("Таємнича сила не дає вам телепортувати: {who}!"),
            (Locale::Uk, 1) => format!("{who} опирається вашій магії!"),
            (Locale::Uk, _) => format!("Ви вже не всередині: {who}!"),
        }
    }
}
