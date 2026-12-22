//! The lines of the itemized bill (card P1): C shk.c `pay_billed_items`, `menu_pick_pay_items`,
//! `reject_purchase`, `insufficient_funds` and `shk_names_obj`, and objnam.c `paydoname`.

use nethacked_types::Locale;

use super::super::super::shk::plur;
use crate::{currency, Messages};

/// The deals `shk_names_obj` tells of (its `fmt` and `arg`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deal {
    /// `dopayobj`: a used-up object.
    PaidFor,
    /// `dopayobj`, `buy_container`.
    Bought,
    /// `sellobj` for credit; `true` where there was some ("additional").
    Traded(bool),
    /// `sellobj` for credit of what she dropped by accident.
    RelinquishForCredit(bool),
    /// `sellobj`: only a part of what the container holds.
    SoldSomeInside,
    /// `sellobj`.
    Sold,
    /// `sellobj` of what she dropped by accident.
    Relinquish,
}

/// Why the shopkeeper does not sell the intact part of a stack (`reject_purchase`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotSold<'a> {
    /// Spoken: what waits, "the one in the bag" with its container, else "this one" or "these".
    Spoken { many: bool, inside: Option<&'a str> },
    /// Shown by a shopkeeper without a voice, or without limbs to point.
    Shown { shk: &'a str, limbs: bool },
}

impl Deal {
    fn en(self, it: &str, amt: i64) -> String {
        let s = plur(amt);
        let additional = match self {
            Deal::Traded(true) | Deal::RelinquishForCredit(true) => "additional ",
            _ => "",
        };
        match self {
            Deal::PaidFor => format!("paid for {it} at a cost of {amt} gold piece{s}."),
            Deal::Bought => format!("bought {it} for {amt} gold piece{s}."),
            Deal::Traded(_) => format!("traded {it} for {amt} zorkmid{s} in {additional}credit."),
            Deal::RelinquishForCredit(_) => {
                format!("relinquish {it} and acquire {amt} zorkmid{s} in {additional}credit.")
            }
            Deal::SoldSomeInside => {
                format!("sold some items inside {it} for {amt} gold piece{s}.")
            }
            Deal::Sold => format!("sold {it} for {amt} gold piece{s}."),
            Deal::Relinquish => {
                format!("relinquish {it} and receive {amt} gold piece{s} in compensation.")
            }
        }
    }

    fn uk(self, it: &str, amt: i64) -> String {
        let zm = currency(amt, Locale::Uk);
        let additional = match self {
            Deal::Traded(true) | Deal::RelinquishForCredit(true) => "додаткового ",
            _ => "",
        };
        match self {
            Deal::PaidFor => format!("заплатили за {it}: {amt} {zm}."),
            Deal::Bought => format!("купили {it} за {amt} {zm}."),
            Deal::Traded(_) => format!("обміняли {it} на {amt} {zm} {additional}кредиту."),
            Deal::RelinquishForCredit(_) => {
                format!("поступаєтеся: {it}, і отримуєте {amt} {zm} {additional}кредиту.")
            }
            Deal::SoldSomeInside => format!("продали дещо з умісту ({it}) за {amt} {zm}."),
            Deal::Sold => format!("продали {it} за {amt} {zm}."),
            Deal::Relinquish => {
                format!("поступаєтеся: {it}, і отримуєте {amt} {zm} відшкодування.")
            }
        }
    }
}

impl Messages {
    /// C `shk_names_obj` (shk.c:3413): "You bought a scroll for 20 gold pieces."; an object just
    /// recognized is named first ("A cloak; you bought it ..."), `new_to_her` telling whether it
    /// is "them".
    pub fn shk_names_obj(
        deal: Deal,
        name: &str,
        amt: i64,
        new_to_her: Option<bool>,
        locale: Locale,
    ) -> String {
        match (locale, new_to_her) {
            (Locale::En, None) => format!("You {}", deal.en(name, amt)),
            (Locale::En, Some(them)) => {
                let it = if them { "them" } else { "it" };
                format!(
                    "{}; you {}",
                    crate::capitalize_first(name),
                    deal.en(it, amt)
                )
            }
            (Locale::Uk, None) => format!("Ви {}", deal.uk(name, amt)),
            (Locale::Uk, Some(them)) => {
                let it = if them { "їх" } else { "це" };
                format!("{}; ви {}", crate::capitalize_first(name), deal.uk(it, amt))
            }
        }
    }

    /// C `paydoname` (objnam.c:2313) of a container with something in it: `name` is its
    /// `doname`; "an unpaid bag and its contents" or "the contents of your bag", and
    /// `just_bought` (C's `no_charge` there) keeps the name as it is.
    pub fn paydoname(name: &str, unpaid: bool, just_bought: bool, locale: Locale) -> String {
        if locale == Locale::Uk {
            return match (just_bought, unpaid) {
                (true, true) => format!("{name} з умістом"),
                (false, true) => format!("{name} з умістом (не оплачено)"),
                _ => format!("уміст вашого майна: {name}"),
            };
        }
        let name = if just_bought {
            name.to_string()
        } else {
            let bare = name.strip_prefix("a ").or(name.strip_prefix("an "));
            let whose = if unpaid { "an unpaid" } else { "your" };
            format!("{whose} {}", bare.unwrap_or(name))
        };
        if unpaid {
            format!("{name} and its contents")
        } else {
            format!("the contents of {name}")
        }
    }

    /// C `menu_pick_pay_items` (shk.c:1716): "Pay for which items?"
    pub fn pay_for_which(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Pay for which items?",
            Locale::Uk => "За що заплатити?",
        }
    }

    /// C `menu_pick_pay_items` (shk.c:1706): "67 Zm, a dwarvish cloak", the price as wide as the
    /// dearest one's.
    pub fn pay_row(cost: i64, width: usize, name: &str, locale: Locale) -> String {
        let unit = match locale {
            Locale::En => "Zm",
            Locale::Uk => "зм",
        };
        format!("{cost:>width$} {unit}, {name}")
    }

    /// C `menu_pick_pay_items` (shk.c:1680, 1693): the headings of the used-up and of the unpaid
    /// items.
    pub fn pay_heading(used_up: bool, many: bool, locale: Locale) -> &'static str {
        match (locale, used_up, many) {
            (Locale::En, true, true) => "Used up items:",
            (Locale::En, true, false) => "Used up item:",
            (Locale::En, false, true) => "Unpaid items:",
            (Locale::En, false, false) => "Unpaid item:",
            (Locale::Uk, true, true) => "Використані речі:",
            (Locale::Uk, true, false) => "Використана річ:",
            (Locale::Uk, false, true) => "Неоплачені речі:",
            (Locale::Uk, false, false) => "Неоплачена річ:",
        }
    }

    /// C `pay_billed_items` (shk.c:2076-2080): not even the cheapest item can be had; `any` of
    /// more than one, `picked` for more than one entry of the bill. Then of the stashed gold.
    pub fn cant_buy_any(any: bool, picked: bool, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let (of, s) = if any { (" any of", "s") } else { ("", "") };
                let which = if picked {
                    "you've picked"
                } else {
                    "on your bill"
                };
                format!("You don't have enough gold to buy{of} the item{s} {which}.")
            }
            Locale::Uk => {
                let what = match (any, picked) {
                    (_, true) => "жодну з узятих речей",
                    (true, false) => "жодну з речей рахунку",
                    (false, false) => "річ із вашого рахунку",
                };
                format!("У вас не досить золота, щоб купити {what}.")
            }
        }
    }

    /// C `pay_billed_items` (shk.c:2082): "Maybe you have some gold stashed away?"
    pub fn maybe_gold_stashed(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Maybe you have some gold stashed away?",
            Locale::Uk => "Може, у вас десь приховано золото?",
        }
    }

    /// C `pay_billed_items` (shk.c:2131): the contents of a container cannot be bought at once.
    pub fn remove_unpaid_items(container: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!(
                "\"You need to remove any unpaid items from that {container} and buy them separately.\""
            ),
            Locale::Uk => format!("«Вийміть неоплачені речі ({container}) і купіть їх окремо.»"),
        }
    }

    /// C `reject_purchase` (shk.c:2424-2446): the used-up part is to be paid for first.
    pub fn pay_for_other_first(what: NotSold, item: &str, angry: bool, locale: Locale) -> String {
        match (locale, what) {
            (Locale::En, NotSold::Spoken { many, inside }) => {
                let which = match (inside, many) {
                    (Some(bag), _) => format!("the one{} in {bag}", if many { "s" } else { "" }),
                    (None, true) => "these".into(),
                    (None, false) => "this one".into(),
                };
                let pay = if angry { "Pay" } else { "Please pay" };
                format!("\"{pay} for the other {item} before buying {which}.\"")
            }
            (Locale::En, NotSold::Shown { shk, limbs }) => {
                let angrily = if angry { "angrily " } else { "" };
                let shows = if limbs { "points out" } else { "motions to" };
                format!("{shk} {angrily}{shows} your bill for the other {item} first.")
            }
            (Locale::Uk, NotSold::Spoken { many, inside }) => {
                let which = match (inside, many) {
                    (Some(bag), _) => format!("те, що всередині ({bag})"),
                    (None, true) => "ці".into(),
                    (None, false) => "це".into(),
                };
                let pay = if angry {
                    "Заплатіть"
                } else {
                    "Будь ласка, заплатіть"
                };
                format!("«{pay} за використане ({item}), перш ніж купувати {which}.»")
            }
            (Locale::Uk, NotSold::Shown { shk, limbs }) => {
                let angrily = if angry { "сердито " } else { "" };
                let shows = if limbs { "вказує" } else { "киває" };
                format!("{shk} {angrily}{shows} спершу на рахунок за використане ({item}).")
            }
        }
    }

    /// C `insufficient_funds` (shk.c:2473): "You don't have gold enough to pay for a cloak."
    pub fn not_gold_enough(seem: bool, credit: bool, item: &str, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let seem = if seem { " seem to" } else { "" };
                let credit = if credit { " or credit" } else { "" };
                format!("You don't{seem} have gold{credit} enough to pay for {item}.")
            }
            Locale::Uk => {
                let seem = if seem { ", здається," } else { "" };
                let credit = if credit { " чи кредиту" } else { "" };
                format!("У вас{seem} не досить золота{credit}, щоб заплатити за {item}.")
            }
        }
    }
}
