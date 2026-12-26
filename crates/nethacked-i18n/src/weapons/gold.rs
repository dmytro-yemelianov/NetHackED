//! The texts of the hero's gold (C's `$` stack): thrown (`dothrow.c`
//! `throw_gold`, `dokick.c` `ghitm`), read (`read.c` `doread`) and flipped
//! (`apply.c` `flip_coin`).

use nethacked_types::Locale;

use crate::grammar::{an, cap_the, vtense};
use crate::objnam::{xname, ObjView};
use crate::{capitalize_first, Messages};

/// What a monster says of the gold thrown to it (dokick.c:344-397).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GoldThanks {
    /// A peaceful priest.
    Contribution,
    /// A hostile shopkeeper or priest.
    Scum,
    /// A soldier who wants more.
    NotEnough,
    /// A watchman.
    NoBribes,
    /// A hostile soldier whom it made peaceful.
    ThatShouldDo,
    /// A peaceful soldier, to a `lady` or a buddy.
    Tip { lady: bool },
    /// The vault's guard: she has more gold in the open.
    DropTheRest,
    /// The guard: she has more in a container.
    HiddenGold,
    /// The guard: it was all she had.
    MoveAlong { peaceful: bool },
}

impl Messages {
    /// C `throw_gold` (dothrow.c:2662).
    pub fn cannot_throw_gold_at_yourself(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You cannot throw gold at yourself.",
            Locale::Uk => "Не можна кинути золото в себе.",
        }
    }

    /// C `throw_gold` (dothrow.c:2685): the gold thrown up to the `ceiling`.
    pub fn gold_falls_back(ceiling: &str, locale: Locale) -> String {
        match locale {
            Locale::En => {
                format!("The gold hits the {ceiling}, then falls back on top of your head.")
            }
            Locale::Uk => "Золото б'ється об стелю й падає вам на голову.".into(),
        }
    }

    /// C `throw_gold` (dothrow.c:2689): `helm` is `helm_simple_name`.
    pub fn fortunately_wearing(helm: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Fortunately, you are wearing {}!", an(helm)),
            Locale::Uk => "На щастя, на вас шолом!".into(),
        }
    }

    /// C `throw_gold` (dothrow.c:2724): the gold thrown down on the `surface`.
    pub fn gold_hits(surface: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("The gold hits the {surface}."),
            Locale::Uk => "Золото падає на підлогу.".into(),
        }
    }

    /// C `miss` (zap.c) from `ghitm`: "The gold pieces miss the newt."
    pub fn gold_misses(gold: &ObjView, target: &str, locale: Locale) -> String {
        let gold = xname(gold, locale);
        match locale {
            Locale::En => format!(
                "{} {} {target}.",
                cap_the(&gold),
                vtense(Some(&gold), "miss")
            ),
            Locale::Uk => format!("{}: повз ціль ({target}).", capitalize_first(&gold)),
        }
    }

    /// C `ghitm` (dokick.c:321): "The soldier catches the gold."; `who` is
    /// `mon_nam`.
    pub fn catches_the_gold(who: &str, locale: Locale) -> String {
        let who = capitalize_first(who);
        match locale {
            Locale::En => format!("{who} catches the gold."),
            Locale::Uk => format!("{who} ловить золото."),
        }
    }

    /// C `ghitm` (dokick.c:333): "The amount partially covers his recent
    /// losses."; `his` is `mhis`.
    pub fn amount_covers_losses(partially: bool, his: &str, locale: Locale) -> String {
        match (locale, partially) {
            (Locale::En, p) => {
                let part = if p { "partially " } else { "" };
                format!("The amount {part}covers {his} recent losses.")
            }
            (Locale::Uk, true) => format!("Сума частково покриває {his} недавні втрати."),
            (Locale::Uk, false) => format!("Сума покриває {his} недавні втрати."),
        }
    }

    /// C `ghitm` (dokick.c:341-342): "You have 30 zorkmids in credit.",
    /// `unit` the caller's `currency(credit)`.
    pub fn gold_in_credit(credit: i64, unit: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You have {credit} {unit} in credit."),
            Locale::Uk => format!("У вас {credit} {unit} кредиту."),
        }
    }

    /// C `ghitm` (dokick.c:344-397), with the quotes of `verbalize`.
    pub fn gold_thanks(said: GoldThanks, locale: Locale) -> &'static str {
        use GoldThanks as G;
        match (locale, said) {
            (Locale::En, G::Contribution) => "\"Thank you for your contribution.\"",
            (Locale::En, G::Scum) => "\"Thanks, scum!\"",
            (Locale::En, G::NotEnough) => "\"That's not enough, coward!\"",
            (Locale::En, G::NoBribes) => "\"I don't take bribes from scum like you!\"",
            (Locale::En, G::ThatShouldDo) => "\"That should do.  Now beat it!\"",
            (Locale::En, G::Tip { lady: true }) => "\"Thanks for the tip, lady.\"",
            (Locale::En, G::Tip { lady: false }) => "\"Thanks for the tip, buddy.\"",
            (Locale::En, G::DropTheRest) => "\"Drop the rest and follow me.\"",
            (Locale::En, G::HiddenGold) => "\"You still have hidden gold.  Drop it now.\"",
            (Locale::En, G::MoveAlong { peaceful: true }) => {
                "\"I'll take care of that; please move along.\""
            }
            (Locale::En, G::MoveAlong { peaceful: false }) => "\"I'll take that; now get moving.\"",
            (Locale::Uk, G::DropTheRest) => "«Киньте решту й ідіть за мною.»",
            (Locale::Uk, G::HiddenGold) => "«У вас іще є сховане золото. Негайно киньте його.»",
            (Locale::Uk, G::MoveAlong { peaceful: true }) => {
                "«Я про це подбаю; будь ласка, проходьте.»"
            }
            (Locale::Uk, G::MoveAlong { peaceful: false }) => "«Це я заберу; а тепер ворушіться.»",
            (Locale::Uk, G::Contribution) => "«Дякую за пожертву.»",
            (Locale::Uk, G::Scum) => "«Дякую, мерзото!»",
            (Locale::Uk, G::NotEnough) => "«Цього замало, боягузе!»",
            (Locale::Uk, G::NoBribes) => "«Я не беру хабарів від таких мерзот!»",
            (Locale::Uk, G::ThatShouldDo) => "«Цього досить. А тепер забирайся!»",
            (Locale::Uk, G::Tip { lady: true }) => "«Дякую за чайові, пані.»",
            (Locale::Uk, G::Tip { lady: false }) => "«Дякую за чайові, друже.»",
        }
    }

    /// C `doread` of gold (read.c:520-523): what a coin says, after the line
    /// that says how the hero reads it.
    pub fn zorkmid_reads(blind: bool, locale: Locale) -> [&'static str; 2] {
        match (locale, blind) {
            (Locale::En, true) => ["You feel the embossed words:", ZORKMID],
            (Locale::En, false) => ["You read:", ZORKMID],
            (Locale::Uk, true) => ["Ви намацуєте викарбувані слова:", ZORKMID],
            (Locale::Uk, false) => ["Ви читаєте:", ZORKMID],
        }
    }

    /// C `flip_coin` (apply.c:4532): "You flip a gold piece."
    pub fn you_flip(coin: &ObjView, locale: Locale) -> String {
        let coin = xname(&coin.singular(), locale);
        match locale {
            Locale::En => format!("You flip {}.", an(&coin)),
            Locale::Uk => format!("Ви підкидаєте: {coin}."),
        }
    }

    /// C `flip_coin` (apply.c): the hero is under water.
    pub fn coin_tumbles_away(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "It tumbles away.",
            Locale::Uk => "Монета, перекидаючись, тоне.",
        }
    }

    /// C `flip_coin` (apply.c:4538), with `fingers_or_gloves(FALSE)`.
    pub fn coin_slips(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "It slips between your fingers.",
            Locale::Uk => "Монета вислизає у вас між пальцями.",
        }
    }

    /// C `flip_coin` (apply.c:4553): the side of the coin.
    pub fn coin_comes_up(heads: bool, locale: Locale) -> &'static str {
        match (locale, heads) {
            (Locale::En, true) => "It comes up heads.",
            (Locale::En, false) => "It comes up tails.",
            (Locale::Uk, true) => "Випадає орел.",
            (Locale::Uk, false) => "Випадає решка.",
        }
    }

    /// C `flip_coin` (apply.c:4549): what a hallucinating hero sees, on its
    /// `edge` once in a hundred.
    pub fn coin_hallucinated(edge: bool, locale: Locale) -> &'static str {
        match (locale, edge) {
            (Locale::En, false) => "Wow, a double header!",
            (Locale::En, true) => "The coin miraculously lands on its edge!",
            (Locale::Uk, false) => "Ого, два орли!",
            (Locale::Uk, true) => "Монета дивом стає на ребро!",
        }
    }
}

/// The words on a coin (read.c:523), the same in every language.
const ZORKMID: &str = "\"1 Zorkmid.  857 GUE.  In Frobs We Trust.\"";
