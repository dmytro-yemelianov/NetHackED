//! The vault guard's lines (card V1): C vault.c.

use nethacked_types::Locale;

use crate::Messages;

fn tr(locale: Locale, en: String, uk: String) -> String {
    match locale {
        Locale::En => en,
        Locale::Uk => uk,
    }
}

/// What the vault's guard says aloud (`verbalize`), with no arguments.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuardSays {
    /// vault.c:460
    WhatsGoingOn,
    /// vault.c:488
    BackWhenReady,
    /// vault.c:521
    SorryToDisturb,
    /// vault.c:533
    BackFromTheDead,
    /// vault.c:549
    DontKnowYou,
    /// vault.c:558
    PleaseFollow,
    /// vault.c:568
    HiddenGold,
    /// vault.c:579
    StolenFromVault,
    /// vault.c:582
    DropAndFollow,
    /// vault.c:741
    OutOfMyWay,
    /// vault.c:968
    WarnedKnave,
    /// vault.c:1001
    WellBegone,
    /// vault.c:1032
    DropAllGold,
    /// vault.c:1042
    SoBeIt,
    /// vault.c:1070
    MoveAlong,
}

/// The vault's lines with no arguments that are not spoken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VaultLine {
    /// clear_fcorr, vault.c:108
    CorridorDisappears,
    /// clear_fcorr, vault.c:114
    EncasedInRock,
    /// invault, vault.c:449
    SomeoneElseEntered,
    /// invault, vault.c:463
    OtherPresenceVanishes,
    /// wallify_vault, vault.c:727
    GoldMoved,
    /// wallify_vault, vault.c:729
    WallsRestored,
}

impl Messages {
    /// C vault.c's `verbalize` of the guard: the line in quotes.
    pub fn guard_says(line: GuardSays, locale: Locale) -> String {
        use GuardSays as G;
        let (en, uk) = match line {
            G::WhatsGoingOn => ("What's going on here?", "Що тут відбувається?"),
            G::BackWhenReady => (
                "I'll be back when you're ready to speak to me!",
                "Я повернуся, коли ти будеш готовий говорити зі мною!",
            ),
            G::SorryToDisturb => (
                "Oh, yes, of course.  Sorry to have disturbed you.",
                "О, так, звісно.  Перепрошую, що потурбував.",
            ),
            G::BackFromTheDead => (
                "Back from the dead, are you?  I'll remedy that!",
                "Повернувся з мертвих, так?  Я це виправлю!",
            ),
            G::DontKnowYou => ("I don't know you.", "Я тебе не знаю."),
            G::PleaseFollow => ("Please follow me.", "Прошу йти за мною."),
            G::HiddenGold => ("You have hidden gold.", "У тебе сховане золото."),
            G::StolenFromVault => (
                "Most likely all your gold was stolen from this vault.",
                "Найпевніше, усе твоє золото вкрадене з цього сховища.",
            ),
            G::DropAndFollow => (
                "Please drop that gold and follow me.",
                "Прошу покласти це золото й іти за мною.",
            ),
            G::OutOfMyWay => ("Out of my way, scum!", "З дороги, покидьку!"),
            G::WarnedKnave => ("You've been warned, knave!", "Тебе попереджали, негіднику!"),
            G::WellBegone => ("Well, begone.", "Що ж, геть звідси."),
            G::DropAllGold => (
                "Drop all your gold, scoundrel!",
                "Поклади все своє золото, шахраю!",
            ),
            G::SoBeIt => ("So be it, rogue!", "Хай буде так, пройдисвіте!"),
            G::MoveAlong => ("Move along!", "Проходь!"),
        };
        tr(locale, format!("\"{en}\""), format!("«{uk}»"))
    }

    /// The vault's plain lines.
    pub fn vault_line(line: VaultLine, locale: Locale) -> &'static str {
        use VaultLine as V;
        match (locale, line) {
            (Locale::En, V::CorridorDisappears) => "The corridor disappears.",
            (Locale::En, V::EncasedInRock) => "You are encased in rock.",
            (Locale::En, V::SomeoneElseEntered) => "Someone else has entered the Vault.",
            (Locale::En, V::OtherPresenceVanishes) => "The other presence vanishes.",
            (Locale::En, V::GoldMoved) => "A mysterious force moves the gold into the vault.",
            (Locale::En, V::WallsRestored) => "The damaged vault's walls are magically restored!",
            (Locale::Uk, V::CorridorDisappears) => "Коридор зникає.",
            (Locale::Uk, V::EncasedInRock) => "Вас замуровано в скелі.",
            (Locale::Uk, V::SomeoneElseEntered) => "До Сховища увійшов хтось іще.",
            (Locale::Uk, V::OtherPresenceVanishes) => "Чужа присутність зникає.",
            (Locale::Uk, V::GoldMoved) => "Таємнича сила переносить золото до сховища.",
            (Locale::Uk, V::WallsRestored) => "Пошкоджені стіни сховища чарівно відновлюються!",
        }
    }

    /// C `uleftvault` (vault.c:269): "%s becomes irate."
    pub fn becomes_irate(who: &str, locale: Locale) -> String {
        tr(
            locale,
            format!("{who} becomes irate."),
            format!("{who} лютішає."),
        )
    }

    /// C `invault` (vault.c:437): "%s shatter.", after `You_see` or
    /// `You_hear` (`you`).
    pub fn boulders_shatter(you: &str, what: &str, locale: Locale) -> String {
        tr(
            locale,
            format!("{you} {what} shatter."),
            format!("{you}, як {what} розлітається."),
        )
    }

    /// C `invault` (vault.c:445): "Suddenly one of the Vault's %s enters!"
    pub fn vault_guard_enters(guards: &str, locale: Locale) -> String {
        let en = format!("Suddenly one of the Vault's {guards} enters!");
        tr(
            locale,
            en,
            format!("Раптом входить один зі сторожів Сховища ({guards})!"),
        )
    }

    /// C `invault` (vault.c:472): "Hey!  Who left that %s in here?"
    pub fn who_left_that(what: &str, locale: Locale) -> String {
        let en = format!("\"Hey!  Who left that {what} in here?\"");
        tr(locale, en, format!("«Гей!  Хто залишив тут {what}?»"))
    }

    /// C `invault` (vault.c:476): "Puzzled, %s turns around and leaves."
    pub fn puzzled_leaves(he: &str, locale: Locale) -> String {
        let en = format!("Puzzled, {he} turns around and leaves.");
        tr(
            locale,
            en,
            format!("Спантеличений, {he} розвертається й іде."),
        )
    }

    /// C `invault` (vault.c:485): "%s huffs and turns to leave."
    pub fn huffs_to_leave(who: &str, locale: Locale) -> String {
        let en = format!("{who} huffs and turns to leave.");
        tr(locale, en, format!("{who} пирхає й повертається йти."))
    }

    /// C `invault` (vault.c:502): the guard's question, written to a deaf
    /// hero.
    pub fn guard_name_prompt(deaf: bool, locale: Locale) -> &'static str {
        match (locale, deaf) {
            (Locale::En, true) => "You are required to supply your name. -",
            (Locale::En, false) => "\"Hello stranger, who are you?\" -",
            (Locale::Uk, true) => "Вам слід назвати своє ім'я. -",
            (Locale::Uk, false) => "«Привіт, чужинцю, хто ти?» -",
        }
    }

    /// C `invault` (vault.c:518, 529): "%s waves goodbye." or, `angry`, "%s
    /// mouths something and looks very angry!"
    pub fn guard_mimes(who: &str, angry: bool, locale: Locale) -> String {
        match (locale, angry) {
            (Locale::En, false) => format!("{who} waves goodbye."),
            (Locale::En, true) => format!("{who} mouths something and looks very angry!"),
            (Locale::Uk, false) => format!("{who} махає на прощання."),
            (Locale::Uk, true) => format!("{who} щось беззвучно каже й виглядає дуже злим!"),
        }
    }

    /// C `invault` (vault.c:545): "%s doesn't %srecognize you."
    pub fn doesnt_recognize(who: &str, blind: bool, locale: Locale) -> String {
        let appear = if blind { "" } else { "appear to " };
        let en = format!("{who} doesn't {appear}recognize you.");
        tr(locale, en, format!("{who} вас не впізнає."))
    }

    /// C `invault` (vault.c:554): "%s stomps%s.", " and beckons" unless blind.
    pub fn guard_stomps(who: &str, blind: bool, locale: Locale) -> String {
        let (en, uk) = if blind {
            ("", "")
        } else {
            (" and beckons", " і кличе за собою")
        };
        tr(
            locale,
            format!("{who} stomps{en}."),
            format!("{who} тупає{uk}."),
        )
    }

    /// C `invault` (vault.c:564): "%s glares at you%s.", "r stuff" with an
    /// inventory.
    pub fn glares_at_you(who: &str, stuff: bool, locale: Locale) -> String {
        let (en, uk) = if stuff {
            ("r stuff", " речі")
        } else {
            ("", "")
        };
        tr(
            locale,
            format!("{who} glares at you{en}."),
            format!("{who} грізно дивиться на ваші{uk}."),
        )
    }

    /// C `invault` (vault.c:573): "%s holds out %s palm and beckons with %s
    /// other hand."
    pub fn palm_and_beckons(who: &str, his: &str, locale: Locale) -> String {
        let en = format!("{who} holds out {his} palm and beckons with {his} other hand.");
        tr(
            locale,
            en,
            format!("{who} простягає долоню й кличе іншою рукою."),
        )
    }

    /// C `wallify_vault` (vault.c:723): "%s whispers an incantation."
    pub fn whispers_incantation(who: &str, locale: Locale) -> String {
        tr(
            locale,
            format!("{who} whispers an incantation."),
            format!("{who} шепоче закляття."),
        )
    }

    /// C `wallify_vault` (vault.c:725): `You_hear` "a distant chant."
    pub fn distant_chant(you: &str, locale: Locale) -> String {
        tr(
            locale,
            format!("{you} a distant chant."),
            format!("{you} далекий спів."),
        )
    }

    /// C `gd_pick_corridor_gold` (vault.c:817): "%s%s picks up the gold%s."
    pub fn guard_picks_gold(who: &str, calms: bool, under_you: bool, locale: Locale) -> String {
        let calm = if calms { " calms down and" } else { "" };
        let under = if under_you { " from beneath you" } else { "" };
        let en = format!("{who}{calm} picks up the gold{under}.");
        tr(locale, en, format!("{who} підбирає золото."))
    }

    /// C `gd_move_cleanup` (vault.c:862): "Suddenly, %s disappears."
    pub fn guard_suddenly_disappears(who: &str, locale: Locale) -> String {
        tr(
            locale,
            format!("Suddenly, {who} disappears."),
            format!("Раптом {who} зникає."),
        )
    }

    /// C `gd_letknow` (vault.c:872): `You_hear` a guard's whistle or
    /// "angry shouting".
    pub fn guard_heard(you: &str, whistle: bool, locale: Locale) -> String {
        match (locale, whistle) {
            (Locale::En, true) => format!("{you} the shrill sound of a guard's whistle."),
            (Locale::En, false) => format!("{you} angry shouting."),
            (Locale::Uk, true) => format!("{you} пронизливий свист сторожа."),
            (Locale::Uk, false) => format!("{you} гнівні крики."),
        }
    }

    /// C `gd_letknow` (vault.c:877): "You see %s approaching." or "You are
    /// confronted by %s.", `who` "an angry guard".
    pub fn guard_comes(who: &str, far: bool, locale: Locale) -> String {
        match (locale, far) {
            (Locale::En, true) => format!("You see {who} approaching."),
            (Locale::En, false) => format!("You are confronted by {who}."),
            (Locale::Uk, true) => format!("Ви бачите, як наближається {who}."),
            (Locale::Uk, false) => format!("Перед вами стоїть {who}."),
        }
    }

    /// C `gd_move` (vault.c:936): "How dare you %s that gold, scoundrel!"
    pub fn how_dare_you(eat: bool, locale: Locale) -> String {
        let (en, uk) = if eat {
            ("consume", "з'їсти")
        } else {
            ("destroy", "знищити")
        };
        let en = format!("\"How dare you {en} that gold, scoundrel!\"");
        tr(
            locale,
            en,
            format!("«Як ти посмів {uk} це золото, шахраю!»"),
        )
    }

    /// C `gd_move` (vault.c:950-959): "%sfollow me!", after "I repeat, "
    /// (`repeat`) or with a capital. `gold`: whether she carries gold, and
    /// whether all of it is hidden.
    pub fn follow_me(gold: Option<bool>, repeat: bool, locale: Locale) -> String {
        let (en, uk) = match gold {
            Some(true) => (
                "drop that hidden gold and follow me!",
                "поклади сховане золото й іди за мною!",
            ),
            Some(false) => (
                "drop that gold and follow me!",
                "поклади це золото й іди за мною!",
            ),
            None => ("follow me!", "іди за мною!"),
        };
        if repeat {
            return tr(
                locale,
                format!("\"I repeat, {en}\""),
                format!("«Повторюю, {uk}»"),
            );
        }
        let cap = |s: &str| crate::capitalize_first(s);
        tr(locale, format!("\"{}\"", cap(en)), format!("«{}»", cap(uk)))
    }

    /// C `gd_move` (vault.c:1014, 1177): "%s, confused, disappears."
    pub fn confused_disappears(who: &str, locale: Locale) -> String {
        tr(
            locale,
            format!("{who}, confused, disappears."),
            format!("{who}, розгубившись, зникає."),
        )
    }

    /// C `gd_move` (vault.c:1028, 1038): "%s holds out %s palm demandingly!"
    /// or, `enraged`, "%s rubs %s hands with enraged delight!"
    pub fn guard_gestures(who: &str, his: &str, enraged: bool, locale: Locale) -> String {
        match (locale, enraged) {
            (Locale::En, false) => format!("{who} holds out {his} palm demandingly!"),
            (Locale::En, true) => format!("{who} rubs {his} hands with enraged delight!"),
            (Locale::Uk, false) => format!("{who} вимогливо простягає долоню!"),
            (Locale::Uk, true) => format!("{who} потирає руки з лютою втіхою!"),
        }
    }

    /// C `gd_move` (vault.c:1196): "%s picks up some gold."
    pub fn picks_up_some_gold(who: &str, locale: Locale) -> String {
        tr(
            locale,
            format!("{who} picks up some gold."),
            format!("{who} підбирає трохи золота."),
        )
    }

    /// C `paygd` (vault.c:1218): "Your %ld %s goes into the Magic Memory
    /// Vault."
    pub fn gold_to_memory_vault(amount: i64, currency: &str, locale: Locale) -> String {
        let en = format!("Your {amount} {currency} goes into the Magic Memory Vault.");
        tr(
            locale,
            en,
            format!("Ваші {amount} {currency} йдуть до Чарівного Сховища Пам'яті."),
        )
    }

    /// C `paygd` (vault.c:1228): "%s remits your gold to the vault."
    pub fn remits_gold(who: &str, locale: Locale) -> String {
        let en = format!("{who} remits your gold to the vault.");
        tr(
            locale,
            en,
            format!("{who} повертає ваше золото до сховища."),
        )
    }
}
