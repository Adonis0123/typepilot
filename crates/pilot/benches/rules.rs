use pilot::{Area, Engine, Rule, Rules, State};
use std::{
    hint::black_box,
    time::{Duration, Instant},
};
fn main() {
    for size in [10, 1000, 10000] {
        let ids: Vec<_> = (0..size).map(|i| format!("test.app.{i}")).collect();
        let mut rules = Rules::default();
        for id in &ids {
            rules.set_app(
                id,
                Rule {
                    target: Some("ABC".into()),
                    ..Default::default()
                },
            );
        }
        let mut engine = Engine::new(rules, State::default());
        let mut samples = Vec::with_capacity(100_000);
        for i in 0..101_000 {
            let id = &ids[i % size];
            let source = "Pinyin".into();
            let start = Instant::now();
            let req =
                black_box(engine.enter(black_box(id), Area::App, source, Duration::ZERO)).unwrap();
            let ns = start.elapsed().as_nanos();
            if i >= 1000 {
                samples.push(ns);
            }
            engine.complete(req.epoch, true, req.target, "2026-12-15", Duration::ZERO);
        }
        samples.sort_unstable();
        println!(
            "rules={size} n={} p50={}ns p95={}ns p99={}ns",
            samples.len(),
            samples[49999],
            samples[94999],
            samples[98999]
        );
    }
}
