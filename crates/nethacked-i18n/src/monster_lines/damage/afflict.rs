//! The lines of the body and its afflictions (M5b D2): C uhitm.c
//! `mhitm_ad_drst` to `mhitm_ad_deth` and `mhitm_really_poison`, potion.c
//! `make_sick`, timeout.c's stoning, sliming and sickness dialogues and
//! timers, mon.c `mon_to_stone` and `monstone`.

use nethacked_types::Locale;

use crate::grammar::s_suffix;
use crate::monnam::{mon_nam, monnam_cap, MonsterView};
use crate::Messages;

/// How a poison attack was delivered (C mhitu.c `mpoisons_subj`), in Ukrainian.
fn subj_uk(subj: &str) -> &str {
    match subj {
        "weapon" => "зброя",
        "attack" => "атака",
        "contact" => "дотик",
        "gaze" => "погляд",
        "bite" => "укус",
        _ => "жало",
    }
}

impl Messages {
    /// C mhitm_really_poison (uhitm.c:3108): "The kobold's weapon was poisoned!"
    pub fn mon_attack_poisoned(magr: &MonsterView, subj: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!(
                "{} {subj} was poisoned!",
                s_suffix(&monnam_cap(magr, locale))
            ),
            Locale::Uk => format!("{}: {} отруйна!", monnam_cap(magr, locale), subj_uk(subj)),
        }
    }

    /// C mhitm_ad_drst (uhitm.c:3132): "Your bite was poisoned!"
    pub fn your_attack_poisoned(subj: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Your {subj} was poisoned!"),
            Locale::Uk => format!("Ваша {} отруйна!", subj_uk(subj)),
        }
    }

    /// C mhitm_ad_drst, mhitm_really_poison (uhitm.c:3112, :3134).
    pub fn poison_doesnt_affect(mdef: &MonsterView, locale: Locale) -> String {
        match locale {
            Locale::En => format!(
                "The poison doesn't seem to affect {}.",
                mon_nam(mdef, locale)
            ),
            Locale::Uk => format!("Отрута, здається, не діє на {}.", mon_nam(mdef, locale)),
        }
    }

    /// C uhitm.c:3117 "The poison was deadly...", :3137 "Your poison was deadly...".
    pub fn poison_was_deadly(yours: bool, locale: Locale) -> &'static str {
        match (locale, yours) {
            (Locale::En, false) => "The poison was deadly...",
            (Locale::En, true) => "Your poison was deadly...",
            (Locale::Uk, false) => "Отрута була смертельною...",
            (Locale::Uk, true) => "Ваша отрута була смертельною...",
        }
    }

    /// C mhitm_ad_drli (uhitm.c:2455, :2500): "The gnome becomes weaker!"
    pub fn becomes_weaker(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} becomes weaker!"),
            Locale::Uk => format!("{who} слабшає!"),
        }
    }

    /// C mhitm_ad_drli (uhitm.c:2469): "The gnome dies!", "The golem expires!"
    pub fn drained_to_death(mon: &MonsterView, nonliving: bool, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match (locale, nonliving) {
            (Locale::En, true) => format!("{who} expires!"),
            (Locale::En, false) => format!("{who} dies!"),
            (Locale::Uk, true) => format!("{who} розпадається!"),
            (Locale::Uk, false) => format!("{who} помирає!"),
        }
    }

    /// C mhitm_ad_blnd (uhitm.c:2968, :2996-3000): "The gnome is blinded.",
    /// or "The gnome is blinded by the Archon's radiance."
    pub fn mon_is_blinded(
        mon: &MonsterView,
        radiance_of: Option<&MonsterView>,
        locale: Locale,
    ) -> String {
        let who = monnam_cap(mon, locale);
        let by = radiance_of.map(|m| s_suffix(&mon_nam(m, locale)));
        match (locale, by) {
            (Locale::En, None) => format!("{who} is blinded."),
            (Locale::En, Some(by)) => format!("{who} is blinded by {by} radiance."),
            (Locale::Uk, None) => format!("{who} осліплює."),
            (Locale::Uk, Some(_)) => format!(
                "{who} осліплює сяйво {}.",
                mon_nam(radiance_of.expect("some"), locale)
            ),
        }
    }

    /// C `Your1(vision_clears)` (decl.c:49): "Your vision quickly clears."
    pub fn vision_quickly_clears(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Your vision quickly clears.",
            Locale::Uk => "Ваш зір швидко прояснюється.",
        }
    }

    /// C mhitm_ad_plys (uhitm.c:3440): "The gnome is frozen by you!"
    pub fn frozen_by_you(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} is frozen by you!"),
            Locale::Uk => format!("Ви заморожуєте: {who}!"),
        }
    }

    /// C mhitm_ad_plys (uhitm.c:3471): "The gnome is frozen by the jackal."
    pub fn mon_frozen_by(mdef: &MonsterView, magr: &MonsterView, locale: Locale) -> String {
        let (who, by) = (monnam_cap(mdef, locale), mon_nam(magr, locale));
        match locale {
            Locale::En => format!("{who} is frozen by {by}."),
            Locale::Uk => format!("{who} заморожено ({by})."),
        }
    }

    /// C mhitm_ad_slee (uhitm.c:3489): "The gnome is put to sleep by you!"
    pub fn put_to_sleep_by_you(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} is put to sleep by you!"),
            Locale::Uk => format!("Ви присипляєте: {who}!"),
        }
    }

    /// C mhitm_ad_slee (uhitm.c:3504): "You are put to sleep!"
    pub fn you_are_put_to_sleep(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You are put to sleep!",
            Locale::Uk => "Вас присипляє!",
        }
    }

    /// C mhitm_ad_slee (uhitm.c:3516): "The gnome is put to sleep by the jackal."
    pub fn mon_put_to_sleep_by(mdef: &MonsterView, magr: &MonsterView, locale: Locale) -> String {
        let (who, by) = (monnam_cap(mdef, locale), mon_nam(magr, locale));
        match locale {
            Locale::En => format!("{who} is put to sleep by {by}."),
            Locale::Uk => format!("{who} засинає ({by})."),
        }
    }

    /// C mhitm_ad_slim (uhitm.c:3541): "You turn the gnome into slime."
    pub fn you_turn_into_slime(mon: &MonsterView, locale: Locale) -> String {
        let who = mon_nam(mon, locale);
        match locale {
            Locale::En => format!("You turn {who} into slime."),
            Locale::Uk => format!("Ви перетворюєте {who} на слиз."),
        }
    }

    /// C mhitm_ad_slim's mhitu lines (uhitm.c:3558-3574), in its order:
    /// "You escape harm.", "The slime burns away!", "You are unaffected.",
    /// "You don't feel very well.", "Yuck!".
    pub fn slime_touch(line: u8, locale: Locale) -> &'static str {
        match (locale, line) {
            (Locale::En, 0) => "You escape harm.",
            (Locale::En, 1) => "The slime burns away!",
            (Locale::En, 2) => "You are unaffected.",
            (Locale::En, 3) => "You don't feel very well.",
            (Locale::En, _) => "Yuck!",
            (Locale::Uk, 0) => "Ви уникаєте шкоди.",
            (Locale::Uk, 1) => "Слиз згорає!",
            (Locale::Uk, 2) => "На вас це не діє.",
            (Locale::Uk, 3) => "Ви почуваєтеся не дуже добре.",
            (Locale::Uk, _) => "Фе!",
        }
    }

    /// C mhitm_ad_slow (uhitm.c:3669, :3684): "The gnome slows down."
    pub fn mon_slows_down(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} slows down."),
            Locale::Uk => format!("{who} сповільнюється."),
        }
    }

    /// C mhitm_ad_conf (uhitm.c:3698, :3721): "The gnome looks confused."
    pub fn mon_looks_confused(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} looks confused."),
            Locale::Uk => format!("{who} виглядає збентеженим."),
        }
    }

    /// C mhitm_ad_conf (uhitm.c:3707, :3709).
    pub fn getting_confused(more: bool, locale: Locale) -> &'static str {
        match (locale, more) {
            (Locale::En, true) => "You are getting even more confused.",
            (Locale::En, false) => "You are getting confused.",
            (Locale::Uk, true) => "Ви ще більше збентежені.",
            (Locale::Uk, false) => "Ви збентежені.",
        }
    }

    /// C mhitm_ad_ston (uhitm.c:4218): `You_hear("a cough from %s!")`;
    /// `hear` is You_hear's opening.
    pub fn hear_a_cough(hear: &str, mon: &MonsterView, locale: Locale) -> String {
        let who = mon_nam(mon, locale);
        match locale {
            Locale::En => format!("{hear} a cough from {who}!"),
            Locale::Uk => format!("{hear} кашель ({who})!"),
        }
    }

    /// C mhitm_ad_ston (uhitm.c:4222): `You_hear("hissing.")`.
    pub fn hear_hissing(hear: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{hear} hissing."),
            Locale::Uk => format!("{hear} шипіння."),
        }
    }

    /// C mhitm_ad_ston (uhitm.c:4226): "You hear the cockatrice's hissing!"
    pub fn hear_mon_hissing(hear: &str, mon: &MonsterView, locale: Locale) -> String {
        let who = mon_nam(mon, locale);
        match locale {
            Locale::En => format!("{hear} {} hissing!", s_suffix(&who)),
            Locale::Uk => format!("{hear} шипіння ({who})!"),
        }
    }

    /// C mhitm_ad_ston (uhitm.c:4223, :4228): "%s appears to be blowing you
    /// a kiss..." (`kiss`), else "%s seems to grimace."
    pub fn cockatrice_face(mon: &MonsterView, kiss: bool, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match (locale, kiss) {
            (Locale::En, true) => format!("{who} appears to be blowing you a kiss..."),
            (Locale::En, false) => format!("{who} seems to grimace."),
            (Locale::Uk, true) => format!("{who}, здається, посилає вам повітряний поцілунок..."),
            (Locale::Uk, false) => format!("{who}, здається, кривиться."),
        }
    }

    /// C mhitm_ad_stun (uhitm.c:4397, :4415): "The gnome staggers for a
    /// moment."; `verb` is `makeplural(stagger(pd, "stagger"))`.
    pub fn staggers_for_a_moment(mon: &MonsterView, verb: &str, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} {verb} for a moment."),
            Locale::Uk => format!("{who} на мить {verb}."),
        }
    }

    /// C make_sick (potion.c:154-172), in its order: "You feel deathly
    /// sick.", "You feel much worse.", "You feel even worse.", "You feel
    /// somewhat better.", "You feel cured.  What a relief!".
    pub fn sick_line(line: u8, locale: Locale) -> &'static str {
        match (locale, line) {
            (Locale::En, 0) => "You feel deathly sick.",
            (Locale::En, 1) => "You feel much worse.",
            (Locale::En, 2) => "You feel even worse.",
            (Locale::En, 3) => "You feel somewhat better.",
            (Locale::En, _) => "You feel cured.  What a relief!",
            (Locale::Uk, 0) => "Ви почуваєтеся смертельно хворими.",
            (Locale::Uk, 1) => "Вам набагато гірше.",
            (Locale::Uk, 2) => "Вам ще гірше.",
            (Locale::Uk, 3) => "Вам трохи краще.",
            (Locale::Uk, _) => "Ви вилікувані.  Яке полегшення!",
        }
    }

    /// C `stoned_texts[SIZE - i]` (timeout.c:128), `i` 1 to 5, with
    /// "limbs" made "extremities" for a form without limbs.
    pub fn stoned_text(i: i64, extremities: bool, locale: Locale) -> String {
        let t = match (locale, i) {
            (Locale::En, 5) => "You are slowing down.",
            (Locale::En, 4) => "Your limbs are stiffening.",
            (Locale::En, 3) => "Your limbs have turned to stone.",
            (Locale::En, 2) => "You have turned to stone.",
            (Locale::En, _) => "You are a statue.",
            (Locale::Uk, 5) => "Ви сповільнюєтеся.",
            (Locale::Uk, 4) => "Ваші кінцівки дерев'яніють.",
            (Locale::Uk, 3) => "Ваші кінцівки обернулися на камінь.",
            (Locale::Uk, 2) => "Ви обернулися на камінь.",
            (Locale::Uk, _) => "Ви — статуя.",
        };
        match (locale, extremities) {
            (Locale::En, true) => t.replacen("limbs", "extremities", 1),
            _ => t.to_string(),
        }
    }

    /// C `slime_texts[SIZE - i - 1]` (timeout.c:380), `i` 0 to 4; `what`
    /// fills its "%s": a colour for i 4, `an(...)` for i 1 and 0.
    pub fn slime_text(i: i64, what: &str, extremities: bool, locale: Locale) -> String {
        let t = match (locale, i) {
            (Locale::En, 4) => format!("You are turning a little {what}."),
            (Locale::En, 3) => "Your limbs are getting oozy.".to_string(),
            (Locale::En, 2) => "Your skin begins to peel away.".to_string(),
            (Locale::En, 1) => format!("You are turning into {what}."),
            (Locale::En, _) => format!("You have become {what}."),
            (Locale::Uk, 4) => format!("Ви трохи {what}."),
            (Locale::Uk, 3) => "Ваші кінцівки стають слизькими.".to_string(),
            (Locale::Uk, 2) => "Ваша шкіра починає злазити.".to_string(),
            (Locale::Uk, 1) => format!("Ви перетворюєтеся на {what}."),
            (Locale::Uk, _) => format!("Ви стали: {what}."),
        };
        match (locale, extremities) {
            (Locale::En, true) => t.replacen("limbs", "extremities", 1),
            _ => t,
        }
    }

    /// The colour of slime_dialogue's first line (C `hcolor(NH_GREEN)`).
    pub fn slime_green(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "green",
            Locale::Uk => "зеленієте",
        }
    }

    /// C slime_dialogue's "green slime", before `an()`.
    pub fn green_slime(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "green slime",
            Locale::Uk => "зелений слиз",
        }
    }

    /// C `sickness_texts[SIZE - i]` (timeout.c:316), `i` 1 to 3; "illness"
    /// is "sickness" for food poisoning (`food`); `inviting` is the
    /// hallucinated "  She is inviting you in." after "Death's door".
    pub fn sickness_text(i: i64, food: bool, inviting: Option<&str>, locale: Locale) -> String {
        let t = match (locale, i) {
            (Locale::En, 3) => "Your illness feels worse.",
            (Locale::En, 2) => "Your illness is severe.",
            (Locale::En, _) => "You are at Death's door.",
            (Locale::Uk, 3) => "Ваша хвороба посилюється.",
            (Locale::Uk, 2) => "Ваша хвороба тяжка.",
            (Locale::Uk, _) => "Ви на порозі смерті.",
        };
        let mut t = match (locale, food) {
            (Locale::En, true) => t.replacen("illness", "sickness", 1),
            _ => t.to_string(),
        };
        if let (1, Some(pronoun)) = (i, inviting) {
            match locale {
                Locale::En => t.push_str(&format!("  {pronoun} inviting you in.")),
                Locale::Uk => t.push_str(&format!("  {pronoun} запрошує вас усередину.")),
            }
        }
        t
    }

    /// C nh_timeout's SICK case (timeout.c:697, :703).
    pub fn illness_ends(die: bool, locale: Locale) -> &'static str {
        match (locale, die) {
            (Locale::En, false) => "You have recovered from your illness.",
            (Locale::En, true) => "You die from your illness.",
            (Locale::Uk, false) => "Ви одужали від хвороби.",
            (Locale::Uk, true) => "Ви помираєте від хвороби.",
        }
    }

    /// C mon_to_stone (mon.c:3753): "The flesh golem solidifies..."
    pub fn solidifies(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} solidifies..."),
            Locale::Uk => format!("{who} твердне..."),
        }
    }

    /// C mon_to_stone (mon.c:3756): "Now it's a stone golem."
    pub fn now_its(an_name: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Now it's {an_name}."),
            Locale::Uk => format!("Тепер це {an_name}."),
        }
    }

    /// C mon_to_stone (mon.c:3759).
    pub fn returns_to_normal(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "... and returns to normal.",
            Locale::Uk => "... і повертається до звичного стану.",
        }
    }

    /// C burn_away_slime (timeout.c:452).
    pub fn slime_burned_away(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "The slime that covers you is burned away!",
            Locale::Uk => "Слиз, що вкриває вас, згорає!",
        }
    }

    /// C diseasemu (mhitu.c:1036): "You feel a slight illness."
    pub fn slight_illness(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You feel a slight illness.",
            Locale::Uk => "Ви відчуваєте легке нездужання.",
        }
    }

    /// C make_stunned (potion.c:124): "You stagger..."; `verb` is
    /// `stagger(youmonst.data, "stagger")`.
    pub fn you_stagger(verb: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You {verb}..."),
            Locale::Uk => "Вас хитає...".to_string(),
        }
    }
}
