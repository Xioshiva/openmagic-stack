//! What `docs/HOST.md` promises, asked as another program would.

use rules_host::Host;
use serde_json::{json, Value};

struct Program(Host);

impl Program {
    fn new() -> Self {
        // The starter set is enough here and loads faster.
        Program(Host::with_cards(rules_cards::starter_db()))
    }

    /// The answer, which may be a refusal.
    fn said(&mut self, request: Value) -> Value {
        serde_json::from_str(&self.0.handle(&request.to_string())).expect("every answer is JSON")
    }

    fn ask(&mut self, request: Value) -> Value {
        let answer = self.said(request.clone());
        assert_ne!(answer["type"], "error", "{request} got {answer}");
        answer
    }

    /// The code of a refusal.
    fn refused(&mut self, request: Value) -> String {
        let answer = self.said(request.clone());
        assert_eq!(answer["type"], "error", "{request} got {answer}");
        assert!(!answer["message"].as_str().unwrap().is_empty());
        answer["code"].as_str().unwrap().into()
    }

    fn start(&mut self, bots: [Option<&str>; 2], more: Value) -> u64 {
        let seat = |bot: &Option<&str>| match bot {
            Some(bot) => json!({"deck": "red-green", "bot": bot}),
            None => json!({"deck": "white-black-blue"}),
        };
        let seats: Vec<Value> = bots.iter().map(seat).collect();
        let mut request = json!({"type": "start", "seed": 7, "seats": seats});
        request
            .as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        self.ask(request)["game"].as_u64().unwrap()
    }

    fn look(&mut self, game: u64, seat: u64) -> Value {
        self.ask(json!({"type": "look", "game": game, "seat": seat}))
    }
}

#[test]
fn a_game_against_a_bot() {
    let mut p = Program::new();
    let game = p.start([None, Some("rules")], json!({}));
    let mut update = p.look(game, 0);
    let mut decisions = 0;
    while !update["decision"].is_null() {
        let option = p.ask(json!({"type": "ask_bot", "game": game, "bot": "random"}))["option"].clone();
        let (revision, seen) = (&update["revision"], &update["seen"]);
        let choose =
            json!({"type": "choose", "game": game, "seat": 0, "option": option, "revision": revision, "seen": seen});
        let next = p.ask(choose);
        // The bot has answered already, and what it did is in the events.
        let waiting = &next["view"]["waiting_for"];
        assert!(waiting == 0 || waiting.is_null(), "{waiting}");
        assert!(next["revision"].as_u64() > update["revision"].as_u64());
        update = next;
        decisions += 1;
    }
    assert!(decisions > 10);
    assert!(!update["view"]["result"].is_null());

    // A record brings everything back.
    let record = p.ask(json!({"type": "record", "game": game}))["record"].clone();
    let again = p.ask(json!({"type": "load", "record": record}));
    assert_eq!(again["waiting_for"], Value::Null);
    let again = p.look(again["game"].as_u64().unwrap(), 0);
    assert_eq!(again["view"], update["view"]);

    p.ask(json!({"type": "close", "game": game}));
    assert_eq!(
        p.refused(json!({"type": "look", "game": game, "seat": 0})),
        "unknown_game"
    );
}

#[test]
fn bots_step_by_step() {
    let mut p = Program::new();
    let game = p.start([Some("rules"), Some("rules")], json!({"play_bots": false}));
    let played = p.ask(json!({"type": "play_bots", "game": game, "limit": 3}));
    assert_eq!(played["decisions"], 3);
    assert!(!played["waiting_for"].is_null());
    let played = p.ask(json!({"type": "play_bots", "game": game}));
    assert!(played["waiting_for"].is_null());
    // The same numbers, the same game.
    let twin = p.start([Some("rules"), Some("rules")], json!({"seed": "7"}));
    assert_eq!(p.look(twin, 255)["view"], p.look(game, 255)["view"]);
}

#[test]
fn a_match_against_a_bot() {
    let mut p = Program::new();
    let deck = json!({"main": [["Forest", 30], ["Mountain", 30]], "sideboard": [["Island", 2]]});
    let game = p.ask(json!({"type": "start", "seed": 7, "best_of": 3, "seats": [
        {"deck": deck}, {"deck": "red-green", "bot": "rules"}]}))["game"]
        .clone();
    p.ask(json!({"type": "concede", "game": game, "seat": 0}));
    // The bot keeps its deck and waits for the other player.
    let update = p.look(game.as_u64().unwrap(), 0);
    assert_eq!(update["match"]["wins"], json!([0, 1]));
    assert_eq!(update["match"]["next"]["ready"], json!([false, true]));
    assert_eq!(p.ask(json!({"type": "ask_bot", "game": game}))["option"], Value::Null);
    let half_way = p.ask(json!({"type": "record", "game": game}))["record"].clone();
    let again = p.ask(json!({"type": "load", "record": half_way}))["game"].clone();
    for game in [game, again] {
        let main = json!([["Forest", 30], ["Mountain", 28], ["Island", 2]]);
        let beside = json!([["Mountain", 2]]);
        let next = p.ask(json!({"type": "sideboard", "game": game, "seat": 0, "main": main, "sideboard": beside}));
        assert_eq!(next["match"]["game"], 2);
        assert_eq!(next["view"]["waiting_for"], 0);
        let end = p.ask(json!({"type": "concede_match", "game": game, "seat": 0}));
        assert_eq!(end["match"]["result"], json!({"won": 1}));
    }
}

#[test]
fn several_games_and_ids() {
    let mut p = Program::new();
    let (a, b) = (
        p.start([None, None], json!({})),
        p.start([None, None], json!({"seed": 8})),
    );
    assert_ne!(a, b);
    let before = p.look(a, 0);
    let concede = json!({"type": "concede", "game": b, "seat": 0, "id": "my-7"});
    assert_eq!(p.ask(concede)["id"], "my-7");
    assert_eq!(p.look(a, 0), before);
    assert_eq!(p.said(json!({"type": "what", "id": [1]}))["id"], json!([1]));
}

#[test]
fn cards_and_decks() {
    let mut p = Program::new();
    let hello = p.ask(json!({"type": "hello"}));
    assert!(hello["cards"].as_u64() > Some(100), "{hello}");
    let card = p.ask(json!({"type": "card", "name": "Ember Bolt"}))["card"].clone();
    assert_eq!(card["name"], "Ember Bolt");
    let found = p.ask(json!({"type": "search", "search": {"name": "ember", "limit": 5}}))["found"].clone();
    assert!(found["total"].as_u64() >= Some(1), "{found}");
    assert_eq!(p.ask(json!({"type": "bots"}))["bots"][0], "rules");
    assert!(p.ask(json!({"type": "formats"}))["formats"].as_array().unwrap().len() > 3);
    assert!(!p.ask(json!({"type": "terms", "text": "Flying"}))["terms"]
        .as_array()
        .unwrap()
        .is_empty());
    let decks = p.ask(json!({"type": "decks", "format": "commander"}))["decks"].clone();
    assert!(decks.as_array().unwrap().iter().any(|d| d["name"] == "commander-life"));

    let read = p.ask(json!({"type": "read_deck", "deck": "4 Ember Bolt\n2 No Such Card"}))["deck"].clone();
    assert_eq!(read["unknown"].as_array().unwrap().len(), 1, "{read}");
    let few = json!({"type": "check_deck", "format": "open", "deck": "4 Ember Bolt"});
    let problems = p.ask(few)["problems"].clone();
    let many = json!({"type": "check_deck", "format": "sixty_card", "deck": "red-green"});
    assert_eq!(p.ask(many)["problems"], json!([]), "{problems}");
}

/// A set of starter cards.
fn cube() -> Value {
    let db = rules_cards::starter_db();
    let cards: Vec<String> = db
        .names()
        .filter(|(id, _)| !db.is_token(*id))
        .map(|(_, n)| n.to_string())
        .collect();
    json!({"code": "cube", "name": "A cube", "sheets": {"any": cards}, "pack": [{"cards": 15, "from": {"any": 1}}]})
}

#[test]
fn a_draft_and_a_match_with_its_decks() {
    let mut p = Program::new();
    let bot = p.ask(json!({"type": "bots"}))["draft_bots"][0].clone();
    let seats = json!([{"name": "Ann"}, {"bot": bot}]);
    let new = json!({"type": "start_draft", "sets": [cube(), cube(), cube()], "seed": "7", "seats": seats});
    let draft = p.ask(new.clone())["draft"].clone();
    let look = json!({"type": "look", "draft": draft, "seat": 0});
    let mut state = p.ask(look.clone());
    assert_eq!(state["seats"][1]["name"], "Player 2");
    let first = state["pack"].clone();
    while !state["pack"].is_null() {
        let card = p.ask(json!({"type": "ask_bot", "draft": draft, "seat": 0}))["card"].clone();
        let (revision, seat) = (&state["revision"], 0);
        state = p.ask(json!({"type": "pick", "draft": draft, "seat": seat, "revision": revision, "card": card}));
    }
    assert_eq!(state["stage"], "building");
    let decks = p.ask(json!({"type": "draft_decks", "draft": draft}))["decks"].clone();
    assert!(decks[0].is_null() && decks[1].is_object(), "{decks}");
    let main = p.ask(json!({"type": "ask_bot", "draft": draft, "seat": 0}))["deck"]["main"].clone();
    p.ask(json!({"type": "deck", "draft": draft, "seat": 0, "main": main}));

    // It goes on after it was saved, and the same seed has the same packs.
    let record = p.ask(json!({"type": "draft_record", "draft": draft}))["record"].clone();
    let again = p.ask(json!({"type": "load_draft", "record": record}))["draft"].clone();
    assert_ne!(again, draft);
    assert_eq!(p.ask(json!({"type": "draft_record", "draft": again}))["record"], record);
    let other = p.ask(new)["draft"].clone();
    assert_eq!(p.ask(json!({"type": "look", "draft": other, "seat": 0}))["pack"], first);
    p.ask(json!({"type": "close_draft", "draft": draft}));
    assert_eq!(p.refused(look), "unknown_draft");

    let decks = p.ask(json!({"type": "draft_decks", "draft": again}))["decks"].clone();
    let seats = json!([{"deck": decks[0], "bot": "rules"}, {"deck": decks[1], "bot": "rules"}]);
    let game = json!({"type": "start", "format": "limited", "best_of": 3, "seed": 1, "seats": seats});
    assert_eq!(p.ask(game)["waiting_for"], Value::Null, "the bots play all of it");
}

/// A request that the guide shows has to be one that the host understands.
#[test]
fn the_guide_is_right() {
    let mut p = Program::new();
    p.start([None, None], json!({}));
    let record = p.ask(json!({"type": "record", "game": 1}))["record"].to_string();
    let guide = include_str!("../../../docs/HOST.md");
    let table = guide
        .split("## All requests")
        .nth(1)
        .unwrap()
        .split("\n## ")
        .next()
        .unwrap();
    let rows = table.lines().filter_map(|l| l.strip_prefix("| `{")?.split_once("}` |"));
    let mut asked = 0;
    for (request, answer) in rows {
        let request = format!("{{{request}}}")
            .replace("{...}", &record)
            .replace("[...]", r#"[{"deck": "red-green"}, {"deck": "red-green"}]"#)
            .replace("\"deck\": ...", "\"deck\": \"red-green\"");
        // The game that the table uses is closed half way.
        let request = request.replace(
            "\"game\": 1",
            &format!("\"game\": {}", p.start([None, None], json!({}))),
        );
        let got = p.ask(serde_json::from_str(&request).expect(&request));
        let kind = got["type"].as_str().unwrap();
        assert!(
            answer.contains(kind) || answer.contains("The same"),
            "{request} got {kind}"
        );
        asked += 1;
    }
    assert!(asked > 12, "{asked}");

    // The same for drafts.
    let rows = guide.split("## Booster drafts").nth(1).unwrap();
    let rows = rows.split("\n## ").next().unwrap().lines();
    let mut asked = 0;
    for (request, answer) in rows.filter_map(|l| l.strip_prefix("| `{")?.split_once("}` |")) {
        let start = json!({"type": "start_draft", "sets": [cube()], "seats": [{}, {"bot": "random"}]});
        let started = p.ask(start)["draft"].clone();
        let draft = started.to_string();
        let record = p.ask(json!({"type": "draft_record", "draft": started}))["record"].to_string();
        let request = format!("{{{request}}}")
            .replace("\"draft\": 1", &format!("\"draft\": {draft}"))
            .replace("{...}", &record)
            .replace("\"fdn\"", &cube().to_string());
        let got = p.ask(serde_json::from_str(&request).expect(&request));
        let kind = got["type"].as_str().unwrap();
        assert!(
            answer.contains(&format!("`{kind}`")) || answer.contains("The same"),
            "{request} got {kind}"
        );
        asked += 1;
    }
    assert!(asked > 5, "{asked}");
}

#[test]
fn refusals() {
    let mut p = Program::new();
    for text in ["", "[]", "7", "{\"type\": \"hello\"", "{\"type\": \"hello\", \"type\""] {
        assert!(p.0.handle(text).contains("bad_request"), "{text}");
    }
    let game = p.start([None, None], json!({}));
    let two = |deck: &str| json!([{"deck": deck}, {"deck": "red-green"}]);
    let cases = [
        (json!({}), "bad_request"),
        (json!({"type": "fly"}), "bad_request"),
        (json!({"type": "hello", "more": 1}), "bad_request"),
        (json!({"type": "look", "seat": 0}), "bad_request"),
        (json!({"type": "look", "seat": "me", "game": game}), "bad_request"),
        (json!({"type": "look", "seat": 0, "game": 99}), "unknown_game"),
        (json!({"type": "card", "name": "No Such Card"}), "unknown_card"),
        (json!({"type": "start", "seats": two("4 No Such Card")}), "unknown_card"),
        (
            json!({"type": "start", "seats": two("red-green"), "format": "none"}),
            "unknown_format",
        ),
        (
            json!({"type": "start", "seats": two("red-green"), "seed": "x"}),
            "bad_request",
        ),
        (json!({"type": "start", "seats": []}), "bad_setup"),
        (
            json!({"type": "start", "seats": [{"deck": "red-green", "bot": "hal"}, {"deck": "red-green"}]}),
            "bad_setup",
        ),
        (json!({"type": "ask_bot", "game": game, "bot": "hal"}), "bad_setup"),
        (json!({"type": "look", "seat": 0, "draft": 99}), "unknown_draft"),
        (
            json!({"type": "start_draft", "sets": ["abc"], "seats": [{}, {}]}),
            "unknown_set",
        ),
        (
            json!({"type": "start_draft", "sets": [{"code": "own"}], "seats": [{}, {}]}),
            "bad_request",
        ),
        (
            json!({"type": "start_draft", "sets": [cube()], "seats": [{}]}),
            "bad_setup",
        ),
        (
            json!({"type": "start_draft", "sets": [cube()], "seats": [{}, {"bot": "hal"}]}),
            "bad_setup",
        ),
    ];
    for (request, code) in cases {
        assert_eq!(p.refused(request.clone()), code, "{request}");
    }
    // The wrong player, or an answer to an old question.
    let p0 = p.look(game, 0);
    let other = 1 - p0["view"]["waiting_for"].as_u64().unwrap();
    let choose = json!({"type": "choose", "game": game, "seat": other, "option": 0, "revision": p0["revision"]});
    assert_eq!(p.refused(choose), "not_your_decision");
}
