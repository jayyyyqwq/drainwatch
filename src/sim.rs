//! A synthetic tank with a drain that clogs, for testing without hardware.

use crate::orifice::Drain;
use crate::rng::Rng;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reading {
    /// Seconds since the start.
    pub t: f64,
    /// Measured water height in metres, with sensor noise.
    pub height: f64,
    /// Inflow in m^3/s.
    pub inflow: f64,
}

#[derive(Debug, Clone, Copy)]
pub struct Scenario {
    pub drain: Drain,
    /// Seconds between readings.
    pub dt: f64,
    pub readings: usize,
    /// When the clog starts, in seconds; `None` for a healthy drain.
    pub clog_start: Option<f64>,
    /// How long the outlet takes to close down, in seconds.
    pub clog_ramp: f64,
    /// Open fraction once fully clogged.
    pub clog_open: f64,
    /// Standard deviation of the height sensor in metres.
    pub sensor_noise: f64,
    /// Water above this height spills over the rim.
    pub tank_height: f64,
    pub seed: u64,
}

impl Scenario {
    pub fn standard(clog_start: Option<f64>) -> Self {
        Scenario {
            drain: Drain {
                tank_area: 0.5,
                orifice_area: 0.002,
                cd: 0.6,
            },
            dt: 10.0,
            readings: 2160, // six hours
            clog_start,
            clog_ramp: 1800.0,
            clog_open: 0.35,
            sensor_noise: 0.002,
            tank_height: 1.0,
            seed: 11,
        }
    }

    /// Open fraction of the outlet at time `t`.
    pub fn open_at(&self, t: f64) -> f64 {
        match self.clog_start {
            Some(start) if t > start => {
                let p = ((t - start) / self.clog_ramp).min(1.0);
                1.0 - p * (1.0 - self.clog_open)
            }
            _ => 1.0,
        }
    }
}

/// Steady trickle plus rain pulses every 80 minutes.
pub fn inflow_at(t: f64) -> f64 {
    let pulse = |centre: f64| 0.0012 * (-((t - centre) / 420.0).powi(2)).exp();
    0.0015
        + (0..6)
            .map(|i| pulse(1500.0 + 4800.0 * i as f64))
            .sum::<f64>()
}

/// Run the tank with 1 s physics steps and sample it every `dt` seconds.
pub fn simulate(s: &Scenario) -> Vec<Reading> {
    let mut rng = Rng::new(s.seed);
    let mut h = s.drain.steady_height(inflow_at(0.0), 1.0);
    let mut out = Vec::with_capacity(s.readings);
    let steps_per_reading = s.dt.round().max(1.0) as usize;

    for i in 0..s.readings {
        let t = i as f64 * s.dt;
        out.push(Reading {
            t,
            height: h + rng.noise(s.sensor_noise),
            inflow: inflow_at(t),
        });
        for k in 0..steps_per_reading {
            let tt = t + k as f64;
            let dh = (inflow_at(tt) - s.drain.outflow(h, s.open_at(tt))) / s.drain.tank_area;
            h = (h + dh).clamp(0.0, s.tank_height);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn healthy_drain_stays_near_equilibrium() {
        let s = Scenario::standard(None);
        let r = simulate(&s);
        assert_eq!(r.len(), s.readings);
        // A rain pulse lifts a healthy tank to about 0.26 m.
        let peak = r.iter().map(|x| x.height).fold(f64::MIN, f64::max);
        assert!(peak < 0.35, "healthy drain peaked at {peak} m");
        assert!(
            peak > s.drain.steady_height(0.0015, 1.0),
            "rain pulses should show"
        );
    }

    #[test]
    fn clogging_raises_the_water() {
        let healthy = simulate(&Scenario::standard(None));
        let clogged = simulate(&Scenario::standard(Some(3.0 * 3600.0)));
        let last = |v: &[Reading]| v[v.len() - 50..].iter().map(|r| r.height).sum::<f64>() / 50.0;
        assert!(last(&clogged) > 2.0 * last(&healthy));
    }

    #[test]
    fn open_fraction_ramps_then_holds() {
        let s = Scenario::standard(Some(100.0));
        assert_eq!(s.open_at(50.0), 1.0);
        assert!(s.open_at(100.0 + s.clog_ramp / 2.0) < 1.0);
        assert!((s.open_at(1e6) - s.clog_open).abs() < 1e-12);
    }

    #[test]
    fn simulation_is_repeatable() {
        let s = Scenario::standard(Some(1000.0));
        assert_eq!(simulate(&s), simulate(&s));
    }
}
