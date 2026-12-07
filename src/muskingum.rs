//! Muskingum flood routing: how a reach of drain or channel delays and
//! flattens a flow peak.
//!
//! ```text
//! O[t+1] = C0 * I[t+1] + C1 * I[t] + C2 * O[t]
//! ```
//!
//! `K` is the storage time constant and `X` the weighting between inflow and
//! outflow storage (0 to 0.5). The time step must satisfy `2KX <= dt <= 2K(1-X)`
//! or a coefficient goes negative and the routing becomes unstable.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Muskingum {
    pub c0: f64,
    pub c1: f64,
    pub c2: f64,
}

impl Muskingum {
    /// `k` and `dt` in the same unit (seconds here), `x` in [0, 0.5].
    pub fn new(k: f64, x: f64, dt: f64) -> Result<Self, String> {
        if !(k.is_finite() && dt.is_finite()) || k <= 0.0 || dt <= 0.0 || !(0.0..=0.5).contains(&x)
        {
            return Err("need finite k > 0, finite dt > 0 and 0 <= x <= 0.5".into());
        }
        let denom = 2.0 * k * (1.0 - x) + dt;
        let c0 = (dt - 2.0 * k * x) / denom;
        let c1 = (dt + 2.0 * k * x) / denom;
        let c2 = (2.0 * k * (1.0 - x) - dt) / denom;
        if c0 < 0.0 || c2 < 0.0 {
            return Err(format!(
                "unstable: dt must be between {:.1} and {:.1} for k={k}, x={x}",
                2.0 * k * x,
                2.0 * k * (1.0 - x)
            ));
        }
        Ok(Muskingum { c0, c1, c2 })
    }

    /// Route an inflow series; the outflow starts equal to the first inflow.
    pub fn route(&self, inflow: &[f64]) -> Vec<f64> {
        let mut out = Vec::with_capacity(inflow.len());
        for (i, &inf) in inflow.iter().enumerate() {
            let next = match i {
                0 => inf,
                _ => self.c0 * inf + self.c1 * inflow[i - 1] + self.c2 * out[i - 1],
            };
            out.push(next);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coefficients_sum_to_one() {
        let m = Muskingum::new(100.0, 0.2, 60.0).unwrap();
        assert!((m.c0 + m.c1 + m.c2 - 1.0).abs() < 1e-12);
    }

    #[test]
    fn rejects_unstable_and_invalid_settings() {
        assert!(Muskingum::new(100.0, 0.2, 5.0).is_err(), "dt below 2KX");
        assert!(
            Muskingum::new(100.0, 0.2, 400.0).is_err(),
            "dt above 2K(1-X)"
        );
        assert!(Muskingum::new(0.0, 0.2, 60.0).is_err());
        assert!(Muskingum::new(100.0, 0.9, 60.0).is_err());
        assert!(Muskingum::new(f64::NAN, 0.2, 60.0).is_err());
        assert!(Muskingum::new(f64::INFINITY, 0.2, 60.0).is_err());
        assert!(Muskingum::new(100.0, 0.2, f64::NAN).is_err());
    }

    #[test]
    fn steady_flow_passes_through_unchanged() {
        let m = Muskingum::new(100.0, 0.2, 60.0).unwrap();
        let out = m.route(&[2.0; 30]);
        assert!(out.iter().all(|&q| (q - 2.0).abs() < 1e-9));
    }

    #[test]
    fn a_peak_is_delayed_and_flattened() {
        let m = Muskingum::new(200.0, 0.1, 60.0).unwrap();
        let mut inflow = vec![1.0; 40];
        inflow[10..14].fill(5.0);
        let out = m.route(&inflow);
        let peak = |s: &[f64]| s.iter().cloned().fold(f64::MIN, f64::max);
        let at = |s: &[f64]| s.iter().position(|&v| v == peak(s)).unwrap();
        assert!(peak(&out) < peak(&inflow));
        assert!(at(&out) > at(&inflow));
    }
}
