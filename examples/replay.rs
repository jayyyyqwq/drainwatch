use drainwatch::{
    csv,
    detect::{analyse, Config, Level},
    orifice::Drain,
};
use std::{env, fs};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args().collect();
    if args.len() != 3 {
        return Err("usage: replay READINGS.csv EFFECTIVE_OUTLET_AREA".into());
    }
    let readings = csv::parse(&fs::read_to_string(&args[1])?)?;
    let drain = Drain {
        tank_area: 0.5,
        orifice_area: args[2].parse()?,
        cd: 1.0,
    };
    let config = Config {
        baseline: 100,
        ..Config::default()
    };
    let estimates = analyse(&readings, &drain, &config)?;
    let mut blocked = false;
    for estimate in estimates {
        let active = estimate.level == Level::Blocked;
        if active && !blocked {
            println!("{}", estimate.t);
        }
        blocked = active;
    }
    Ok(())
}
