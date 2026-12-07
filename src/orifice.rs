//! The orifice equation and the mass balance built on it.
//!
//! A tank of cross-section `A` drains through an outlet of area `a`:
//!
//! ```text
//! outflow   Q = Cd * a * open * sqrt(2 g h)
//! balance   A * dh/dt = inflow - Q
//! ```
//!
//! If we know the height `h`, how fast it moves and the inflow, the balance
//! can be solved for `open`, the fraction of the outlet that is still clear.

pub const G: f64 = 9.81;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Drain {
    /// Tank cross-section in m^2.
    pub tank_area: f64,
    /// Outlet area in m^2.
    pub orifice_area: f64,
    /// Discharge coefficient (about 0.6 for a sharp-edged orifice).
    pub cd: f64,
}

impl Drain {
    /// Outflow in m^3/s at water height `h` metres with `open` of the outlet clear.
    pub fn outflow(&self, h: f64, open: f64) -> f64 {
        if h <= 0.0 {
            return 0.0;
        }
        self.cd * self.orifice_area * open.clamp(0.0, 1.0) * (2.0 * G * h).sqrt()
    }

    /// Open fraction implied by the mass balance, or `None` when the tank is
    /// too empty for the outflow to say anything.
    pub fn open_fraction(&self, h: f64, dh_dt: f64, inflow: f64) -> Option<f64> {
        let full = self.outflow(h, 1.0);
        if full < 1e-9 {
            return None;
        }
        let open = (inflow - self.tank_area * dh_dt) / full;
        open.is_finite().then(|| open.clamp(0.0, 1.2))
    }

    /// The height at which a steady `inflow` balances the outflow.
    pub fn steady_height(&self, inflow: f64, open: f64) -> f64 {
        let k = self.cd * self.orifice_area * open.clamp(1e-9, 1.0);
        let v = inflow / k;
        v * v / (2.0 * G)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DRAIN: Drain = Drain {
        tank_area: 0.5,
        orifice_area: 0.002,
        cd: 0.6,
    };

    #[test]
    fn outflow_follows_torricelli() {
        let q = DRAIN.outflow(0.2, 1.0);
        assert!((q - 0.6 * 0.002 * (2.0 * G * 0.2).sqrt()).abs() < 1e-12);
        assert_eq!(DRAIN.outflow(0.0, 1.0), 0.0);
        assert_eq!(DRAIN.outflow(-1.0, 1.0), 0.0);
    }

    #[test]
    fn blocking_halves_outflow() {
        assert!((DRAIN.outflow(0.3, 0.5) * 2.0 - DRAIN.outflow(0.3, 1.0)).abs() < 1e-12);
    }

    #[test]
    fn open_fraction_recovers_the_blockage() {
        let (h, open) = (0.25, 0.4);
        let inflow = 0.0012;
        // choose dh/dt so the balance is exact
        let dh_dt = (inflow - DRAIN.outflow(h, open)) / DRAIN.tank_area;
        let got = DRAIN.open_fraction(h, dh_dt, inflow).unwrap();
        assert!((got - open).abs() < 1e-9, "got {got}");
    }

    #[test]
    fn non_finite_input_gives_no_estimate() {
        assert!(DRAIN.open_fraction(0.2, f64::NAN, 0.001).is_none());
        assert!(DRAIN.open_fraction(0.2, 0.0, f64::INFINITY).is_none());
    }

    #[test]
    fn empty_tank_gives_no_estimate() {
        assert!(DRAIN.open_fraction(0.0, 0.0, 0.001).is_none());
    }

    #[test]
    fn steady_height_is_where_flows_balance() {
        let inflow = 0.0015;
        let h = DRAIN.steady_height(inflow, 0.5);
        assert!((DRAIN.outflow(h, 0.5) - inflow).abs() < 1e-9);
        assert!(
            h > DRAIN.steady_height(inflow, 1.0),
            "a blocked drain sits higher"
        );
    }
}
