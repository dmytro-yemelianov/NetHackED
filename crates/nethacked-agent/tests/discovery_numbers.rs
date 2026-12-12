//! GR2-28: the number of a discoveries row is the type's place in C's
//! `disco[]`: the class's base and the order in which the hero met it. Two
//! types with one look differ in no field of their rows but the number, and
//! the number never names the type.
//!
//! C reference: `o_init.c discover_object` (`svd.disco[dindx] = oindx`),
//! `rename_disco` (`any.a_int = dis`).

use nethacked_agent::{ActionArgs, AgentSession, DiscoveryRow};
use nethacked_data::ItemKindId as K;

/// The rows of a hero who met `first`, then `second`, both gray stones.
fn rows_after(first: K, second: K) -> (AgentSession, Vec<DiscoveryRow>) {
    let mut s = AgentSession::new(7).unwrap();
    for kind in [first, second] {
        s.world_mut().discover_object(kind, false, true, false);
    }
    let rows = s.discovery_rows(Some('*'));
    (s, rows.into_iter().filter(|r| r.kind == "row").collect())
}

#[test]
fn two_types_with_one_look_differ_only_in_their_order_of_discovery() {
    let (_, a) = rows_after(K::LUCKSTONE, K::LOADSTONE);
    let (_, b) = rows_after(K::LOADSTONE, K::LUCKSTONE);
    assert_eq!(a.len(), 2, "{a:?}");
    // one look, one row text, whichever type it is
    assert_eq!(a[0].text, a[1].text);
    assert_eq!(a[0].text, b[0].text);
    for rows in [&a, &b] {
        let (first, second) = (rows[0].number.unwrap(), rows[1].number.unwrap());
        assert_eq!(second, first + 1, "the order of discovery: {rows:?}");
    }
    // the same numbers whichever type came first: they tell no type
    assert_eq!(
        a.iter().map(|r| r.number).collect::<Vec<_>>(),
        b.iter().map(|r| r.number).collect::<Vec<_>>()
    );
    assert_eq!(
        serde_json::to_string(&a).unwrap(),
        serde_json::to_string(&b).unwrap()
    );
}

#[test]
fn a_number_names_the_type_the_hero_met_at_that_place() {
    for (first, second) in [(K::LUCKSTONE, K::LOADSTONE), (K::LOADSTONE, K::LUCKSTONE)] {
        let (mut s, rows) = rows_after(first, second);
        let args = ActionArgs {
            text: Some(format!("{} mine", rows[1].number.unwrap())),
            ..Default::default()
        };
        let action = s.parse_named("rename_discovery", &args).unwrap();
        s.step(action).unwrap();
        let w = s.world();
        assert_eq!(w.oc_uname(second), Some("mine"));
        assert_eq!(w.oc_uname(first), None);
    }
}

#[test]
fn a_number_no_row_gave_is_refused() {
    let (mut s, _) = rows_after(K::LUCKSTONE, K::LOADSTONE);
    for number in [0, 17, 4000] {
        let args = ActionArgs {
            text: Some(format!("{number} mine")),
            ..Default::default()
        };
        let action = s.parse_named("rename_discovery", &args).unwrap();
        s.step(action).unwrap();
        for kind in [K::LUCKSTONE, K::LOADSTONE] {
            assert_eq!(s.world().oc_uname(kind), None, "{number}");
        }
    }
}
