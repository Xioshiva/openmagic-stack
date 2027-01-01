//! "Each player ...": what several players choose, keep and lose, in turn
//! order (rule 101.4), and who sits where.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn permanent(name: &str, types: &[&str]) -> Json {
    if types.contains(&"creature") {
        return with(creature(name, 2, 2), json!({ "types": types }));
    }
    card(name, json!({ "types": types }))
}

/// Puts the spell on the stack and lets it resolve up to its first question.
fn begin(t: &mut Table, name: &str) {
    t.cast(A, name, &[]);
    t.resolve();
}

fn names(t: &Table) -> Vec<String> {
    let name = |c: &Choice| match c {
        Choice::Object(id) => t.game.name(*id).to_string(),
        Choice::Target(Target::Object(id)) => t.game.name(*id).to_string(),
        Choice::Target(Target::Player(p)) => p.to_string(),
        c => format!("{c:?}"),
    };
    let mut all: Vec<String> = t.options().iter().map(name).collect();
    all.sort();
    all
}

/// The player who is asked chooses this.
fn choose(t: &mut Table, who: PlayerId, name: &str) {
    assert_eq!(t.asked_player(), who, "asked: {:?}", t.kind());
    let is = |c: &&Choice| matches!(c, Choice::Object(id) if t.game.name(*id) == name);
    let c = t.options().iter().find(is).cloned();
    t.submit(c.unwrap_or_else(|| panic!("{name} is not among {:?}", names(t))));
}

const KINDS: [&str; 4] = ["artifact", "creature", "enchantment", "land"];

/// "Each player chooses an artifact, a creature, ... they control, then
/// sacrifices the rest."
fn one_of_each(limit: &[&str], more: Json) -> Json {
    let kinds: Vec<Json> = limit.iter().map(|k| json!({ "type": k })).collect();
    let mut pick = json!({
        "from": {"each": {"controlled_by": "that_player"}},
        "who": "each_player",
        "limit": {"each_of": kinds}
    });
    pick.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    let all = json!({"cards_in": {"zone": "battlefield", "who": "each_player", "filter": "any"}});
    instant(
        "Flood",
        &[],
        json!([{ "pick": pick }, {"controller_sacrifices": {"except": [all, "picked"]}}]),
    )
}

fn things() -> Vec<Json> {
    vec![
        permanent("Golem", &["artifact", "creature"]),
        permanent("Bear", &["creature"]),
        permanent("Cup", &["artifact"]),
        permanent("Oath", &["enchantment"]),
        permanent("Hill", &["land"]),
    ]
}

/// Something with two types can be both of the choices, or only one of them.
#[test]
fn one_can_stand_for_two_types() {
    let cards = || [things(), vec![one_of_each(&KINDS, json!({}))]].concat();
    let start = || {
        let mut t = game(cards())
            .field(A, &["Golem", "Bear", "Cup", "Hill"])
            .field(B, &["Oath", "Hill", "Hill"])
            .hand(A, &["Flood"])
            .start();
        begin(&mut t, "Flood");
        t
    };
    // The golem as both.
    let mut t = start();
    choose(&mut t, A, "Golem");
    choose(&mut t, A, "Hill");
    assert!(t.options().contains(&Choice::Done), "{:?}", names(&t));
    t.submit(Choice::Done);
    choose(&mut t, B, "Oath");
    choose(&mut t, B, "Hill");
    t.whatever();
    assert!(t.lives("Golem") && t.lives("Oath"));
    assert!(t.in_graveyard(A, "Bear") && t.in_graveyard(A, "Cup"));
    assert_eq!(t.all_on_field("Hill").len(), 2);

    // The golem as the artifact and the bear as the creature.
    let mut t = start();
    choose(&mut t, A, "Golem");
    choose(&mut t, A, "Bear");
    choose(&mut t, A, "Hill");
    assert_eq!(t.asked_player(), B);
    choose(&mut t, B, "Hill");
    choose(&mut t, B, "Oath");
    t.whatever();
    assert!(t.lives("Golem") && t.lives("Bear") && t.in_graveyard(A, "Cup"));
}

/// Nobody can leave a type out that they have, unless it says "up to".
#[test]
fn a_type_that_is_there_has_to_be_chosen() {
    let start = |more: Json| {
        let cards = [things(), vec![one_of_each(&KINDS, more)]].concat();
        let mut t = game(cards).field(A, &["Bear", "Cup"]).hand(A, &["Flood"]).start();
        begin(&mut t, "Flood");
        t
    };
    let mut t = start(json!({}));
    if t.asked() != "priority" {
        assert!(!t.options().contains(&Choice::Done), "{:?}", names(&t));
        t.whatever();
    }
    assert!(t.lives("Bear") && t.lives("Cup"));

    let mut t = start(json!({"up_to": true, "count": 4}));
    choose(&mut t, A, "Bear");
    t.submit(Choice::Done);
    t.whatever();
    assert!(t.lives("Bear") && t.in_graveyard(A, "Cup"));
}

/// "For each player, you choose ... that player controls."
#[test]
fn one_player_decides_for_all() {
    let spell = one_of_each(&["creature"], json!({"chosen_by": "you"}));
    let mut t = game([things(), vec![spell]].concat())
        .players(3)
        .field(A, &["Bear", "Golem"])
        .field(B, &["Bear", "Golem"])
        .field(C, &["Bear", "Golem"])
        .hand(A, &["Flood"])
        .start();
    begin(&mut t, "Flood");
    choose(&mut t, A, "Golem");
    choose(&mut t, A, "Bear");
    choose(&mut t, A, "Bear");
    t.whatever();
    let kept = |n: &str| {
        let who = t.all_on_field(n);
        who.iter()
            .map(|i| t.game.characteristics(*i).unwrap().controller)
            .collect::<Vec<_>>()
    };
    assert_eq!((kept("Golem"), kept("Bear")), (vec![A], vec![B, C]));
}

/// "Each opponent chooses a creature that hasn't been chosen."
#[test]
fn nobody_chooses_the_same_again() {
    let pick = json!({"pick": {"from": {"each": {"type": "creature"}}, "who": "each_player", "apart": true}});
    let spell = instant("Draft", &[], json!([pick, {"return_to_hand": "picked"}]));
    let mut t = game([things(), vec![spell]].concat())
        .field(A, &["Bear", "Golem"])
        .hand(A, &["Draft"])
        .start();
    begin(&mut t, "Draft");
    choose(&mut t, A, "Golem");
    // Only the bear is left, whether B is asked or not.
    if t.asked() != "priority" {
        assert_eq!(names(&t), ["Bear"]);
        choose(&mut t, B, "Bear");
    }
    assert!(t.holds(A, "Bear") && t.holds(A, "Golem"));
}

fn lands_of(who: &str) -> Json {
    json!({"cards_in": {"zone": "battlefield", "who": who, "filter": {"type": "land"}}})
}

/// The lowest and the highest number among some players.
#[test]
fn the_lowest_and_the_highest() {
    let of = |what: &str| json!({ what: {"among": "each_player", "value": {"count_sel": lands_of("that_player")}}});
    let spell = |name: &str, what: &str| instant(name, &[], json!([{"gain_life": {"amount": of(what)}}]));
    let mut t = game([things(), vec![spell("Low", "lowest"), spell("High", "highest")]].concat())
        .players(3)
        .field(A, &["Hill", "Hill"])
        .field(B, &["Hill", "Hill", "Hill"])
        .field(C, &["Hill"])
        .hand(A, &["Low", "High"])
        .start();
    t.cast_and_resolve(A, "Low", &[]);
    assert_eq!(t.life(A), 21);
    t.cast_and_resolve(A, "High", &[]);
    assert_eq!(t.life(A), 24);
    // Somebody who has left counts for nothing.
    let mut t = game([things(), vec![spell("Low", "lowest")]].concat())
        .players(3)
        .field(A, &["Hill", "Hill"])
        .field(B, &["Hill", "Hill", "Hill"])
        .hand(A, &["Low"])
        .start();
    t.leave(C);
    t.cast_and_resolve(A, "Low", &[]);
    assert_eq!(t.life(A), 22);
}

/// "Starting with you", "the player to your left" and "to your right", also on
/// the turn of somebody else, and over an empty seat.
#[test]
fn who_sits_where() {
    let loses = |name: &str, who: Json| instant(name, &[], json!([{"lose_life": {"amount": 1, "who": who}}]));
    let cards = vec![
        loses("Left", json!({"left_of": "you"})),
        loses("Right", json!({"right_of": "you"})),
    ];
    let mut t = game(cards)
        .players(4)
        .hand(B, &["Left", "Left", "Right", "Right"])
        .start();
    let lives = |t: &Table| [A, B, C, D].map(|p| 20 - t.life(p));
    t.cast_and_resolve(B, "Left", &[]);
    assert_eq!(lives(&t), [0, 0, 1, 0]);
    t.cast_and_resolve(B, "Right", &[]);
    assert_eq!(lives(&t), [1, 0, 1, 0]);
    t.leave(C);
    t.cast_and_resolve(B, "Left", &[]);
    assert_eq!(lives(&t)[3], 1);
    t.cast_and_resolve(B, "Right", &[]);
    assert_eq!(lives(&t)[0], 2);
}

/// Also one after the other in a `for_each`, and with "the next opponent in
/// turn order" in front.
#[test]
fn starting_with_somebody_else() {
    let from_you = json!({"starting_with": "you"});
    let others = json!({"except": [from_you.clone(), "you"]});
    let orders = [
        ("Mine", from_you, vec![B, C, D, A]),
        ("Left", json!({"starting_with": {"left_of": "you"}}), vec![C, D, A, B]),
        ("Others", others.clone(), vec![C, D, A]),
        ("Last", json!({"together": [others, "you"]}), vec![C, D, A, B]),
        ("Any", json!("each_player"), vec![A, B, C, D]),
    ];
    for (name, who, order) in orders {
        let pick = |who: Json| json!({"pick": {"from": {"each": {"type": "creature"}}, "who": who}});
        let cards = [
            things(),
            vec![
                instant("All", &[], json!([pick(who.clone())])),
                instant(
                    "Each",
                    &[],
                    json!([{"for_each": {"of": who, "do": [pick(json!("that_player"))]}}]),
                ),
            ],
        ];
        for spell in ["All", "Each"] {
            let mut t = game(cards.concat())
                .players(4)
                .field(A, &["Bear", "Golem"])
                .hand(B, &[spell])
                .start();
            t.cast(B, spell, &[]);
            t.resolve();
            let mut asked = vec![];
            while !t.has_priority() {
                asked.push(t.asked_player());
                t.submit(t.options()[0].clone());
            }
            assert_eq!(asked, order, "{name} {spell}");
        }
    }
}

/// "For as long as anybody does it, repeat this process", and what was done is
/// told by a note.
#[test]
fn it_goes_on_while_somebody_does_it() {
    let hand = json!({"cards_in": {"zone": "hand", "who": "that_player"}});
    let one = json!([
        {"pick": {"who": "that_player", "from": hand, "what": {"type": "creature"}, "up_to": true}},
        {"if": {"is": {"at_least": [{"count_sel": "picked"}, 1]}, "then": [{"put_onto_battlefield": {"what": "picked"}}, {"note": "one"}]}}
    ]);
    let round = json!([
        {"note": "none"},
        {"for_each": {"of": "each_player", "do": one}},
        {"if": {"is": {"chose": "one"}, "then": ["again"]}}
    ]);
    let spell = instant("Party", &[], json!([{"repeat": {"do": round}}]));
    let mut t = game([things(), vec![spell]].concat())
        .hand(A, &["Bear", "Party", "Golem"])
        .hand(B, &["Bear", "Bear"])
        .start();
    begin(&mut t, "Party");
    choose(&mut t, A, "Bear");
    t.submit(Choice::Done);
    // A did something, so everybody is asked again.
    assert_eq!(t.asked_player(), A);
    t.submit(Choice::Done);
    choose(&mut t, B, "Bear");
    t.submit(Choice::Done);
    choose(&mut t, B, "Bear");
    t.submit(Choice::Done);
    assert_eq!(t.asked(), "priority");
    assert_eq!((t.all_on_field("Bear").len(), t.holds(A, "Golem")), (3, true));
}

/// "Each player may pay any amount of mana. Each player draws as many cards as
/// the total paid", and "... that much".
#[test]
fn what_everybody_paid() {
    let pay = json!({"pay": {"who": "each_player", "cost": [{"mana": "{X}"}], "then": [{"add_up": "x"}]}});
    let all = instant(
        "Together",
        &[],
        json!([pay, {"draw": {"who": "each_player", "count": {"added_up": "each_player"}}}]),
    );
    let own = instant(
        "Alone",
        &[],
        json!([pay, {"draw": {"who": "each_player", "count": {"added_up": "whom"}}}]),
    );
    let run = |name: &str| {
        let cards = vec![all.clone(), own.clone(), mana_rock("Rock", "{C}{C}{C}")];
        let mut t = game(cards)
            .field(A, &["Rock"])
            .field(B, &["Rock"])
            .hand(A, &[name])
            .start();
        begin(&mut t, name);
        for (who, n) in [(A, 1), (B, 2)] {
            assert_eq!(t.asked_player(), who);
            while t.options().contains(&Choice::Yes) {
                t.yes();
            }
            t.submit(Choice::Number(n));
            while !t.has_priority() && t.asked() == "pay_mana" {
                t.submit(Choice::AutoPay);
            }
        }
        (t.hand_size(A), t.hand_size(B))
    };
    assert_eq!(run("Together"), (3, 3));
    assert_eq!(run("Alone"), (1, 2));
}

/// Parts of a number, rounded, and life totals that are not the same for all.
#[test]
fn a_third_of_it() {
    let third = |up: bool| json!({"share": {"of": {"life_of": "whom"}, "parts": 3, "rounded_up": up}});
    let spell = |name: &str, up| {
        instant(
            name,
            &[],
            json!([{"lose_life": {"who": "each_player", "amount": third(up)}}]),
        )
    };
    let start = || {
        let cards = vec![spell("Up", true), spell("Down", false)];
        game(cards).life(A, 20).life(B, 6).hand(A, &["Up", "Down"]).start()
    };
    let mut t = start();
    t.cast_and_resolve(A, "Up", &[]);
    assert_eq!((t.life(A), t.life(B)), (13, 4));
    let mut t = start();
    t.cast_and_resolve(A, "Down", &[]);
    assert_eq!((t.life(A), t.life(B)), (14, 4));
}

#[test]
fn a_life_total_for_each_player() {
    let count = json!({"count": {"all": [{"type": "creature"}, {"controlled_by": "whom"}]}});
    let spell = instant(
        "Rhythm",
        &[],
        json!([{"set_life": {"who": "each_player", "to": count}}]),
    );
    let mut t = game([things(), vec![spell]].concat())
        .field(A, &["Bear", "Bear", "Golem"])
        .field(B, &["Bear"])
        .hand(A, &["Rhythm"])
        .start();
    t.cast_and_resolve(A, "Rhythm", &[]);
    assert_eq!((t.life(A), t.life(B)), (3, 1));
}

/// "Each player chooses a creature type. Each player returns all creature cards
/// of a type chosen this way ...": everybody knows their own type only if it is
/// one player after the other.
#[test]
fn everybody_names_a_type() {
    let elf = with(creature("Elf", 1, 1), json!({"subtypes": ["Elf"]}));
    let ox = with(creature("Ox", 1, 1), json!({"subtypes": ["Ox"]}));
    let own = json!({"cards_in": {"zone": "graveyard", "who": "that_player", "filter": {"chosen": "creature_type"}}});
    let each = json!([{"choose": {"what": "creature_type", "who": "that_player"}}, {"return_to_hand": own}]);
    let spell = instant("Sift", &[], json!([{"for_each": {"of": "each_player", "do": each}}]));
    let sweep = instant("Sweep", &[], json!([{"destroy": {"each": {"type": "creature"}}}]));
    let mut t = game(vec![elf, ox, spell, sweep])
        .field(A, &["Elf", "Ox"])
        .field(B, &["Elf", "Ox"])
        .hand(A, &["Sift", "Sweep"])
        .start();
    t.cast_and_resolve(A, "Sweep", &[]);
    begin(&mut t, "Sift");
    for (who, word) in [(A, "Elf"), (B, "Ox")] {
        assert_eq!(t.asked_player(), who);
        t.submit(Choice::Word(word.into()));
    }
    t.whatever();
    assert!(t.holds(A, "Elf") && !t.holds(A, "Ox"));
    assert!(t.holds(B, "Ox") && !t.holds(B, "Elf"));
}
