//! What each module takes of one core in the heaviest part of each song:
//! `SONG=Neon CREW=1 cargo test --release -p prodigee-core --test cost -- --ignored --nocapture`

use prodigee_core::crew::Crew;
use prodigee_core::engine::{BLOCK, Engine, Message, Meter, Plan};
use prodigee_core::songs::SONGS;
use std::collections::{BTreeMap, HashMap};
use std::time::Instant;

const SR: f64 = 48000.0;

#[test]
#[ignore = "it only measures"]
fn what_it_costs() {
    let wanted = std::env::var("SONG").unwrap_or_default().to_lowercase();
    let mut kinds: BTreeMap<&str, (f64, usize, f64)> = BTreeMap::new();
    for (song, loudest) in SONGS.iter().zip(["Storm", "Higher", "Everyone", "Everything", "Everybody stays", "It opens wider", "Glass breaks", "Everything it ate", "The weight of snow", "Just cure a man", "Última vez"]).filter(|(s, _)| s.name.to_lowercase().contains(&wanted)) {
        let (p, takes) = (song.make)();
        let mut meters: HashMap<String, Meter> = HashMap::new();
        let plan = Plan::new(&p, &takes, SR, |id| meters.entry(id.into()).or_default().clone());
        let mut engine = Engine::new(Box::new(plan), SR);
        // with those that help, as when it is played
        let helped = std::env::var("CREW").is_ok();
        engine.crew = helped.then(|| Crew::of_this_computer(|| {}));
        engine.handle(Message::Seek(p.markers.iter().find(|m| m.name == loudest).unwrap().step as f64));
        engine.handle(Message::Play);
        let mut sum: HashMap<&str, f64> = HashMap::new();
        let blocks = (5.0 * SR) as usize / BLOCK;
        let mut worst = Vec::new();
        let start = Instant::now();
        for i in 0..blocks {
            let t = Instant::now();
            engine.step_block(|_, _| {});
            worst.push(t.elapsed().as_secs_f64());
            if i % 100 == 99 {
                p.modules.iter().for_each(|m| *sum.entry(m.id.as_str()).or_default() += meters.get(&m.id).map_or(0.0, |x| x.cost()) as f64);
            }
        }
        let cost = start.elapsed().as_secs_f64() / 5.0;
        worst.sort_by(f64::total_cmp);
        let of = |k: f64| worst[((worst.len() - 1) as f64 * k) as usize] / (BLOCK as f64 / SR);
        let n = (blocks / 100) as f64;
        let mut all: Vec<(&str, f64)> = sum.into_iter().map(|(k, v)| (k, v / n)).collect();
        all.sort_by(|a, b| b.1.total_cmp(&a.1));
        println!("{:22} {:.1} ms late, {cost:.2} of a core, half {:.2}, one in a hundred {:.2}, worst {:.2}: {}", song.name, engine.latency() as f64 / SR * 1000.0, of(0.5), of(0.99), of(1.0), all.iter().take(8).map(|(id, c)| format!("{id} {c:.3}")).collect::<Vec<_>>().join(", "));
        for (id, c) in all {
            let kind = p.module(id).unwrap().kind.as_str();
            let kind = prodigee_core::catalog::spec(kind).unwrap().kind;
            let e = kinds.entry(kind).or_default();
            *e = (e.0 + c, e.1 + 1, e.2.max(c));
        }
    }
    let mut kinds: Vec<_> = kinds.into_iter().collect();
    kinds.sort_by(|a, b| b.1.0.total_cmp(&a.1.0));
    for (kind, (sum, n, most)) in kinds.into_iter().take(34) {
        println!("{kind:14} {n:3} of them  {sum:.3} in all  {:.4} each  {most:.4} the most", sum / n as f64);
    }
}

