//! Headless acceptance: the main story with the firmware in closed loop.

use crate::{lab::Lab, live::NETWORK_SPEED, toolchain::Toolchain};
use sim_core::{STEP_MS, Scenario, Simulation};
use std::{
    fs,
    thread::sleep,
    time::{Duration, Instant},
};

type Result<T = String> = std::result::Result<T, String>;

/// Replay the main story and print one PASS or FAIL line.
pub fn run(t: &Toolchain) -> Result<bool> {
    let begin = Instant::now();
    let path = t.root.join("scenarios/story.toml");
    let result = fs::read_to_string(&path)
        .map_err(|e| format!("{}: {e}", path.display()))
        .and_then(|text| Scenario::parse(&text))
        .and_then(|scenario| run_checked(t, scenario, |_, _| Ok(())));
    let (mark, text) = match &result {
        Ok(text) => ("PASS", text),
        Err(text) => ("FAIL", text),
    };
    println!("{mark} D2 {:>6.1} s  {text}", begin.elapsed().as_secs_f64());
    Ok(result.is_ok())
}

/// Run a scenario at the network speed limit and fail at the first check
/// past its deadline. `each` sees the state before every step.
pub(crate) fn run_checked(
    t: &Toolchain,
    scenario: Scenario,
    each: impl FnMut(&Simulation, &Lab) -> Result<()>,
) -> Result {
    let db = t
        .tools()
        .join(format!("accept-{}.sqlite3", std::process::id()));
    let result = checked(t, &db, scenario, each);
    for suffix in ["", "-wal", "-shm"] {
        let mut path = db.clone().into_os_string();
        path.push(suffix);
        let _ = fs::remove_file(path);
    }
    result
}

fn checked(
    t: &Toolchain,
    db: &std::path::Path,
    scenario: Scenario,
    mut each: impl FnMut(&Simulation, &Lab) -> Result<()>,
) -> Result {
    const CHUNK: u64 = 100;
    let mut sim = Simulation::new(scenario)?;
    let mut lab = Lab::start(t, None, db)?;
    let mut open = sim.scenario().checks.clone();
    let count = open.len();
    while !sim.finished() {
        let begin = Instant::now();
        for _ in 0..CHUNK {
            each(&sim, &lab)?;
            lab.step(&mut sim)?;
        }
        let (now, fleet) = (sim.world().time_ms, lab.fleet());
        open.retain(|c| now < c.at_ms || !c.holds(&fleet));
        if let Some(c) = open.iter().find(|c| c.deadline() <= now) {
            let recent: Vec<_> = fleet.events.iter().rev().take(4).collect();
            return Err(format!("{c:?} failed. Recent: {recent:?}"));
        }
        let real = Duration::from_millis(CHUNK * STEP_MS).div_f64(NETWORK_SPEED);
        sleep(real.saturating_sub(begin.elapsed()));
    }
    Ok(format!("{count} checks hold"))
}
