//! Engraving (C engrave.c): what stops her, what the implement does, the
//! questions and the work itself.

mod lines;

use nethacked_types::Locale;

use crate::grammar::otense;
use crate::Messages;

use lines::on_uk;
pub use lines::{EngraveLine, WandWrites};

/// C `engr_type` as the lines tell it apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Script {
    Dust,
    Engrave,
    Burn,
    Mark,
    Blood,
    Headstone,
}

pub(super) fn tr(locale: Locale, en: String, uk: String) -> String {
    match locale {
        Locale::En => en,
        Locale::Uk => uk,
    }
}

/// C `everb`, and in Ukrainian the verb and the place together.
fn everb(script: Script, adding: bool, frosted: bool) -> &'static str {
    match (script, adding) {
        (Script::Dust, false) => "write in",
        (Script::Dust, true) => "add to the writing in",
        (Script::Headstone, false) => "engrave on",
        (Script::Headstone, true) => "add to the epitaph on",
        (Script::Engrave, false) => "engrave in",
        (Script::Engrave, true) => "add to the engraving in",
        (Script::Burn, false) if frosted => "melt into",
        (Script::Burn, true) if frosted => "add to the text melted into",
        (Script::Burn, false) => "burn into",
        (Script::Burn, true) => "add to the text burned into",
        (Script::Mark, false) => "scribble on",
        (Script::Mark, true) => "add to the graffiti on",
        (Script::Blood, false) => "scrawl on",
        (Script::Blood, true) => "add to the scrawl on",
    }
}

/// The infinitive and "you ..." of [`everb`].
fn everb_uk(script: Script, adding: bool, frosted: bool) -> (&'static str, &'static str) {
    if adding {
        return ("дописати до напису", "дописуєте до напису");
    }
    match script {
        Script::Dust => ("написати", "пишете"),
        Script::Headstone | Script::Engrave => ("вирізьбити", "різьбите"),
        Script::Burn if frosted => ("витопити", "витоплюєте"),
        Script::Burn => ("випалити", "випалюєте"),
        Script::Mark => ("намалювати", "малюєте"),
        Script::Blood => ("надряпати", "дряпаєте"),
    }
}

impl Messages {
    /// C zap.c `zappable`: a wand without a charge gives one more.
    pub fn wrest_last_charge(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You wrest one last charge from the worn-out wand.",
            Locale::Uk => "Ви витискаєте зі зношеної палички останній заряд.",
        }
    }

    /// C `wand_explode(obj, 0)`; `whose` is `Yname2`.
    pub fn wand_suddenly_explodes(whose: &str, locale: Locale) -> String {
        tr(
            locale,
            format!("{whose} suddenly explodes!"),
            format!("{whose} раптово вибухає!"),
        )
    }

    pub fn cant_write_on(surface: &str, locale: Locale) -> String {
        tr(
            locale,
            format!("You can't write on the {surface}!"),
            format!("Писати {} не можна!", on_uk(surface)),
        )
    }

    /// `doengrave`'s name of her fingers: "your fingertip".
    pub fn your_fingertip(finger: &str, locale: Locale) -> String {
        tr(locale, format!("your {finger}"), "ваш кінчик пальця".into())
    }

    pub fn no_free_hand_to_write(hand: &str, locale: Locale) -> String {
        tr(
            locale,
            format!("You have no free {hand} to write with!"),
            "Вам нічим писати: немає вільної руки!".into(),
        )
    }

    /// The jello: `whom` is `mon_nam`, `writer` the implement.
    pub fn tickle_with(whom: &str, writer: &str, locale: Locale) -> String {
        tr(
            locale,
            format!("You tickle {whom} with {writer}."),
            format!("Ви лоскочете ({writer}): {whom}."),
        )
    }

    pub fn gesture_with_wand(surface: &str, locale: Locale) -> String {
        tr(
            locale,
            format!("You gesture, with your wand, towards the {surface} below you."),
            format!(
                "Ви махаєте паличкою над тим, що під вами: {}.",
                on_uk(surface)
            ),
        )
    }

    pub fn wand_tip_cant_reach(what: &str, locale: Locale) -> String {
        let en = "The wand does nothing more, and the tip of the wand can't reach the";
        tr(
            locale,
            format!("{en} {what}."),
            format!(
                "Паличка більше нічого не робить, а її кінчик не дістає до {}.",
                super::dig::reach_uk(what)
            ),
        )
    }

    pub fn motion_towards_altar(writer: &str, locale: Locale) -> String {
        tr(
            locale,
            format!("You make a motion towards the altar with {writer}."),
            format!("Ви робите рух у бік вівтаря ({writer})."),
        )
    }

    pub fn small_smudge(surface: &str, locale: Locale) -> String {
        tr(
            locale,
            format!("You would only make a small smudge on the {surface}."),
            format!("Ви лише залишили б {} маленьку пляму.", on_uk(surface)),
        )
    }

    pub fn engraving_vanishes(surface: &str, locale: Locale) -> String {
        tr(
            locale,
            format!("The engraving on the {surface} vanishes!"),
            format!("Напис {} зникає!", on_uk(surface)),
        )
    }

    pub fn engraving_now_reads(text: &str, locale: Locale) -> String {
        tr(
            locale,
            format!("The engraving now reads: \"{text}\"."),
            format!("Тепер напис такий: \"{text}\"."),
        )
    }

    /// "This maple wand is a wand of fire!"; `kind` is "fire".
    pub fn this_wand_is(xname: &str, kind: &str, locale: Locale) -> String {
        let uk = match kind {
            "digging" => "паличка копання",
            "fire" => "паличка вогню",
            _ => "паличка блискавки",
        };
        tr(
            locale,
            format!("This {xname} is a wand of {kind}!"),
            format!("{} \u{2014} це {uk}!", crate::capitalize_first(xname)),
        )
    }

    /// `whose` is `Yname2`; `frosted` stands on ice.
    pub fn would_get_dirty(whose: &str, frosted: bool, locale: Locale) -> String {
        let (en, uk) = match frosted {
            true => ("all frosty", "вкриється інеєм"),
            false => ("too dirty", "забрудниться"),
        };
        tr(
            locale,
            format!("{whose} would get {en}."),
            format!("{whose}: усе це {uk}."),
        )
    }

    pub fn can_only_scratch(whose: &str, surface: &str, locale: Locale) -> String {
        tr(
            locale,
            format!("{whose} can only scratch the {surface}."),
            format!("{whose}: {} лишаться самі подряпини.", on_uk(surface)),
        )
    }

    /// `who` is `Yobjnam2(obj, "are")`, without its verb.
    pub fn too_dull_to_engrave(who: &str, plural: bool, locale: Locale) -> String {
        tr(
            locale,
            format!("{who} {} too dull for engraving.", otense(plural, "are")),
            format!("{who}: надто тупе лезо, щоб різьбити."),
        )
    }

    pub fn gets_dusty(who: &str, plural: bool, frosted: bool, locale: Locale) -> String {
        let (en, uk) = match frosted {
            true => ("frosty", "іній"),
            false => ("dusty", "пил"),
        };
        tr(
            locale,
            format!("{who} {} {en}.", otense(plural, "get")),
            format!("{who}: налипає {uk}."),
        )
    }

    pub fn cant_wipe_out_engraving(whose: &str, locale: Locale) -> String {
        tr(
            locale,
            format!("{whose} can't wipe out this engraving."),
            format!("{whose}: цього напису не стерти."),
        )
    }

    /// `the` is `The(xname)` of a wand that is no more.
    pub fn wand_becomes_dust(the: &str, blind: bool, locale: Locale) -> String {
        let (en, uk) = match blind {
            true => ("", ""),
            false => ("glows violently, then ", "шалено спалахує й "),
        };
        tr(
            locale,
            format!("{the} {en}turns to dust."),
            format!("{the} {uk}розсипається на порох."),
        )
    }

    pub fn nowhere_with_your_dust(frosted: bool, locale: Locale) -> String {
        let (en, uk) = match frosted {
            true => ("frost", "на інеї"),
            false => ("dust", "у пилу"),
        };
        tr(
            locale,
            format!(
                "You are not going to get anywhere trying to write in the {en} with your dust."
            ),
            format!("Ви нічого не доб'єтеся, пишучи {uk} цим порохом."),
        )
    }

    pub fn wipe_out_the_message(script: Script, frosted: bool, locale: Locale) -> String {
        let (en, uk) = match (script, frosted) {
            (Script::Dust, true) => ("written in the frost", "на інеї"),
            (Script::Dust, false) => ("written in the dust", "у пилу"),
            (Script::Blood, _) => ("scrawled in blood", "кров'ю"),
            _ => ("written", "маркером"),
        };
        tr(
            locale,
            format!("You wipe out the message that was {en} here."),
            format!("Ви витираєте напис, зроблений тут {uk}."),
        )
    }

    pub fn cannot_wipe_out(burned: bool, frosted: bool, surface: &str, locale: Locale) -> String {
        let (en, uk) = match (burned, frosted) {
            (true, true) => ("melted into", "витоплений"),
            (true, false) => ("burned into", "випалений"),
            (false, _) => ("engraved in", "вирізьблений"),
        };
        tr(
            locale,
            format!("You cannot wipe out the message that is {en} the {surface} here."),
            format!("Ви не можете стерти напис, {uk} тут {}.", on_uk(surface)),
        )
    }

    /// "You write in the dust with ..."; `with` is the implement's name.
    pub fn you_engrave(
        (script, adding, frosted): (Script, bool, bool),
        eloc: &str,
        with: &str,
        locale: Locale,
    ) -> String {
        let en = everb(script, adding, frosted);
        let (_, uk) = everb_uk(script, adding, frosted);
        tr(
            locale,
            format!("You {en} the {eloc} with {with}."),
            format!("Ви {uk} {} ({with}).", on_uk(eloc)),
        )
    }

    /// "1 of 5 +0 daggers": one of the stack does the writing.
    pub fn one_of_stack(doname: &str, locale: Locale) -> String {
        tr(locale, format!("1 of {doname}"), format!("1 з {doname}"))
    }

    pub fn wand_glows_then_fades(who: &str, plural: bool, locale: Locale) -> String {
        let (glow, fade) = (otense(plural, "glow"), otense(plural, "fade"));
        tr(
            locale,
            format!("{who} {glow}, then {fade}."),
            format!("{who} спалахує, а тоді згасає."),
        )
    }

    /// The first blow of a weapon that carves; `one_of` a stack.
    pub fn gets_dull(whose: &str, one_of: bool, locale: Locale) -> String {
        match one_of {
            true => tr(
                locale,
                format!("One of {whose} gets dull."),
                format!("Одне з ({whose}) тупиться."),
            ),
            false => tr(
                locale,
                format!("{whose} gets dull."),
                format!("{whose} тупиться."),
            ),
        }
    }

    pub fn you_drop_one(doname: &str, locale: Locale) -> String {
        tr(
            locale,
            format!("You drop one {doname}!"),
            format!("Ви впускаєте одне: {doname}!"),
        )
    }

    pub fn only_able_to_write(text: &str, locale: Locale) -> String {
        tr(
            locale,
            format!("You are only able to write \"{text}\"."),
            format!("Вам вдається написати лише \"{text}\"."),
        )
    }

    pub fn you_finish_engraving(script: Script, frosted: bool, locale: Locale) -> &'static str {
        let (en, uk) = match (script, frosted) {
            (Script::Dust, true) => (
                "You finish writing in the frost.",
                "Ви закінчуєте писати на інеї.",
            ),
            (Script::Dust, false) => (
                "You finish writing in the dust.",
                "Ви закінчуєте писати в пилу.",
            ),
            (Script::Headstone | Script::Engrave, _) => {
                ("You finish engraving.", "Ви закінчуєте різьбити.")
            }
            (Script::Burn, true) => (
                "You finish melting your message into the ice.",
                "Ви закінчуєте витоплювати послання в льоду.",
            ),
            (Script::Burn, false) => (
                "You finish burning your message into the floor.",
                "Ви закінчуєте випалювати послання на підлозі.",
            ),
            (Script::Mark, _) => (
                "You finish defacing the dungeon.",
                "Ви закінчуєте псувати підземелля.",
            ),
            (Script::Blood, _) => ("You finish scrawling.", "Ви закінчуєте дряпати."),
        };
        match locale {
            Locale::En => en,
            Locale::Uk => uk,
        }
    }

    /// `doengrave`'s getlin, as [`Self::you_engrave`] words it.
    pub fn what_to_engrave(
        (script, adding, frosted): (Script, bool, bool),
        eloc: &str,
        locale: Locale,
    ) -> String {
        let en = everb(script, adding, frosted);
        let (uk, _) = everb_uk(script, adding, frosted);
        tr(
            locale,
            format!("What do you want to {en} the {eloc} here?"),
            format!("Що ви хочете {uk} тут {}?", on_uk(eloc)),
        )
    }
}
