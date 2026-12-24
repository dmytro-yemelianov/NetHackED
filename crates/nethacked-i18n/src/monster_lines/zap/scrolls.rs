//! The lines of the scrolls of light, earth, punishment, stinking cloud, magic
//! mapping and mail (read.c), and of `punish`.

use nethacked_types::Locale;

use super::pick;
use crate::monster_lines::muse::ceiling_uk;
use crate::Messages;

impl Messages {
    pub fn tiny_lights_sparkle(locale: Locale) -> &'static str {
        pick(
            locale,
            "Tiny lights sparkle in the air momentarily.",
            "У повітрі на мить спалахують крихітні вогники.",
        )
    }

    pub fn lights_all_around(locale: Locale) -> &'static str {
        pick(
            locale,
            "Lights appear all around you!",
            "Довкола вас з'являються вогні!",
        )
    }

    /// `hear` is the opening of `You_hear`.
    pub fn hear_rumbling(hear: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{hear} rumbling."),
            Locale::Uk => "Ви чуєте гуркіт.".into(),
        }
    }

    /// `what` is C's `ceiling()`.
    pub fn ceiling_rumbles_you(what: &str, around: bool, locale: Locale) -> String {
        match (locale, around) {
            (Locale::En, true) => format!("The {what} rumbles around you!"),
            (Locale::En, false) => format!("The {what} rumbles above you!"),
            (Locale::Uk, true) => format!("{} гуркоче навколо вас!", ceiling_uk(what)),
            (Locale::Uk, false) => format!("{} гуркоче над вами!", ceiling_uk(what)),
        }
    }

    pub fn avalanche_of_boulders(around: bool, locale: Locale) -> &'static str {
        match (locale, around) {
            (Locale::En, true) => "Avalanches of boulders materialize around you!",
            (Locale::En, false) => "An avalanche of boulders materializes above you!",
            (Locale::Uk, true) => "Навколо вас виникають лавини валунів!",
            (Locale::Uk, false) => "Над вами виникає лавина валунів!",
        }
    }

    pub fn no_other_boulders(locale: Locale) -> &'static str {
        pick(
            locale,
            "But nothing else happens.",
            "Але більше нічого не стається.",
        )
    }

    /// `drop_boulder_on_monster`: `who` begins the line.
    pub fn monster_hit_by_boulder(who: &str, what: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{who} is hit by {what}!"),
            Locale::Uk => format!("{what} влучає: {who}!"),
        }
    }

    /// Heard from inside `who`; `stomach` and `head` are C's `body_part`s.
    pub fn hear_hit_over_head(
        hear: &str,
        who: &str,
        stomach: &str,
        head: &str,
        locale: Locale,
    ) -> String {
        match locale {
            Locale::En => {
                let whose = crate::grammar::s_suffix(who);
                format!("{hear} something hit {whose} {stomach} over your {head}!")
            }
            Locale::Uk => "Ви чуєте, як щось б'є в стінку над вашою головою!".into(),
        }
    }

    pub fn fortunately_its_hard_helmet(who: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Fortunately, {who} is wearing a hard helmet."),
            Locale::Uk => format!("На щастя, {who} має твердий шолом."),
        }
    }

    /// C writes "%s's", whatever the name ends in.
    pub fn its_hat_does_not_protect(who: &str, hat: &str, him: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{who}'s {hat} does not protect {him}."),
            Locale::Uk => format!("{who}: {hat} не захищає."),
        }
    }

    /// `hear` is the opening of `You_hear`.
    pub fn hear_clanging(hear: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{hear} a clanging sound."),
            Locale::Uk => "Ви чуєте брязкіт.".into(),
        }
    }

    pub fn monster_is_killed(who: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{who} is killed."),
            Locale::Uk => format!("{who} гине."),
        }
    }

    /// `feel` is the opening of `You_feel`.
    pub fn feel_guilty(feel: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{feel} guilty."),
            Locale::Uk => "Ви відчуваєте провину.".into(),
        }
    }

    pub fn being_punished(locale: Locale) -> &'static str {
        pick(
            locale,
            "You are being punished for your misbehavior!",
            "Вас карають за погану поведінку!",
        )
    }

    pub fn iron_ball_gets_heavier(locale: Locale) -> &'static str {
        pick(
            locale,
            "Your iron ball gets heavier.",
            "Ваша залізна куля важчає.",
        )
    }

    pub fn ball_and_chain_fall_away(locale: Locale) -> &'static str {
        pick(
            locale,
            "A ball and chain appears, then falls away.",
            "З'являється куля з ланцюгом і падає додолу.",
        )
    }

    pub fn found_stinking_cloud(locale: Locale) -> &'static str {
        pick(
            locale,
            "You have found a scroll of stinking cloud!",
            "Ви знайшли сувій смердючої хмари!",
        )
    }

    /// `do_stinking_cloud` where no cloud can start.
    pub fn rotten_eggs(halluc: bool, scroll: bool, locale: Locale) -> &'static str {
        match (locale, halluc, scroll) {
            (Locale::En, true, _) => "Ugh... someone cut the cheese.",
            (Locale::En, _, true) => "The scroll crumbles with a whiff of rotten eggs.",
            (Locale::En, _, false) => "You smell a whiff of rotten eggs.",
            (Locale::Uk, true, _) => "Фу... хтось зіпсував повітря.",
            (Locale::Uk, _, true) => "Сувій розсипається, тхнучи тухлими яйцями.",
            (Locale::Uk, _, false) => "Ви чуєте запах тухлих яєць.",
        }
    }

    pub fn crazy_lines(locale: Locale) -> &'static str {
        pick(
            locale,
            "Your mind is filled with crazy lines!",
            "Вашу свідомість заповнюють божевільні лінії!",
        )
    }

    /// `head` is C's `body_part(HEAD)`.
    pub fn modern_art(halluc: bool, head: &str, locale: Locale) -> String {
        match (locale, halluc) {
            (Locale::En, true) => "Wow!  Modern art.".into(),
            (Locale::En, false) => format!("Your {head} spins in bewilderment."),
            (Locale::Uk, true) => "Ого!  Сучасне мистецтво.".into(),
            (Locale::Uk, false) => "Вам паморочиться в голові.".into(),
        }
    }

    /// `head` is C's `body_part(HEAD)`.
    pub fn map_spell_blocked(head: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Your {head} spins as something blocks the spell!"),
            Locale::Uk => "Вам паморочиться в голові: щось блокує закляття!".into(),
        }
    }

    pub fn map_coalesces(locale: Locale) -> &'static str {
        pick(
            locale,
            "A map coalesces in your mind!",
            "У вашій свідомості складається мапа!",
        )
    }

    pub fn cannot_grasp_details(locale: Locale) -> &'static str {
        pick(
            locale,
            "Unfortunately, you can't grasp the details.",
            "На жаль, ви не можете збагнути подробиць.",
        )
    }

    /// `do_mapping`'s word for what `browse_map` shows.
    pub fn anything_of_interest(locale: Locale) -> &'static str {
        pick(locale, "anything of interest", "що-небудь цікаве")
    }

    /// `getpos`'s line for its `goal`.
    pub fn move_cursor_to(goal: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Move cursor to {goal}:"),
            Locale::Uk => format!("Наведіть курсор на {goal}:"),
        }
    }

    pub fn sense_surroundings(locale: Locale) -> &'static str {
        pick(
            locale,
            "You sense your surroundings.",
            "Ви відчуваєте все довкола.",
        )
    }

    pub fn stamped_scroll(odd: bool, locale: Locale) -> &'static str {
        match (locale, odd) {
            (Locale::En, true) => "This scroll is marked \"Postage Due\".",
            (Locale::En, false) => "This scroll is marked \"Return to Sender\".",
            (Locale::Uk, true) => "На сувої позначка «Доплатити».",
            (Locale::Uk, false) => "На сувої позначка «Повернути відправнику».",
        }
    }

    pub fn junk_mail(odd: bool, locale: Locale) -> &'static str {
        match (locale, odd) {
            (Locale::En, true) => "This seems to be a chain letter threatening your luck.",
            (Locale::En, false) => {
                "This seems to be junk mail addressed to the finder of the Eye of Larn."
            }
            (Locale::Uk, true) => "Схоже, це лист щастя, що загрожує вашій удачі.",
            (Locale::Uk, false) => "Схоже, це рекламний лист для того, хто знайде Око Ларна.",
        }
    }

    /// C `probe_monster` of an empty pack.
    pub fn is_not_carrying(who: &str, besides_you: bool, locale: Locale) -> String {
        match (locale, besides_you) {
            (Locale::En, true) => format!("{who} is not carrying anything besides you."),
            (Locale::En, false) => format!("{who} is not carrying anything."),
            (Locale::Uk, true) => format!("{who} не має нічого, крім вас."),
            (Locale::Uk, false) => format!("{who} не має нічого."),
        }
    }

    /// C `display_cinventory`'s title, before and after the name, and its
    /// last resort.
    pub fn contents_of_box(locale: Locale) -> (&'static str, &'static str, &'static str) {
        match locale {
            Locale::En => ("Contents of ", ":", "that"),
            Locale::Uk => ("Вміст: ", ":", "це"),
        }
    }

    /// C `invdisp_nothing` of an empty container.
    pub fn contents_empty(locale: Locale) -> &'static str {
        pick(locale, "(empty)", "(порожньо)")
    }
}
