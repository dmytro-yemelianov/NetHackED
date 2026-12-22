//! The lines of `#pay` (card P1): C shk.c `dopay`, `pay_billed_items`, `credit_report`,
//! `shopper_financial_report` and `money2u`.

use nethacked_types::Locale;

use super::super::shk::plur;
use crate::{currency, Messages};

mod purchase;
mod sell;

pub use purchase::{Deal, NotSold};
pub use sell::{Offer, SoldInside, Takes};

/// What `dopay` says before a debt or a bill is paid. `shk` is `shkname`, or `Shknam` where the
/// line begins with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PayLine<'a> {
    /// shk.c:1786.
    NoShopkeeper,
    /// shk.c:1791.
    CantSee,
    /// shk.c:1812.
    NotNear(&'a str),
    /// shk.c:1821.
    PayWhom,
    /// shk.c:1829.
    TryAgain,
    /// shk.c:1833.
    Generous,
    /// shk.c:1838: `true` for a blind hero.
    CantSense(bool),
    /// shk.c:1842.
    NoOneThere,
    /// shk.c:1846: a monster that keeps no shop.
    NotInterested(&'a str),
    /// shk.c:1850.
    TooFar(&'a str),
    /// shk.c:1871: `true` for "seems to be napping".
    Napping(&'a str, bool),
    /// shk.c:1879, 1914.
    OweNothing(&'a str),
    /// shk.c:1883.
    GoldStashed,
    /// shk.c:1897.
    GoldHidden,
    /// shk.c:1900.
    NotSatisfied(&'a str),
    /// shk.c:1918.
    AfterBlood(&'a str),
    /// shk.c:1927: his.
    ShopRobbed(&'a str),
    /// shk.c:1929: partially, the shopkeeper, his.
    Compensate(bool, &'a str, &'a str),
    /// shk.c:1937.
    AfterYourHide(&'a str),
    /// shk.c:1945: the shopkeeper, him.
    Appease(&'a str, &'a str),
    /// shk.c:1954.
    AngryAsEver(&'a str),
    /// shk.c:1989: gold seems short, credit there was.
    DebtTooDear(bool, bool),
    /// shk.c:1997.
    DebtCovered,
    /// shk.c:2002.
    DebtPaid,
    /// shk.c:2010.
    DebtOffset,
    /// shk.c:2011.
    RemainderPaid,
}

/// C `no_money` and the lines like it: what the hero has none of. `seem` where gold is stashed
/// away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoGold<'a> {
    /// shk.c:1881: "You have no gold."
    NoGold,
    /// shk.c:1493 `no_money`.
    Moreover,
    /// shk.c:1494 `not_enough_money`: him. `seem` is not said.
    NotEnoughFor(&'a str),
    /// shk.c:2063, 2464: "no gold or credit", and " left" after a payment.
    NorCredit(bool),
}

impl PayLine<'_> {
    fn en(self) -> String {
        use PayLine as P;
        match self {
            P::NoShopkeeper => {
                "There appears to be no shopkeeper here to receive your payment.".into()
            }
            P::CantSee => "You can't see...".into(),
            P::NotNear(shk) => format!("{shk} is not near enough to receive your payment."),
            P::PayWhom => "Pay whom?".into(),
            P::TryAgain => "Try again...".into(),
            P::Generous => "You are generous to yourself.".into(),
            P::CantSense(blind) => {
                let verb = if blind { "sense" } else { "see" };
                format!("You can't {verb} anyone there.")
            }
            P::NoOneThere => "There is no one there to receive your payment.".into(),
            P::NotInterested(mon) => format!("{mon} is not interested in your payment."),
            P::TooFar(shk) => format!("{shk} is too far to receive your payment."),
            P::Napping(shk, true) => format!("{shk} seems to be napping."),
            P::Napping(shk, false) => format!("{shk} doesn't respond."),
            P::OweNothing(shk) => format!("You do not owe {shk} anything."),
            P::GoldStashed => "But you have some gold stashed away.".into(),
            P::GoldHidden => "But you have hidden gold!".into(),
            P::NotSatisfied(he) => format!("Unfortunately, {he} doesn't look satisfied."),
            P::AfterBlood(shk) => format!("{shk} is after blood, not gold!"),
            P::ShopRobbed(his) => format!("But since {his} shop has been robbed recently,"),
            P::Compensate(partially, shk, his) => {
                let partially = if partially { "partially " } else { "" };
                format!("you {partially}compensate {shk} for {his} losses.")
            }
            P::AfterYourHide(shk) => format!("{shk} is after your hide, not your gold!"),
            P::Appease(shk, him) => {
                format!("You try to appease {shk} by giving {him} 1000 gold pieces.")
            }
            P::AngryAsEver(shk) => format!("But {shk} is as angry as ever."),
            P::DebtTooDear(seem, credit) => {
                let seem = if seem { " seem to" } else { "" };
                let credit = if credit { " or credit" } else { "" };
                format!("But you don't{seem} have enough gold{credit}.")
            }
            P::DebtCovered => "Your debt is covered by your credit.".into(),
            P::DebtPaid => "You pay that debt.".into(),
            P::DebtOffset => "That debt is partially offset by your credit.".into(),
            P::RemainderPaid => "You pay the remainder.".into(),
        }
    }

    fn uk(self) -> String {
        use PayLine as P;
        match self {
            P::NoShopkeeper => "Тут, здається, немає крамаря, який прийняв би вашу плату.".into(),
            P::CantSee => "Ви не бачите...".into(),
            P::NotNear(shk) => format!("{shk} не досить близько, щоб прийняти вашу плату."),
            P::PayWhom => "Кому заплатити?".into(),
            P::TryAgain => "Спробуйте ще раз...".into(),
            P::Generous => "Ви щедрі до себе.".into(),
            P::CantSense(blind) => {
                let verb = if blind {
                    "відчуваєте"
                } else {
                    "бачите"
                };
                format!("Ви нікого там не {verb}.")
            }
            P::NoOneThere => "Там нікому прийняти вашу плату.".into(),
            P::NotInterested(mon) => format!("{mon} не цікавиться вашою платою."),
            P::TooFar(shk) => format!("{shk} надто далеко, щоб прийняти вашу плату."),
            P::Napping(shk, true) => format!("{shk}, здається, дрімає."),
            P::Napping(shk, false) => format!("{shk} не відповідає."),
            P::OweNothing(shk) => format!("Ви нічого не винні: {shk} не має до вас рахунку."),
            P::GoldStashed => "Але у вас є трохи прихованого золота.".into(),
            P::GoldHidden => "Але ви приховали золото!".into(),
            P::NotSatisfied(he) => format!("На жаль, {he} не виглядає вдоволено."),
            P::AfterBlood(shk) => format!("{shk} прагне крові, а не золота!"),
            P::ShopRobbed(his) => format!("Але оскільки {his} крамницю нещодавно пограбували,"),
            P::Compensate(partially, shk, his) => {
                let partially = if partially { "частково " } else { "" };
                format!("ви {partially}відшкодовуєте {his} збитки ({shk}).")
            }
            P::AfterYourHide(shk) => format!("{shk} полює на вашу шкуру, а не на золото!"),
            P::Appease(shk, him) => {
                format!("Ви намагаєтеся задобрити {him}, віддавши 1000 золотих ({shk}).")
            }
            P::AngryAsEver(shk) => format!("Але {shk} гнівається, як і раніше."),
            P::DebtTooDear(seem, credit) => {
                let seem = if seem { ", здається," } else { "" };
                let credit = if credit { " чи кредиту" } else { "" };
                format!("Але у вас{seem} не досить золота{credit}.")
            }
            P::DebtCovered => "Ваш борг покрито вашим кредитом.".into(),
            P::DebtPaid => "Ви сплачуєте цей борг.".into(),
            P::DebtOffset => "Цей борг частково покрито вашим кредитом.".into(),
            P::RemainderPaid => "Ви сплачуєте решту.".into(),
        }
    }
}

impl Messages {
    /// C `dopay` (shk.c:1743): the lines up to the bill.
    pub fn pay_line(line: PayLine, locale: Locale) -> String {
        match locale {
            Locale::En => line.en(),
            Locale::Uk => line.uk(),
        }
    }

    /// The hero has no gold, or too little of it: [`NoGold`].
    pub fn no_gold(what: NoGold, seem: bool, locale: Locale) -> String {
        let en = locale == Locale::En;
        let seem = match (seem, en) {
            (false, _) => "",
            (true, true) => "seem to ",
            (true, false) => ", здається,",
        };
        match (what, en) {
            (NoGold::NoGold, true) => format!("You {seem}have no gold."),
            (NoGold::NoGold, false) => format!("У вас{seem} немає золота."),
            (NoGold::Moreover, true) => format!("Moreover, you {seem}have no gold."),
            (NoGold::Moreover, false) => format!("До того ж у вас{seem} немає золота."),
            (NoGold::NotEnoughFor(him), true) => {
                format!("Besides, you don't have enough to interest {him}.")
            }
            (NoGold::NotEnoughFor(him), false) => {
                format!("Крім того, у вас замало, щоб зацікавити {him}.")
            }
            (NoGold::NorCredit(left), true) => {
                let left = if left { " left" } else { "" };
                format!("You {seem}have no gold or credit{left}.")
            }
            (NoGold::NorCredit(left), false) => {
                let left = if left { " більше" } else { "" };
                format!("У вас{seem}{left} немає ні золота, ні кредиту.")
            }
        }
    }

    /// C `dopay` (shk.c:1888-1895): "You give Asidonhopo the 20 gold pieces he asked for.", or
    /// without the sum "all your gold", " openly kept" when some is stashed.
    pub fn you_give_shk(
        shk: &str,
        asked: Option<(i64, &str)>,
        stashed: bool,
        locale: Locale,
    ) -> String {
        match (locale, asked) {
            (Locale::En, Some((amt, he))) => {
                format!(
                    "You give {shk} the {amt} gold piece{} {he} asked for.",
                    plur(amt)
                )
            }
            (Locale::En, None) => {
                let kept = if stashed { " openly kept" } else { "" };
                format!("You give {shk} all your{kept} gold.")
            }
            (Locale::Uk, Some((amt, he))) => {
                let unit = currency(amt, locale);
                format!("Ви віддаєте {amt} {unit}, як {he} і просить ({shk}).")
            }
            (Locale::Uk, None) => {
                let kept = if stashed {
                    " неприховане"
                } else {
                    ""
                };
                format!("Ви віддаєте все своє{kept} золото ({shk}).")
            }
        }
    }

    /// C `dopay` (shk.c:1970-1984): "You owe Asidonhopo 20 zorkmids for the use of
    /// merchandise."; the shop's gold in the debt is `Some(whole)`.
    pub fn you_owe_debt(
        shk: &str,
        (debt, unit): (i64, &str),
        gold: Option<bool>,
        locale: Locale,
    ) -> String {
        let why = match (locale, gold) {
            (Locale::En, Some(true)) => "you picked up in the store",
            (Locale::En, Some(false)) => "for gold picked up and the use of merchandise",
            (Locale::En, None) => "for the use of merchandise",
            (Locale::Uk, Some(true)) => "які підібрали в крамниці",
            (Locale::Uk, Some(false)) => "за підібране золото й користування товаром",
            (Locale::Uk, None) => "за користування товаром",
        };
        match locale {
            Locale::En => format!("You owe {shk} {debt} {unit} {why}."),
            Locale::Uk => format!("Ви винні {debt} {unit}, {why} ({shk})."),
        }
    }

    /// C `dopay` (shk.c:2031-2041): the thanks of a shopkeeper, spoken, or nodded (`his`) by one
    /// that cannot speak or to a deaf hero.
    pub fn shk_thanks(
        shk: &str,
        shop: &str,
        nods: Option<&str>,
        surcharge: bool,
        locale: Locale,
    ) -> String {
        let end = if surcharge { "." } else { "!" };
        match (locale, nods) {
            (Locale::En, None) => {
                let shks = crate::grammar::s_suffix(shk);
                format!("\"Thank you for shopping in {shks} {shop}{end}\"")
            }
            (Locale::En, Some(his)) => {
                let how = if surcharge { "" } else { " appreciatively" };
                format!("{shk} nods{how} at you for shopping in {his} {shop}{end}")
            }
            (Locale::Uk, None) => format!("«{shk} дякує вам за покупку: {shop}{end}»"),
            (Locale::Uk, Some(his)) => {
                let how = if surcharge { "" } else { " вдячно" };
                format!("{shk}{how} киває вам за покупку в {his} крамниці: {shop}{end}")
            }
        }
    }

    /// C `credit_report` (shk.c:643-656): "Your credit has been reduced by 5 zorkmids.", or the
    /// debt has increased.
    pub fn credit_change(credit: bool, amt: i64, unit: &str, locale: Locale) -> String {
        match (locale, credit) {
            (Locale::En, true) => format!("Your credit has been reduced by {amt} {unit}."),
            (Locale::En, false) => format!("Your debt has increased by {amt} {unit}."),
            (Locale::Uk, true) => format!("Ваш кредит зменшився на {amt} {unit}."),
            (Locale::Uk, false) => format!("Ваш борг зріс на {amt} {unit}."),
        }
    }

    /// C `shopper_financial_report` (shk.c:1013): neither credit nor debt.
    pub fn no_credit_or_debt(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You have no credit or debt in here.",
            Locale::Uk => "У вас тут немає ні кредиту, ні боргу.",
        }
    }

    /// C `shopper_financial_report` (shk.c:1026-1030): the credit at a shop, or none here.
    pub fn shop_credit(credit: Option<(i64, &str, &str, &str)>, locale: Locale) -> String {
        match (locale, credit) {
            (Locale::En, Some((amt, unit, shk, shop))) => {
                let shks = crate::grammar::s_suffix(shk);
                format!("You have {amt} {unit} credit at {shks} {shop}.")
            }
            (Locale::En, None) => "You have no credit in here.".into(),
            (Locale::Uk, Some((amt, unit, shk, shop))) => {
                format!("У вас {amt} {unit} кредиту: {shk}, {shop}.")
            }
            (Locale::Uk, None) => "У вас тут немає кредиту.".into(),
        }
    }

    /// C `shopper_financial_report` (shk.c:1031-1034): the debt to a shopkeeper, or none here.
    pub fn shop_debt(debt: Option<(&str, i64, &str)>, locale: Locale) -> String {
        match (locale, debt) {
            (Locale::En, Some((shk, amt, unit))) => format!("You owe {shk} {amt} {unit}."),
            (Locale::En, None) => "You don't owe any gold here.".into(),
            (Locale::Uk, Some((shk, amt, unit))) => format!("Ви винні {amt} {unit} ({shk})."),
            (Locale::Uk, None) => "Ви тут не винні золота.".into(),
        }
    }

    /// C `money2u` (shk.c:206): "You have no room for the gold!"
    pub fn no_room_for_the_gold(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You have no room for the gold!",
            Locale::Uk => "У вас немає місця для золота!",
        }
    }
}
