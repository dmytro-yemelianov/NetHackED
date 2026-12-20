//! Shops (shk.c, hack.c's `check_special_room`): the bill's cards B1, P1 and P2 hold `bill`, `cost`,
//! `pay` and `sell`; the shopkeeper's S1 and S2 hold `keeper`, `kops`, `special` and `damage`.
//! X1 holds the stubs the other lanes call; each card replaces its own file.

mod bill;
mod cost;
mod damage;
mod keeper;
mod kops;
mod pay;
mod sell;
mod special;
