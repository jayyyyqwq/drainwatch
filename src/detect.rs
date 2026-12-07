//! Turn raw readings into a blockage estimate and an alert level.

use crate::iforest::IsolationForest;
use crate::orifice::Drain;
use crate::sim::Reading;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Clear,
    Watch,
    Blocked,
}

impl Level {
    pub fn label(self) -> &'static str {
        match self {
            Level::Clear => "clear",
            Level::Watch => "WATCH",
            Level::Blocked => "BLOCKED",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Config {
    /// Readings per estimation window. Longer windows are steadier but slower.
    pub window: usize,
    /// Blockage fraction (1 - open) that raises `Watch`.
    pub watch: f64,
    /// Blockage fraction that raises `Blocked`.
    pub blocked: f64,
    /// Consecutive windows above a threshold before the level changes.
    pub sustain: usize,
    /// Number of first estimates assumed healthy, used to fit the forest.
    pub baseline: usize,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            window: 12,
            watch: 0.30,
            blocked: 0.55,
            sustain: 3,
            baseline: 200,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Estimate {
    pub t: f64,
    pub height: f64,
    /// Fraction of the outlet still open, from the mass balance.
    pub open: f64,
    /// 1 - open, floored at 0.
    pub blockage: f64,
    /// Isolation Forest score against the healthy baseline.
    pub anomaly: f64,
    pub level: Level,
}

/// Least-squares slope of height against time over `w`.
fn slope(w: &[Reading]) -> f64 {
    let n = w.len() as f64;
    let (mt, mh) = (
        w.iter().map(|r| r.t).sum::<f64>() / n,
        w.iter().map(|r| r.height).sum::<f64>() / n,
    );
    let num: f64 = w.iter().map(|r| (r.t - mt) * (r.height - mh)).sum();
    let den: f64 = w.iter().map(|r| (r.t - mt).powi(2)).sum();
    if den == 0.0 {
        0.0
    } else {
        num / den
    }
}

/// Estimate blockage over a series of readings.
///
/// The inflow in each reading is required: without it the mass balance cannot
/// separate "the drain is blocked" from "more water is arriving".
pub fn analyse(readings: &[Reading], drain: &Drain, cfg: &Config) -> Result<Vec<Estimate>, String> {
    if cfg.window < 3 {
        return Err("window must be at least 3 readings".into());
    }
    let needed = cfg
        .window
        .checked_add(cfg.baseline)
        .ok_or("window and baseline are too large")?;
    if readings.len() < needed {
        return Err(format!(
            "need at least {needed} readings (window {} + baseline {}), got {}",
            cfg.window,
            cfg.baseline,
            readings.len()
        ));
    }

    // 1. window features
    struct Raw {
        t: f64,
        h: f64,
        open: f64,
        slope: f64,
    }
    // A window the mass balance cannot read (an almost empty tank) stays in the
    // list as `None`, so it breaks the run of consecutive windows below.
    let slots: Vec<Option<Raw>> = readings
        .windows(cfg.window)
        .map(|w| {
            let n = w.len() as f64;
            let h = w.iter().map(|r| r.height).sum::<f64>() / n;
            let q = w.iter().map(|r| r.inflow).sum::<f64>() / n;
            let s = slope(w);
            drain.open_fraction(h, s, q).map(|open| Raw {
                t: w[w.len() - 1].t,
                h,
                open,
                slope: s,
            })
        })
        .collect();
    let raws: Vec<&Raw> = slots.iter().flatten().collect();
    if raws.len() <= cfg.baseline {
        return Err(
            "too few readable windows: the tank was nearly empty or the outlet area is tiny".into(),
        );
    }

    // 2. forest fitted on the first `baseline` readable windows, assumed healthy
    let feats: Vec<Vec<f64>> = raws.iter().map(|r| vec![r.open, r.h, r.slope]).collect();
    let forest = IsolationForest::fit(&feats[..cfg.baseline], 100, 256, 17)?;

    // 3. levels, with hysteresis in both directions so one noisy window cannot
    // raise or clear the alert
    let (mut above_watch, mut above_blocked, mut calm) = (0usize, 0usize, 0usize);
    let mut level = Level::Clear;
    let mut out = Vec::with_capacity(raws.len());
    let mut next_feature = 0;
    for slot in &slots {
        let Some(r) = slot else {
            (above_watch, above_blocked, calm) = (0, 0, 0);
            continue;
        };
        let f = &feats[next_feature];
        next_feature += 1;

        let blockage = (1.0 - r.open).max(0.0);
        above_watch = if blockage >= cfg.watch {
            above_watch + 1
        } else {
            0
        };
        above_blocked = if blockage >= cfg.blocked {
            above_blocked + 1
        } else {
            0
        };
        // "calm" means well below the watch line, not merely under it
        calm = if blockage < cfg.watch * 0.5 {
            calm + 1
        } else {
            0
        };
        if above_blocked >= cfg.sustain {
            level = Level::Blocked;
        } else if above_watch >= cfg.sustain && level == Level::Clear {
            level = Level::Watch;
        } else if calm >= cfg.sustain && level != Level::Clear {
            level = Level::Clear;
        }
        out.push(Estimate {
            t: r.t,
            height: r.h,
            open: r.open,
            blockage,
            anomaly: forest.score(f),
            level,
        });
    }
    Ok(out)
}

/// First time the level reached at least `target`.
pub fn first_reached(est: &[Estimate], target: Level) -> Option<f64> {
    let rank = |l: Level| match l {
        Level::Clear => 0,
        Level::Watch => 1,
        Level::Blocked => 2,
    };
    est.iter()
        .find(|e| rank(e.level) >= rank(target))
        .map(|e| e.t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::{simulate, Scenario};

    #[test]
    fn rejects_short_or_bad_input() {
        let s = Scenario::standard(None);
        let r = simulate(&s);
        let bad = Config {
            window: 2,
            ..Config::default()
        };
        assert!(analyse(&r, &s.drain, &bad).is_err());
        assert!(analyse(&r[..50], &s.drain, &Config::default()).is_err());
    }

    #[test]
    fn healthy_drain_never_raises_blocked() {
        let s = Scenario::standard(None);
        let est = analyse(&simulate(&s), &s.drain, &Config::default()).unwrap();
        assert!(first_reached(&est, Level::Blocked).is_none());
    }

    #[test]
    fn clog_is_found_after_it_starts_and_not_before() {
        let start = 3.0 * 3600.0;
        let s = Scenario::standard(Some(start));
        let est = analyse(&simulate(&s), &s.drain, &Config::default()).unwrap();
        let blocked = first_reached(&est, Level::Blocked).expect("clog not detected");
        assert!(
            blocked > start,
            "alarm at {blocked}s fired before the clog at {start}s"
        );
        assert!(
            blocked - start < 3000.0,
            "took {}s to flag",
            blocked - start
        );
    }

    #[test]
    fn estimate_tracks_the_true_open_fraction() {
        let s = Scenario::standard(Some(2.0 * 3600.0));
        let est = analyse(&simulate(&s), &s.drain, &Config::default()).unwrap();
        let end = est.last().unwrap();
        assert!(
            (end.open - s.clog_open).abs() < 0.08,
            "estimated {} vs true {}",
            end.open,
            s.clog_open
        );
    }
}
