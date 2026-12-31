use rules_bots::*;
use rules_core::*;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let games: u64 = args.get(1).and_then(|a| a.parse().ok()).unwrap_or(1);
    let db = rules_cards::starter_db();
    let red: Vec<(String, u32)> = [
        ("Mountain", 16),
        ("Forest", 8),
        ("Ember Bolt", 4),
        ("Rushing Raider", 4),
        ("Forge Duelist", 4),
        ("Wildfire Burst", 4),
        ("Grove Mystic", 4),
        ("Timber Bear", 4),
        ("Trampling Boar", 4),
        ("Sudden Growth", 4),
        ("Iron Blade", 4),
    ]
    .map(|(a, b)| (a.to_string(), b))
    .to_vec();
    let white: Vec<(String, u32)> = [
        ("Plains", 10),
        ("Swamp", 8),
        ("Island", 6),
        ("Dawn Recruit", 4),
        ("Banner Captain", 4),
        ("Lifebinder Acolyte", 4),
        ("Radiant Judgment", 2),
        ("Mist Drake", 4),
        ("Deny", 4),
        ("Deep Study", 3),
        ("Night Stalker", 4),
        ("Venomous Asp", 4),
        ("Grave Chorus", 3),
    ]
    .map(|(a, b)| (a.to_string(), b))
    .to_vec();
    let mut tally = std::collections::BTreeMap::new();
    let (mut decisions, mut turns) = (0, 0);
    let t = std::time::Instant::now();
    for seed in 0..games {
        let mut g = Game::new(db.clone(), GameConfig::default(), &[red.clone(), white.clone()], seed).unwrap();
        let mut a: Vec<Box<dyn Agent>> = vec![
            Box::new(RandomBot::new(seed)),
            Box::new(RandomBot::new(seed + 1_000_000)),
        ];
        let r = play(&mut g, &mut a, 200_000, |g, ev| {
            if games == 1 {
                for e in ev {
                    if let Some(l) = g.describe_event(e) {
                        println!("{l}")
                    }
                }
            }
        });
        decisions += g.history().len();
        turns += g.turn();
        *tally.entry(format!("{r:?}")).or_insert(0) += 1;
    }
    println!("{tally:?} decisions {decisions} turns {turns} in {:?}", t.elapsed());
}
