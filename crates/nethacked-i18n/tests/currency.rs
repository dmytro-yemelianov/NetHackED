//! C `currency` (invent.c:1546): "zorkmid" for exactly one, in every line
//! that names a sum. Ukrainian has three forms (1, 2 to 4, 5 and more).

use nethacked_i18n::{currency, Locale, Messages};

/// Every line with a sum of `n` zorkmids.
fn lines(n: u32, locale: Locale) -> Vec<String> {
    let wallet = Messages::enl_ac_gold(10, n, 0, locale).remove(1);
    let mut lines = vec![
        Messages::unpaid_cost(n, currency(n, locale), locale),
        Messages::cost_line('a', "a fedora", n, currency(n, locale)),
        Messages::total_cost(n, currency(n, locale), locale),
        Messages::credit_change(true, n.into(), currency(n, locale), locale),
        Messages::shop_debt(Some(("Asidonhopo", n.into(), currency(n, locale))), locale),
        wallet,
    ];
    if locale == Locale::Uk {
        // C gives a valuable's worth in currency(2L) (end.c:1511)
        let worth = i64::from(n);
        lines.push(Messages::valuable_worth(1, "ruby", false, worth, locale));
    }
    lines
}

#[test]
fn one_zorkmid_is_singular_in_every_line() {
    for (n, unit) in [
        (1, "zorkmid"),
        (2, "zorkmids"),
        (11, "zorkmids"),
        (21, "zorkmids"),
    ] {
        for line in lines(n, Locale::En) {
            let words: Vec<&str> = line.split(|c: char| !c.is_alphanumeric()).collect();
            let sum = words
                .windows(2)
                .any(|w| w == [n.to_string().as_str(), unit]);
            assert!(sum, "{n} {unit}: {line}");
        }
    }
    let worth = Messages::valuable_worth(1, "ruby", false, 1, Locale::En);
    assert_eq!(worth, "       1 ruby (worth 1 zorkmids),");
}

#[test]
fn ukrainian_counts_zorkmids_in_three_forms() {
    let one = [1, 21, 101].map(|n| (n, "зоркмід"));
    let few = [2, 4, 33, 102].map(|n| (n, "зоркміди"));
    let many = [5, 11, 12, 14, 20, 25, 111, 113].map(|n| (n, "зоркмідів"));
    for (n, unit) in one.into_iter().chain(few).chain(many) {
        for line in lines(n, Locale::Uk) {
            let words: Vec<&str> = line.split(|c: char| !c.is_alphanumeric()).collect();
            let sum = words
                .windows(2)
                .any(|w| w == [n.to_string().as_str(), unit]);
            assert!(sum, "{n} {unit}: {line}");
        }
    }
}
