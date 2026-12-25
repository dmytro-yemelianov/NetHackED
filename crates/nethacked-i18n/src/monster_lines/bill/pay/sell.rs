//! The lines of a sale and of the hero's death in a shop (card P2): C shk.c `donate_gold`,
//! `sellobj`, `inherits` and `shkcatch`.

use nethacked_types::Locale;

use super::super::super::shk::plur;
use crate::{currency, Messages};

/// What a shopkeeper offers for (`sellobj`'s query).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Offer {
    pub gold: i64,
    /// The shopkeeper has less than the thing is worth.
    pub short_funds: bool,
    /// Only what the container holds is bought: `true` for more than one item.
    pub items_in: Option<bool>,
    /// The object is the hero's, not the shop's.
    pub yours: bool,
    /// The container and what of it is hers.
    pub inside: SoldInside,
    /// "Sell it?", not "Sell them?".
    pub one: bool,
}

/// What is sold together with a container.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoldInside {
    Nothing,
    /// All of its contents.
    Contents,
    /// Only the hero's own of them: `true` for more than one item.
    Items(bool),
}

/// What a shopkeeper does before a dead hero's things are taken (`inherits`' `takes`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Takes {
    pub wakes: bool,
    pub comes: bool,
}

impl Takes {
    fn en(self) -> String {
        let wakes = if self.wakes { "wakes up and " } else { "" };
        let comes = if self.comes { "comes and " } else { "" };
        format!("{wakes}{comes}takes")
    }

    fn uk(self) -> String {
        let wakes = if self.wakes {
            "прокидається, "
        } else {
            ""
        };
        let comes = if self.comes {
            "підходить і "
        } else {
            ""
        };
        format!("{wakes}{comes}забирає")
    }
}

impl Messages {
    /// C `donate_gold` (shk.c:3894, 3901): "Your debt is partially paid off."
    pub fn debt_paid_off(partially: bool, locale: Locale) -> &'static str {
        match (locale, partially) {
            (Locale::En, true) => "Your debt is partially paid off.",
            (Locale::En, false) => "Your debt is paid off.",
            (Locale::Uk, true) => "Ваш борг частково погашено.",
            (Locale::Uk, false) => "Ваш борг погашено.",
        }
    }

    /// C `donate_gold` (shk.c:3903): "You have established 100 zorkmids credit." `zm` is
    /// `currency(delta)`.
    pub fn credit_established(again: bool, delta: i64, zm: &str, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let re = if again { "re-" } else { "" };
                format!("You have {re}established {delta} {zm} credit.")
            }
            Locale::Uk => {
                let re = if again { "знову " } else { "" };
                format!("Ви {re}відкрили кредит: {delta} {zm}.")
            }
        }
    }

    /// C `donate_gold` (shk.c:3906): "5 zorkmids added to your credit; total is now 9 zorkmids."
    /// Each amount is with its `currency`.
    pub fn credit_added(
        back: bool,
        (delta, zm): (i64, &str),
        (total, all): (i64, &str),
        locale: Locale,
    ) -> String {
        match locale {
            Locale::En => {
                let back = if back { " back" } else { "" };
                format!("{delta} {zm} added{back} to your credit; total is now {total} {all}.")
            }
            Locale::Uk => {
                let back = if back { " назад" } else { "" };
                format!("До вашого кредиту додано{back} {delta} {zm}; тепер усього {total} {all}.")
            }
        }
    }

    /// C `sellobj` (shk.c:3971, 3973) of an angry shopkeeper; `mute` for one who does not
    /// speak or is not heard.
    pub fn thank_you_scum(mute: Option<&str>, locale: Locale) -> String {
        match (locale, mute) {
            (Locale::En, None) => "\"Thank you, scum!\"".into(),
            (Locale::En, Some(shk)) => format!("{shk} smirks with satisfaction."),
            (Locale::Uk, None) => "«Дякую, покидьку!»".into(),
            (Locale::Uk, Some(shk)) => format!("{shk} вдоволено посміхається."),
        }
    }

    /// C `sellobj` (shk.c:3995, 4038): "Asidonhopo seems uninterested in the rest."
    pub fn shk_uninterested(shk: &str, in_the_rest: bool, locale: Locale) -> String {
        match (locale, in_the_rest) {
            (Locale::En, false) => format!("{shk} seems uninterested."),
            (Locale::En, true) => format!("{shk} seems uninterested in the rest."),
            (Locale::Uk, false) => format!("Схоже, {shk} не має інтересу."),
            (Locale::Uk, true) => format!("Схоже, {shk} не має інтересу до решти."),
        }
    }

    /// C `sellobj` (shk.c:4008): a gift to a shop that was robbed.
    pub fn thank_you_for_restock(locale: Locale) -> &'static str {
        match locale {
            Locale::En => {
                "\"Thank you for your contribution to restock this recently plundered shop.\""
            }
            Locale::Uk => {
                "«Дякую за ваш внесок у відновлення цієї нещодавно пограбованої крамниці.»"
            }
        }
    }

    /// C `sellobj` (shk.c:4054): "Asidonhopo cannot pay you at present."
    pub fn cannot_pay_you(shk: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{shk} cannot pay you at present."),
            Locale::Uk => format!("{shk} зараз не може вам заплатити."),
        }
    }

    /// C `sellobj` (shk.c:4055): what stands before the object, and after it;
    /// `zm` is `currency(amt)`.
    pub fn accept_credit(amt: i64, zm: &str, locale: Locale) -> (String, &'static str) {
        match locale {
            Locale::En => (format!("Will you accept {amt} {zm} in credit for "), "?"),
            Locale::Uk => (format!("Чи приймете ви {amt} {zm} кредиту за: "), "?"),
        }
    }

    /// C `safe_qbuf`'s last resort in `sellobj`: "that" or "those".
    pub fn that_or_those(one: bool, locale: Locale) -> &'static str {
        match (locale, one) {
            (Locale::En, true) => "that",
            (Locale::En, false) => "those",
            (Locale::Uk, true) => "це",
            (Locale::Uk, false) => "ці речі",
        }
    }

    /// C `sellobj` (shk.c:4137-4153): "Asidonhopo offers 5 gold pieces for your " and what
    /// follows the object's name, ".  Sell it?".
    pub fn shk_offers(shk: &str, offer: Offer, locale: Locale) -> (String, String) {
        let gold = offer.gold;
        match locale {
            Locale::En => {
                let only = if offer.short_funds { " only" } else { "" };
                let items = match offer.items_in {
                    None => "",
                    Some(false) => "your item in ",
                    Some(true) => "your items in ",
                };
                let whose = if offer.yours { "your" } else { "the" };
                let inside = match offer.inside {
                    SoldInside::Items(false) => " and item inside",
                    SoldInside::Items(true) => " and items inside",
                    other => Self::and_its_contents(other == SoldInside::Contents, locale),
                };
                let it = if offer.one { "it" } else { "them" };
                (
                    format!(
                        "{shk} offers{only} {gold} gold piece{} for {items}{whose} ",
                        plur(gold)
                    ),
                    format!("{inside}.  Sell {it}?"),
                )
            }
            Locale::Uk => {
                let zm = currency(gold, locale);
                let only = if offer.short_funds { " лише" } else { "" };
                let items = match offer.items_in {
                    None => "",
                    Some(false) => "вашу річ усередині: ",
                    Some(true) => "ваші речі всередині: ",
                };
                let inside = match offer.inside {
                    SoldInside::Items(false) => " і річ усередині",
                    SoldInside::Items(true) => " і речі всередині",
                    other => Self::and_its_contents(other == SoldInside::Contents, locale),
                };
                let it = if offer.one { "це" } else { "їх" };
                (
                    format!("{shk} пропонує{only} {gold} {zm} за {items}"),
                    format!("{inside}.  Продати {it}?"),
                )
            }
        }
    }

    /// C `inherits` (shk.c:2603): a shopkeeper who came too late; `shakes` is his "his"
    /// and "head".
    pub fn shk_looks_at_corpse(
        shk: &str,
        wakes: bool,
        shakes: Option<(&str, &str)>,
        disappears: bool,
        locale: Locale,
    ) -> String {
        match locale {
            Locale::En => {
                let wakes = if wakes { "wakes up, " } else { "" };
                let takes = shakes.map_or(String::new(), |(his, head)| {
                    format!(", shakes {his} {head},")
                });
                let ends = if disappears { "disappears" } else { "sighs" };
                format!("{shk} {wakes}looks at your corpse{takes} and {ends}.")
            }
            Locale::Uk => {
                let wakes = if wakes {
                    "прокидається, "
                } else {
                    ""
                };
                let takes = if shakes.is_some() {
                    ", хитає головою"
                } else {
                    ""
                };
                let ends = if disappears {
                    "зникає"
                } else {
                    "зітхає"
                };
                format!("{shk} {wakes}дивиться на ваш труп{takes} і {ends}.")
            }
        }
    }

    /// C `inherits` (shk.c:2618): "Asidonhopo gratefully inherits all your possessions."
    pub fn shk_inherits(shk: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{shk} gratefully inherits all your possessions."),
            Locale::Uk => format!("{shk} вдячно успадковує все ваше майно."),
        }
    }

    /// C `inherits` (shk.c:2651): "Asidonhopo comes and takes all your possessions."
    pub fn shk_takes_all(shk: &str, takes: Takes, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{shk} {} all your possessions.", takes.en()),
            Locale::Uk => format!("{shk} {} все ваше майно.", takes.uk()),
        }
    }

    /// C `inherits` (shk.c:2657): "Asidonhopo takes the 5 zorkmids you owed him." The debt is
    /// with its `currency`.
    pub fn shk_takes_debt(
        shk: &str,
        takes: Takes,
        (loss, zm): (i64, &str),
        (you, him): (bool, &str),
        locale: Locale,
    ) -> String {
        match locale {
            Locale::En => {
                let you = if you { "you " } else { "" };
                format!("{shk} {} the {loss} {zm} {you}owed {him}.", takes.en())
            }
            Locale::Uk => format!("{shk} {} борг: {loss} {zm}.", takes.uk()),
        }
    }

    /// C `shkcatch` (shk.c:4380): "Out of my way, scum!"
    pub fn out_of_my_way(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "\"Out of my way, scum!\"",
            Locale::Uk => "«Геть з дороги, покидьку!»",
        }
    }

    /// C `shkcatch` (shk.c:4383): "Asidonhopo nimbly reaches over and catches the pick-axe."
    pub fn shk_nimbly_catches(shk: &str, reaches: bool, the_obj: &str, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let over = if reaches { " reaches over and" } else { "" };
                format!("{shk} nimbly{over} catches {the_obj}.")
            }
            Locale::Uk => {
                let over = if reaches {
                    "простягає руку і "
                } else {
                    ""
                };
                format!("{shk} спритно {over}ловить {the_obj}.")
            }
        }
    }
}
