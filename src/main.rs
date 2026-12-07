use std::process::ExitCode;

use drainwatch::csv;
use drainwatch::detect::{analyse, first_reached, Config, Estimate, Level};
use drainwatch::muskingum::Muskingum;
use drainwatch::orifice::Drain;
use drainwatch::sim::{simulate, Scenario};

const USAGE: &str = "usage:
  drainwatch demo                       simulate a clogging drain and detect it
  drainwatch simulate [--clog-hours H] [--out FILE]
                                        write synthetic readings (CSV)
  drainwatch analyse FILE [options]     analyse readings (t,height_m,inflow_m3s)
    --tank-area M2     tank cross-section        (default 0.5)
    --orifice-area M2  outlet area               (default 0.002)
    --cd X             discharge coefficient     (default 0.6)
    --window N         readings per window       (default 12)
    --baseline N       healthy windows at start  (default 200)";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("demo") => demo(),
        Some("simulate") => simulate_cmd(&args[1..]),
        Some("analyse") => analyse_cmd(&args[1..]),
        Some("-h") | Some("--help") | None => {
            println!("{USAGE}");
            Ok(())
        }
        Some(other) => Err(format!("unknown command {other:?}\n{USAGE}")),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("drainwatch: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Value of `--name`, if present.
fn option<'a>(args: &'a [String], name: &str) -> Result<Option<&'a str>, String> {
    match args.iter().position(|a| a == name) {
        None => Ok(None),
        Some(i) => match args.get(i + 1) {
            Some(v) if !v.starts_with("--") => Ok(Some(v.as_str())),
            _ => Err(format!("{name} needs a value")),
        },
    }
}

fn number(args: &[String], name: &str, default: f64) -> Result<f64, String> {
    match option(args, name)? {
        None => Ok(default),
        Some(v) => v
            .parse()
            .ok()
            .filter(|x: &f64| x.is_finite() && *x > 0.0)
            .ok_or(format!("{name}: {v:?} is not a positive number")),
    }
}

/// A whole number of at least `min`, so `--window 12.9` or `--window 1e30` is an error, not a cast.
fn count(args: &[String], name: &str, default: usize, min: usize) -> Result<usize, String> {
    match option(args, name)? {
        None => Ok(default),
        Some(v) => v
            .parse::<usize>()
            .ok()
            .filter(|n| *n >= min)
            .ok_or(format!("{name}: {v:?} is not a whole number >= {min}")),
    }
}

/// Fail on any `--flag` that the command does not know, so typos are not ignored.
fn only_flags(args: &[String], known: &[&str]) -> Result<(), String> {
    match args
        .iter()
        .find(|a| a.starts_with("--") && !known.contains(&a.as_str()))
    {
        Some(bad) => Err(format!(
            "unknown option {bad}
{USAGE}"
        )),
        None => Ok(()),
    }
}

fn simulate_cmd(args: &[String]) -> Result<(), String> {
    only_flags(args, &["--clog-hours", "--out"])?;
    let hours = option(args, "--clog-hours")?;
    let start = match hours {
        None => Some(3.0 * 3600.0),
        Some("none") => None,
        Some(v) => Some(
            v.parse::<f64>()
                .ok()
                .filter(|h| h.is_finite() && *h >= 0.0)
                .ok_or(format!("--clog-hours: {v:?} is not a non-negative number"))?
                * 3600.0,
        ),
    };
    let text = csv::render(&simulate(&Scenario::standard(start)));
    match option(args, "--out")? {
        Some(path) => std::fs::write(path, text).map_err(|e| format!("{path}: {e}"))?,
        None => print!("{text}"),
    }
    Ok(())
}

fn analyse_cmd(args: &[String]) -> Result<(), String> {
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!("{USAGE}");
        return Ok(());
    }
    only_flags(
        args,
        &[
            "--tank-area",
            "--orifice-area",
            "--cd",
            "--window",
            "--baseline",
        ],
    )?;
    let path = args
        .first()
        .filter(|a| !a.starts_with("--"))
        .ok_or("analyse needs a CSV file")?;
    let readings = csv::parse(&std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?)?;
    let drain = Drain {
        tank_area: number(args, "--tank-area", 0.5)?,
        orifice_area: number(args, "--orifice-area", 0.002)?,
        cd: number(args, "--cd", 0.6)?,
    };
    if drain.cd > 1.0 {
        return Err("--cd is a discharge coefficient and must be at most 1".into());
    }
    let cfg = Config {
        window: count(args, "--window", 12, 3)?,
        baseline: count(args, "--baseline", 200, 2)?,
        ..Config::default()
    };
    let est = analyse(&readings, &drain, &cfg)?;
    print_timeline(&est, 12);
    print_verdict(&est, None);
    Ok(())
}

fn print_timeline(est: &[Estimate], rows: usize) {
    println!(
        "{:>8} {:>9} {:>7} {:>9} {:>8}  level",
        "hours", "height_m", "open", "blockage", "anomaly"
    );
    let step = (est.len() / rows).max(1);
    for e in est.iter().step_by(step) {
        println!(
            "{:>8.2} {:>9.3} {:>6.0}% {:>8.0}% {:>8.2}  {}",
            e.t / 3600.0,
            e.height,
            100.0 * e.open.min(1.0),
            100.0 * e.blockage,
            e.anomaly,
            e.level.label()
        );
    }
}

fn print_verdict(est: &[Estimate], true_start: Option<f64>) {
    println!();
    let hours = |t: f64| t / 3600.0;
    match first_reached(est, Level::Watch) {
        Some(t) => println!("first WATCH   at {:.2} h", hours(t)),
        None => println!("never reached WATCH"),
    }
    match first_reached(est, Level::Blocked) {
        Some(t) => {
            println!("first BLOCKED at {:.2} h", hours(t));
            if let Some(s) = true_start {
                println!(
                    "true clog began at {:.2} h, flagged {:.0} min later",
                    hours(s),
                    (t - s) / 60.0
                );
            }
        }
        None => println!("never reached BLOCKED"),
    }
}

fn demo() -> Result<(), String> {
    let clog = 3.0 * 3600.0;
    let s = Scenario::standard(Some(clog));
    let readings = simulate(&s);
    println!(
        "simulated 6 h, one reading every {} s. Outlet starts closing at 3 h and ends {:.0}% open.\n",
        s.dt,
        100.0 * s.clog_open
    );
    let est = analyse(&readings, &s.drain, &Config::default())?;
    print_timeline(&est, 14);
    print_verdict(&est, Some(clog));

    // What a blocked reach does to a flood peak downstream.
    // Routing needs 2KX <= dt <= 2K(1-X), so use 5-minute steps for a 10-minute reach.
    let stride = 30;
    let inflow: Vec<f64> = readings.iter().step_by(stride).map(|r| r.inflow).collect();
    let routed = Muskingum::new(600.0, 0.2, s.dt * stride as f64)?.route(&inflow);
    let peak = |v: &[f64]| v.iter().cloned().fold(f64::MIN, f64::max);
    println!(
        "\nMuskingum routing of the same inflow (K=600 s, X=0.2): peak {:.2} L/s in, {:.2} L/s out",
        1000.0 * peak(&inflow),
        1000.0 * peak(&routed)
    );
    Ok(())
}
