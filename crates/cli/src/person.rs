//! Lets a person play in the terminal.

use rules_core::*;
use std::io::Write;

const HELP: &str = "  number  choose that option       Enter  choose the first one
  t       show the table           u      take back what you are casting
  f       stop at every priority and pay by hand, or go back to normal
  g       show your graveyard and exile       q      give up";

#[derive(Default)]
pub struct Person {
    /// Stop whenever the rules give this player a choice.
    every_stop: bool,
    /// Turn and step the table was last drawn for.
    drawn: Option<(u32, Step)>,
    greeted: bool,
}

impl Person {
    /// The chosen option, or nothing if the game changed in another way.
    pub fn choose(&mut self, game: &mut Game, d: &Decision) -> Option<usize> {
        if !self.greeted {
            println!("\nYou are {}. Type h for help.", d.player);
            self.greeted = true;
        }
        let view = game.view(d.player);
        if let Some(i) = self.skip(&view, d) {
            return Some(i);
        }
        let new_hand = matches!(d.kind, DecisionKind::Mulligan { .. });
        if new_hand || self.drawn != Some((view.turn, view.step)) || !view.stack.is_empty() {
            print_table(&view);
            self.drawn = Some((view.turn, view.step));
        }
        println!("\n{}", question(game, d));
        // Tapping lands early is rarely wanted, so it is only listed on request.
        let hidden = |c: &Choice| !self.every_stop && matches!(c, Choice::TapForMana { .. });
        for (i, c) in d.options.iter().enumerate().filter(|(_, c)| !hidden(c)) {
            println!("  {i}: {}", game.describe(c));
        }
        loop {
            print!("> ");
            let _ = std::io::stdout().flush();
            let mut line = String::new();
            if !matches!(std::io::stdin().read_line(&mut line), Ok(n) if n > 0) {
                println!("\nNo more input, so you give up.");
                let _ = game.concede(d.player);
                return None;
            }
            match line.trim() {
                "" => return Some(0),
                "h" | "?" => println!("{HELP}"),
                "t" => print_table(&view),
                "g" => {
                    for p in &view.players {
                        println!("{} graveyard: {}", p.id, names(&p.graveyard));
                    }
                    println!("Exile: {}", names(&view.exile));
                }
                "f" => {
                    self.every_stop = !self.every_stop;
                    println!("Stopping at every priority: {}", self.every_stop);
                    return None;
                }
                "u" => match game.take_back() {
                    Ok(_) => return None,
                    Err(e) => println!("{e}"),
                },
                "q" => {
                    let _ = game.concede(d.player);
                    return None;
                }
                n => match n.parse::<usize>() {
                    Ok(i) if i < d.options.len() => return Some(i),
                    _ => println!("Type a number from the list, or h for help."),
                },
            }
        }
    }

    /// Answers for the person where hardly anybody would want to be asked.
    fn skip(&self, view: &PlayerView, d: &Decision) -> Option<usize> {
        if d.options.len() == 1 {
            return Some(0);
        }
        if self.every_stop {
            return None;
        }
        match d.kind {
            DecisionKind::PayMana { .. } => d.options.iter().position(|c| *c == Choice::AutoPay),
            DecisionKind::Priority => {
                let mut useful = d.options.iter();
                let nothing = !useful.any(|c| !matches!(c, Choice::Pass | Choice::TapForMana { .. }));
                let quiet = match view.stack.last() {
                    Some(top) => top.controller == view.viewer,
                    None if view.active == view.viewer => !(view.step.is_main() || view.step == Step::DeclareBlockers),
                    None => !matches!(view.step, Step::DeclareAttackers | Step::DeclareBlockers | Step::End),
                };
                (nothing || quiet).then(|| d.options.iter().position(|c| *c == Choice::Pass))?
            }
            _ => None,
        }
    }
}

fn question(game: &Game, d: &Decision) -> String {
    let target = |t: &Target| match t {
        Target::Player(p) => p.to_string(),
        Target::Object(o) => format!("{} #{}", game.name(*o), o.0),
    };
    match &d.kind {
        DecisionKind::Mulligan { .. } => "Keep this hand?".into(),
        DecisionKind::Priority => "What do you do?".into(),
        DecisionKind::ChooseMode => "Choose a mode.".into(),
        DecisionKind::PayExtra { name, cost } => format!("Pay {cost} for {name}?"),
        DecisionKind::ChooseCost { .. } => "Which cost do you pay?".into(),
        DecisionKind::PayWith { cost } => format!("Choose what to use: {cost}."),
        DecisionKind::MayPay { source, cost, .. } => format!("Pay for {}: {cost}?", game.name(*source)),
        DecisionKind::ChooseX => "Choose X.".into(),
        DecisionKind::ChooseTarget { source, .. } => format!("Choose a target for {}.", game.name(*source)),
        DecisionKind::PayMana { cost } => format!("Pay {cost}."),
        DecisionKind::DeclareAttackers => "Declare attackers, one at a time.".into(),
        DecisionKind::DeclareBlockers => "Declare blockers, one at a time.".into(),
        DecisionKind::AssignDamage {
            attacker,
            to,
            remaining,
        } => format!(
            "{} has {remaining} damage left. How much goes to {}?",
            game.name(*attacker),
            target(to)
        ),
        DecisionKind::Divide {
            target: t, remaining, ..
        } => {
            format!("{remaining} left to divide. How much for {}?", target(t))
        }
        DecisionKind::ChooseCopy { .. } => "Choose what to copy.".into(),
        DecisionKind::OrderTriggers => "Which trigger goes on the stack next?".into(),
        DecisionKind::Discard => "Discard a card.".into(),
        DecisionKind::Sacrifice => "Sacrifice a permanent.".into(),
        DecisionKind::Search => "Choose a card you found.".into(),
        DecisionKind::ToBottom => "Choose a card for the bottom of your library.".into(),
        DecisionKind::ToGraveyard => "Choose a card for your graveyard.".into(),
        DecisionKind::OrderTop => "Put these back; the last one ends up on top.".into(),
        DecisionKind::KeepLegend => "Which one do you keep?".into(),
        DecisionKind::AttachTo { .. } => "What does it attach to?".into(),
        DecisionKind::May { source, .. } => format!("Use the effect of {}?", game.name(*source)),
        DecisionKind::PayToSave { item, cost, .. } => format!("Pay {cost} so {} is not countered?", game.name(*item)),
        DecisionKind::ChooseMana => "Which mana do you add?".into(),
        DecisionKind::CommandZone { object, to } => {
            let name = game.name(*object);
            format!("{name} goes to {to:?}. Put it into the command zone instead?")
        }
        DecisionKind::AttackWhat { attacker } => format!("What does {} attack?", game.name(*attacker)),
        DecisionKind::MayCast { object, free } => {
            let free = if *free { " for free" } else { "" };
            format!("Cast {}{free}?", game.name(*object))
        }
        DecisionKind::NewTarget { item, .. } => format!("Choose a new target for {}.", game.name(*item)),
        #[allow(unreachable_patterns)]
        _ => "Choose.".into(),
    }
}

fn names(cards: &[CardView]) -> String {
    let names: Vec<&str> = cards.iter().map(|c| c.now.name.as_str()).collect();
    if names.is_empty() {
        "nothing".into()
    } else {
        names.join(", ")
    }
}

fn print_table(v: &PlayerView) {
    println!("\n==== Turn {}, {} is active, {:?} ====", v.turn, v.active, v.step);
    let mut players: Vec<&PlayerSummary> = v.players.iter().collect();
    players.sort_by_key(|p| p.id == v.viewer);
    for p in players {
        let you = if p.id == v.viewer { " (you)" } else { "" };
        let out = if p.lost { ", out of the game" } else { "" };
        println!(
            "{}{you}: {} life, {} in hand, {} in library{out}",
            p.id, p.life, p.hand_size, p.library_size
        );
        for c in &p.command {
            println!("  In the command zone: {} #{}", c.now.name, c.id.0);
        }
        for c in v.players.iter().flat_map(|o| &o.commanders) {
            let damage = c.damage[p.id.0 as usize];
            if damage > 0 {
                let name = c.object.and_then(|o| v.card(o)).map_or("a commander", |c| &c.now.name);
                println!("  {damage} combat damage from {name}");
            }
        }
        let (lands, others): (Vec<&CardView>, Vec<&CardView>) = v
            .battlefield
            .iter()
            .filter(|c| c.now.controller == p.id)
            .partition(|c| c.now.is(CardType::Land) && !c.now.is_creature());
        if !lands.is_empty() {
            let mut count = std::collections::BTreeMap::new();
            for l in &lands {
                let n = count.entry(l.now.name.as_str()).or_insert((0, 0));
                n.0 += usize::from(!l.tapped);
                n.1 += 1;
            }
            let text: Vec<String> = count
                .iter()
                .map(|(name, (ready, all))| format!("{name} {ready}/{all} untapped"))
                .collect();
            println!("  Lands: {}", text.join(", "));
        }
        for c in others {
            println!("  {}", describe_permanent(v, c));
        }
    }
    for i in v.stack.iter().rev() {
        println!("On the stack: {} ({})", i.name, i.controller);
    }
    println!("Your hand:");
    for c in &v.hand {
        let size = match (c.now.power, c.now.toughness) {
            (Some(p), Some(t)) => format!(" {p}/{t}"),
            _ => String::new(),
        };
        let cost = c.mana_cost.as_deref().unwrap_or("");
        println!("  {} #{} {cost}{size}  {}", c.now.name, c.id.0, c.text);
    }
}

fn describe_permanent(v: &PlayerView, c: &CardView) -> String {
    let mut s = format!("{} #{}", c.now.name, c.id.0);
    if c.now.is_creature() {
        s += &format!(" {}/{}", c.now.pow(), c.now.tough());
    }
    for (kind, n) in &c.counters {
        s += &format!(", {n} {kind}");
    }
    if c.damage > 0 {
        s += &format!(", {} damage", c.damage);
    }
    if c.tapped {
        s += ", tapped";
    }
    if c.sick && c.now.is_creature() && !c.now.has(&Keyword::Haste) {
        s += ", summoning sick";
    }
    if let Some(h) = c.attached_to.and_then(|h| v.card(h)) {
        s += &format!(", on {} #{}", h.now.name, h.id.0);
    }
    if let Some(a) = v.combat.iter().find(|a| a.attacker == c.id) {
        s += if a.blocked {
            ", attacking, blocked"
        } else {
            ", attacking"
        };
    }
    if v.combat.iter().any(|a| a.blockers.contains(&c.id)) {
        s += ", blocking";
    }
    if !c.text.is_empty() {
        s += &format!("  [{}]", c.text);
    }
    s
}
