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

/// C `currency(amount)`: "zorkmid" for exactly one, else the plural. Not
/// modelled: the currencies of a hallucinating hero (M8), which need a draw;
/// the usage fee of a wand has its own.
// C: invent.c currency
pub fn currency(amount: impl Into<i64>, locale: Locale) -> &'static str {
    match (locale, amount.into()) {
        (Locale::En, 1) => "zorkmid",
        (Locale::En, _) => "zorkmids",
        (Locale::Uk, n) => uk_form(n, "зоркмід", "зоркміди", "зоркмідів"),
    }
}
