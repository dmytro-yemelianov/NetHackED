//! Counted things: the Ukrainian forms for a number, and sums of money.

use nethacked_types::Locale;

/// The Ukrainian noun form for `n` (1, 2-4, 5+).
fn uk_form<'a>(n: i64, one: &'a str, few: &'a str, many: &'a str) -> &'a str {
    let (m10, m100) = (n.abs() % 10, n.abs() % 100);
    if m10 == 1 && m100 != 11 {
        one
    } else if (2..=4).contains(&m10) && !(12..=14).contains(&m100) {
        few
    } else {
        many
    }
}

/// `n` and the Ukrainian noun form for it (1, 2-4, 5+).
pub(crate) fn uk_n(n: i64, one: &str, few: &str, many: &str) -> String {
    format!("{n} {}", uk_form(n, one, few, many))
}

/// C `currency(amount)`: "zorkmid" for exactly one, else the plural. A
/// hallucinating hero's draw is the caller's ([`hallucinated_currency`]).
// C: invent.c currency
pub fn currency(amount: impl Into<i64>, locale: Locale) -> &'static str {
    match (locale, amount.into()) {
        (Locale::En, 1) => "zorkmid",
        (Locale::En, _) => "zorkmids",
        (Locale::Uk, n) => uk_form(n, "зоркмід", "зоркміди", "зоркмідів"),
    }
}

/// C `currencies[]` (invent.c:1521-1543), verbatim and in order; a
/// hallucinating hero's `currency()` rolls one of them (invent.c:1550).
pub const CURRENCIES: [&str; 21] = [
    "Altarian Dollar",
    "Ankh-Morpork Dollar",
    "auric",
    "buckazoid",
    "cirbozoid",
    "credit chit",
    "cubit",
    "Flanian Pobble Bead",
    "fretzer",
    "imperial credit",
    "Hong Kong Luna Dollar",
    "kongbuck",
    "nanite",
    "quatloo",
    "simoleon",
    "solari",
    "spacebuck",
    "sporebuck",
    "Triganic Pu",
    "woolong",
    "zorkmid",
];

/// C `currency(amount)` of a hallucinating hero: `CURRENCIES[roll]`, its
/// `ROLL_FROM` (hack.h:1493), plural unless the amount is 1 (invent.c:1551).
/// For every entry C `makeplural` (objnam.c:2836-3022) reaches only its
/// default arm, a lowercase "s" (objnam.c:3015-3016). Not translated.
// C: part of `currency` (invent.c)
pub fn hallucinated_currency(roll: usize, amount: i64) -> String {
    let unit = CURRENCIES[roll % CURRENCIES.len()];
    if amount == 1 {
        unit.to_string()
    } else {
        format!("{unit}s")
    }
}
