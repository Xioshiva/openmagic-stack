//! Rules scenarios with real cards, on the same table as the ones in
//! `crates/core/tests/rules`. Each test names the rule it checks.
#![cfg(feature = "magic")]

mod aiming;
mod asking;
mod asking_more;
mod battles;
mod battles_more;
mod changes;
mod commander;
mod copying;
mod copying_more;
mod drawing;
mod drawing_more;
mod elsewhere;
mod given;
mod having;
mod hidden;
mod hidden_more;
mod jailer;
mod keyword_actions;
mod keyword_costs;
mod keywords;
mod merged_more;
mod merging;
mod permissions;
mod permissions_more;
mod phasing;
mod rare;
mod rare_more;
mod real;
mod remembering;
mod results;
mod rooms;
mod rooms_more;
mod searching;
mod sums;
#[allow(dead_code)]
#[path = "../../../core/tests/rules/table.rs"]
mod table;
mod this_way;
mod turned_over;
mod waiting;
mod wordings;
