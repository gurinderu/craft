//! The retro's runs by kind: per kind its runs, the minutes and agents of a run that recorded
//! them, and the cost of a run whose cost is usable, the others counted by why (realm @nick/craft,
//! node #658); of the priced, those priced from their task ledger and the dollars their host said,
//! and in JSON each run's price and where it came from (#923).

use std::io::{self, Write};

use craft_store::js::{Js, Obj};
use craft_store::retro::ledger::Price;
use craft_store::retro::{Kind, Retro};

use super::super::{line, opt, table};

/// The runs without a usable cost, by why: `missing 3, partial 1`, or `-`.
fn unpriced(k: &Kind) -> String {
    let why: Vec<String> = k
        .unpriced
        .iter()
        .map(|(p, n)| format!("{} {n}", p.as_str()))
        .collect();
    if why.is_empty() {
        "-".to_owned()
    } else {
        why.join(", ")
    }
}

/// The kinds as a table, most runs first.
pub fn text(out: &mut dyn Write, r: &Retro) -> io::Result<()> {
    writeln!(out, "\nKinds")?;
    let mut kinds: Vec<(&String, &Kind)> = r.kinds.iter().collect();
    kinds.sort_by(|a, b| b.1.runs.cmp(&a.1.runs).then(a.0.cmp(b.0)));
    let head = [
        "KIND",
        "RUNS",
        "MIN/RUN",
        "AGENTS/RUN",
        "PRICED",
        "LEDGER",
        "COST/RUN",
        "HOST-$",
        "$/RUN",
        "UNPRICED",
    ];
    let mut cells = vec![head.map(String::from).to_vec()];
    cells.extend(kinds.iter().map(|(name, k)| {
        vec![
            (*name).clone(),
            k.runs.to_string(),
            opt(k.minutes_per_run()),
            opt(k.agents_per_run()),
            k.priced.to_string(),
            k.ledger.to_string(),
            opt(k.cost_per_run()),
            k.dollars.to_string(),
            opt(k.usd_per_run()),
            unpriced(k),
        ]
    }));
    table(out, &cells)?;
    if kinds.iter().any(|(_, k)| k.ledger > 0) {
        writeln!(out, "{LEDGER_SAID}")?;
    }
    Ok(())
}

/// What the ledger's columns mean, said under the table when a run was priced from its ledger.
const LEDGER_SAID: &str = "COST/RUN is tokens. LEDGER: the priced runs whose record carries no cost, priced from the tokens their host said in the run's task ledger. HOST-$: the runs whose host said its own dollars for every ledgered process (preflight probes are not ledgered); tokens are not turned into dollars here.";

/// The kinds as NDJSON lines, `section: "kind"`.
pub fn json(out: &mut dyn Write, r: &Retro) -> io::Result<()> {
    #[expect(clippy::cast_precision_loss, reason = "a run count is far below 2^52")]
    let n = |c: u64| Js::Num(c as f64);
    for (name, k) in &r.kinds {
        let mut why = Obj::new();
        for (p, c) in &k.unpriced {
            why.set(p.as_str(), n(*c));
        }
        let o = Obj::new()
            .with("section", Js::str("kind"))
            .with("kind", Js::str(name))
            .with("runs", n(k.runs))
            .with("timed", n(k.timed))
            .with(
                "minutesPerRun",
                k.minutes_per_run().map_or(Js::Null, Js::Num),
            )
            .with("counted", n(k.counted))
            .with("agentsPerRun", k.agents_per_run().map_or(Js::Null, Js::Num))
            .with("priced", n(k.priced))
            .with("cost", Js::Num(k.cost))
            .with("costPerRun", k.cost_per_run().map_or(Js::Null, Js::Num))
            .with("ledger", n(k.ledger))
            .with("dollars", n(k.dollars))
            .with("usd", Js::Num(k.usd))
            .with("usdPerRun", k.usd_per_run().map_or(Js::Null, Js::Num))
            .with("unpriced", Js::Obj(why));
        line(out, o)?;
    }
    for p in &r.prices {
        line(out, price(p))?;
    }
    Ok(())
}

/// One run's price as an NDJSON line, `section: "price"`: where its tokens came from (`record`,
/// `ledger`, or `null` with why not), the tokens it was judged by, and its host's own dollars.
fn price(p: &Price) -> Obj {
    let tokens = p
        .cost
        .as_ref()
        .and_then(Js::as_obj)
        .filter(|_| p.by.is_some())
        .map_or(Js::Null, |c| {
            let mut t = Obj::new();
            for k in ["cacheRead", "cacheWrite", "input", "output", "total"] {
                t.set(k, c.get(k).cloned().unwrap_or(Js::Null));
            }
            Js::Obj(t)
        });
    Obj::new()
        .with("section", Js::str("price"))
        .with("run", Js::str(&p.run))
        .with("kind", Js::str(&p.kind))
        .with("by", p.by.map_or(Js::Null, |b| Js::str(b.as_str())))
        .with("why", p.why.map_or(Js::Null, |w| Js::str(w.as_str())))
        .with("tokens", tokens)
        .with("usd", p.usd.map_or(Js::Null, Js::Num))
}
