//! Run test phrases through the whole cleanup.
//! cargo run --release -p voice --example clean -- <model.gguf> <cases.json> [general-model.gguf medium|high]
use std::{cell::RefCell, fs, path::Path, time::Instant};

use serde::Deserialize;
use voice::{
    cleanup::{Level, Taste, clean},
    fit::Surroundings,
    polish::{Polisher, instructions},
};

#[derive(Deserialize)]
struct Case {
    id: String,
    r#in: String,
    #[serde(default)]
    before: String,
    #[serde(default)]
    ok: Vec<String>,
}

fn normal(text: &str) -> String {
    let text = text.replace(['\u{2019}', '\u{2018}'], "'").replace('`', "").replace("\n* ", "\n- ");
    text.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cases: Vec<Case> = serde_json::from_str(&fs::read_to_string(&args[1])?)?;
    let medium = args.get(2).map(|file| Polisher::load(Path::new(file))).transpose()?;
    let level = match args.get(3).map(String::as_str) {
        Some("high") => Level::High,
        _ if medium.is_some() => Level::Medium,
        _ => Level::Light,
    };
    let polisher = Polisher::load(Path::new(&args[0]))?;
    let _ = polisher.rewrite(None, "Warm up.");
    let (mut pass, mut scored, mut times) = (0, 0, vec![]);
    for case in &cases {
        let model = RefCell::new(vec![]);
        let rewrite = |level: Level, text: &str| {
            let new = match &medium {
                Some(medium) if level.rewords() => medium.rewrite(instructions(level), text)?,
                _ => polisher.rewrite(None, text)?,
            };
            model.borrow_mut().push((level, new.clone()));
            Ok(new)
        };
        let around = Surroundings { before: case.before.clone(), after: String::new() };
        let start = Instant::now();
        let out = clean(&case.r#in, &around, Taste { level, ..Taste::default() }, &rewrite);
        times.push(start.elapsed().as_millis());
        let good = case.ok.iter().any(|ok| normal(ok) == normal(&out));
        scored += usize::from(!case.ok.is_empty());
        pass += usize::from(good);
        if !good {
            let mark = if case.ok.is_empty() { "READ" } else { "FAIL" };
            println!("{mark} {:<13} {:?}", case.id, out);
            for (level, wrote) in model.borrow().iter().filter(|(_, w)| normal(w) != normal(&out)) {
                println!("     not used ({level:?}): {wrote:?}");
            }
        }
    }
    times.sort_unstable();
    println!(
        "SCORE {pass}/{scored}  median {}ms  slowest {}ms",
        times[times.len() / 2],
        times[times.len() - 1]
    );
    Ok(())
}
