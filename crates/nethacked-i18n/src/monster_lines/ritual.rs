//! The invocation: the vibrating square, the Book of the Dead and the
//! ground that opens; the candles and what the Bell opens (M6c card R1).

use nethacked_types::Locale;

use crate::discoveries::candles;
use crate::grammar::cap_the;
use crate::monnam::{monnam_cap, MonsterView};
use crate::{capitalize_first, Messages};

impl Messages {
    /// C `invocation_message` (hack.c): the vibration under a steed (its
    /// `y_monnam`), or under a hero in the air.
    pub fn invocation_vibration(steed: Option<&str>, locale: Locale) -> String {
        match (locale, steed) {
            (Locale::En, who) => {
                format!(
                    "You feel a strange vibration beneath {}.",
                    who.unwrap_or("you")
                )
            }
            (Locale::Uk, None) => "Ви відчуваєте дивну вібрацію під собою.".into(),
            (Locale::Uk, Some(who)) => format!("Ви відчуваєте дивну вібрацію внизу: {who}."),
        }
    }

    /// C `invocation_message`; `feet` is `makeplural(body_part(FOOT))`.
    pub fn vibration_underfoot(feet: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You feel a strange vibration under your {feet}."),
            Locale::Uk => "Ви відчуваєте дивну вібрацію під ногами.".into(),
        }
    }

    /// C `invocation_message`: the lit Candelabrum with its seven candles.
    pub fn candelabrum_answers(xname: &str, blind: bool, locale: Locale) -> String {
        match (locale, blind) {
            (Locale::En, true) => format!("{} throbs palpably!", cap_the(xname)),
            (Locale::En, false) => format!("{} glows with a strange light!", cap_the(xname)),
            (Locale::Uk, true) => format!("{} відчутно пульсує!", capitalize_first(xname)),
            (Locale::Uk, false) => format!("{} світиться дивним світлом!", capitalize_first(xname)),
        }
    }

    // C: spell.c confused_book
    pub fn reading_the_first_line(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You find yourself reading the first line over and over again.",
            Locale::Uk => "Ви помічаєте, що знову й знову читаєте перший рядок.",
        }
    }

    /// C `mkinvokearea` (mklev.c).
    pub fn floor_shakes_violently(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "The floor shakes violently under you!",
            Locale::Uk => "Підлога шалено трясеться під вами!",
        }
    }

    /// C `mkinvokearea`: there are walls near.
    pub fn walls_bend_and_crumble(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "The walls around you begin to bend and crumble!",
            Locale::Uk => "Стіни навколо вас починають гнутися й кришитися!",
        }
    }

    /// C `mkinvokearea`: the way to the sanctum is open.
    pub fn top_of_a_stairwell(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You are standing at the top of a stairwell leading down!",
            Locale::Uk => "Ви стоїте вгорі сходів, що ведуть униз!",
        }
    }

    /// C `deadbook` (spell.c): a cursed Book on the vibrating square.
    pub fn book_refuses(blind: bool, locale: Locale) -> &'static str {
        match (locale, blind) {
            (Locale::En, true) => "The Book seems to be ignoring you!",
            (Locale::En, false) => "The runes appear scrambled.  You can't read them!",
            (Locale::Uk, true) => "Книга, здається, не зважає на вас!",
            (Locale::Uk, false) => "Руни переплутані.  Ви не можете їх прочитати!",
        }
    }

    /// C `deadbook`: she lacks the Bell or the Candelabrum; `spine` is
    /// `body_part(SPINE)`.
    pub fn chill_runs_down(spine: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("A chill runs down your {spine}."),
            Locale::Uk => "Мороз пробігає у вас поза шкірою.".into(),
        }
    }

    /// C `deadbook` without the Bell; `you` is the opening of `You_hear`.
    pub fn faint_chime(you: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{you} a faint chime..."),
            Locale::Uk => format!("{you} слабкий передзвін..."),
        }
    }

    /// C `deadbook` without the Candelabrum.
    pub fn doppelganger_is_amused(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Vlad's doppelganger is amused.",
            Locale::Uk => "Двійника Влада це забавляє.",
        }
    }

    /// C `deadbook`: a relic that is prepared is cursed.
    pub fn invocation_fails(locale: Locale) -> [&'static str; 2] {
        match locale {
            Locale::En => [
                "The invocation fails!",
                "At least one of your relics is cursed...",
            ],
            Locale::Uk => [
                "Заклинання не вдається!",
                "Принаймні одна з ваших реліквій проклята...",
            ],
        }
    }

    /// C `deadbook` of an uncursed Book away from the vibrating square, by
    /// its `rn2(3)`.
    pub fn uncursed_book_says(n: u32, locale: Locale) -> &'static str {
        match (locale, n) {
            (Locale::En, 0) => "Your ancestors are annoyed with you!",
            (Locale::En, 1) => "The headstones in the cemetery begin to move!",
            (Locale::En, _) => "Oh my!  Your name appears in the book!",
            (Locale::Uk, 0) => "Ваші предки сердяться на вас!",
            (Locale::Uk, 1) => "Надгробки на цвинтарі починають рухатися!",
            (Locale::Uk, _) => "Отакої!  У книзі з'являється ваше ім'я!",
        }
    }

    /// C `no_elbow_room` (apply.c).
    pub fn no_elbow_room(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You don't have enough elbow-room to maneuver.",
            Locale::Uk => "Вам бракує місця, щоб розвернутися.",
        }
    }

    /// C `use_candelabrum` (apply.c) of a lit one with `n` candles.
    pub fn you_snuff_the_candles(n: u32, locale: Locale) -> &'static str {
        match (locale, n) {
            (Locale::En, 1) => "You snuff the candle.",
            (Locale::En, _) => "You snuff the candles.",
            (Locale::Uk, 1) => "Ви гасите свічку.",
            (Locale::Uk, _) => "Ви гасите свічки.",
        }
    }

    /// C `use_candelabrum` of a cursed one, or inside an engulfer.
    pub fn candles_flicker(n: u32, locale: Locale) -> &'static str {
        match (locale, n) {
            (Locale::En, 1) => "The candle flickers for a moment, then dies.",
            (Locale::En, _) => "The candles flicker for a moment, then die.",
            (Locale::Uk, 1) => "Свічка якусь мить миготить, а тоді гасне.",
            (Locale::Uk, _) => "Свічки якусь мить миготять, а тоді гаснуть.",
        }
    }

    /// C `use_candelabrum` with fewer than seven candles.
    pub fn candles_shine_dimly(n: u32, xname: &str, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let they = if n == 1 { "It is" } else { "They are" };
                format!("{they} lit.  {} shines dimly.", cap_the(xname))
            }
            Locale::Uk => {
                let they = if n == 1 { "Її" } else { "Їх" };
                format!(
                    "{they} запалено.  {} тьмяно світить.",
                    capitalize_first(xname)
                )
            }
        }
    }

    /// The words of C `use_candle`'s "Attach %s to %s?": what comes before
    /// the candles, what between them and the candelabrum, and what stands
    /// for a candelabrum whose name is too long.
    pub fn attach_question(n: u32, locale: Locale) -> (&'static str, String, &'static str) {
        match (locale, n) {
            (Locale::En, _) => ("Attach ", " to ".into(), "it"),
            // both names stay in the nominative; many are counted as `doname` counts them
            (Locale::Uk, 1) => ("Приєднати це: ", " — сюди: ".into(), "це"),
            (Locale::Uk, _) => ("Приєднати це: ", format!(" ({n} шт.) — сюди: "), "це"),
        }
    }

    /// C's "candles" or "candle" for a stack of `n`.
    pub fn candles_word(n: u32, locale: Locale) -> &'static str {
        candles(n, locale)
    }

    /// C `use_candle`: `n` candles join a candelabrum that burns.
    pub fn new_candles_ignite(n: u32, locale: Locale) -> &'static str {
        match (locale, n) {
            (Locale::En, 1) => "The new candle magically ignites!",
            (Locale::En, _) => "The new candles magically ignite!",
            (Locale::Uk, 1) => "Нова свічка чарівно спалахує!",
            (Locale::Uk, _) => "Нові свічки чарівно спалахують!",
        }
    }

    /// C `use_candle`: `n` burning candles join a candelabrum that does not.
    pub fn candles_go_out(n: u32, locale: Locale) -> &'static str {
        match (locale, n) {
            (Locale::En, 1) => "It goes out.",
            (Locale::En, _) => "They go out.",
            (Locale::Uk, 1) => "Вона гасне.",
            (Locale::Uk, _) => "Вони гаснуть.",
        }
    }

    /// C `use_candle` of `n` unpaid candles, which the shopkeeper says.
    pub fn you_burn_you_bought(lit: bool, n: u32, locale: Locale) -> &'static str {
        match (locale, lit, n) {
            (Locale::En, true, 1) => "\"You burn it, you bought it!\"",
            (Locale::En, true, _) => "\"You burn them, you bought them!\"",
            (Locale::En, false, 1) => "\"You use it, you bought it!\"",
            (Locale::En, false, _) => "\"You use them, you bought them!\"",
            (Locale::Uk, true, 1) => "\"Спалили — отже, купили її!\"",
            (Locale::Uk, true, _) => "\"Спалили — отже, купили їх!\"",
            (Locale::Uk, false, 1) => "\"Використали — отже, купили її!\"",
            (Locale::Uk, false, _) => "\"Використали — отже, купили їх!\"",
        }
    }

    /// C `openit` (detect.c): the engulfer that digests lets the hero go.
    pub fn its_mouth_opens(mon: &MonsterView, blind: bool, locale: Locale) -> String {
        match (locale, blind) {
            (Locale::En, true) => "Its mouth opens!".into(),
            (Locale::En, false) => format!("{} opens its mouth!", monnam_cap(mon, locale)),
            (Locale::Uk, true) => "Його паща розкривається!".into(),
            (Locale::Uk, false) => format!("{} розкриває пащу!", monnam_cap(mon, locale)),
        }
    }

    /// C `openone` (detect.c): the trap of a door away from the hero.
    pub fn explosion_of_a_door(sees: bool, deaf: bool, locale: Locale) -> &'static str {
        match (locale, sees, deaf) {
            (Locale::En, true, _) => "You see an explosion!",
            (Locale::En, false, false) => "You hear an explosion!",
            (Locale::En, false, true) => "You feel the shock of an explosion!",
            (Locale::Uk, true, _) => "Ви бачите вибух!",
            (Locale::Uk, false, false) => "Ви чуєте вибух!",
            (Locale::Uk, false, true) => "Ви відчуваєте поштовх від вибуху!",
        }
    }

    /// C `use_bell` (apply.c) when more than one thing opened.
    pub fn things_open_around_you(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Things open around you...",
            Locale::Uk => "Навколо вас усе відкривається...",
        }
    }
}
