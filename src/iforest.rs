//! Isolation Forest (Liu, Ting and Zhou, 2008).
//!
//! Anomalies are few and different, so random splits isolate them in fewer
//! steps. The score is `2^(-E[path length] / c(n))`: near 1 is anomalous, well
//! under 0.5 is ordinary.

use crate::rng::Rng;

use std::f64::consts::EULER_GAMMA;

enum Node {
    Leaf {
        size: usize,
    },
    Split {
        feature: usize,
        value: f64,
        left: Box<Node>,
        right: Box<Node>,
    },
}

pub struct IsolationForest {
    trees: Vec<Node>,
    sample_size: usize,
}

/// Average path length of an unsuccessful search in a binary search tree of `n` nodes.
fn c(n: usize) -> f64 {
    match n {
        0 | 1 => 0.0,
        2 => 1.0,
        _ => {
            let n = n as f64;
            2.0 * ((n - 1.0).ln() + EULER_GAMMA) - 2.0 * (n - 1.0) / n
        }
    }
}

impl IsolationForest {
    /// Grow `n_trees` trees, each on a random sample of up to `sample_size` rows.
    pub fn fit(
        data: &[Vec<f64>],
        n_trees: usize,
        sample_size: usize,
        seed: u64,
    ) -> Result<Self, String> {
        if data.len() < 2 {
            return Err("need at least 2 rows to fit".into());
        }
        let dims = data[0].len();
        if dims == 0
            || data
                .iter()
                .any(|r| r.len() != dims || r.iter().any(|v| !v.is_finite()))
        {
            return Err("rows must be non-empty, equal length and finite".into());
        }
        if n_trees == 0 || sample_size < 2 {
            return Err("need n_trees >= 1 and sample_size >= 2".into());
        }

        let psi = sample_size.min(data.len());
        let height_limit = (psi as f64).log2().ceil() as usize;
        let mut rng = Rng::new(seed);
        let mut trees = Vec::with_capacity(n_trees);
        for _ in 0..n_trees {
            let rows = sample(data.len(), psi, &mut rng);
            trees.push(grow(data, &rows, 0, height_limit, &mut rng));
        }
        Ok(IsolationForest {
            trees,
            sample_size: psi,
        })
    }

    /// Anomaly score in (0, 1].
    pub fn score(&self, x: &[f64]) -> f64 {
        let mean: f64 =
            self.trees.iter().map(|t| path_length(t, x, 0)).sum::<f64>() / self.trees.len() as f64;
        2f64.powf(-mean / c(self.sample_size))
    }
}

/// `k` distinct indices out of `0..n` (partial Fisher-Yates).
fn sample(n: usize, k: usize, rng: &mut Rng) -> Vec<usize> {
    let mut idx: Vec<usize> = (0..n).collect();
    for i in 0..k {
        let j = i + rng.below(n - i);
        idx.swap(i, j);
    }
    idx.truncate(k);
    idx
}

fn grow(data: &[Vec<f64>], rows: &[usize], depth: usize, limit: usize, rng: &mut Rng) -> Node {
    if depth >= limit || rows.len() <= 1 {
        return Node::Leaf { size: rows.len() };
    }
    // Only features that still vary can split; pick one at random.
    let dims = data[0].len();
    let varying: Vec<(usize, f64, f64)> = (0..dims)
        .filter_map(|f| {
            let (lo, hi) = rows.iter().fold((f64::MAX, f64::MIN), |(lo, hi), &r| {
                (lo.min(data[r][f]), hi.max(data[r][f]))
            });
            (hi > lo).then_some((f, lo, hi))
        })
        .collect();
    if varying.is_empty() {
        return Node::Leaf { size: rows.len() };
    }
    let (feature, lo, hi) = varying[rng.below(varying.len())];
    let value = lo + rng.unit() * (hi - lo);
    let (left, right): (Vec<usize>, Vec<usize>) =
        rows.iter().partition(|&&r| data[r][feature] < value);
    Node::Split {
        feature,
        value,
        left: Box::new(grow(data, &left, depth + 1, limit, rng)),
        right: Box::new(grow(data, &right, depth + 1, limit, rng)),
    }
}

fn path_length(node: &Node, x: &[f64], depth: usize) -> f64 {
    match node {
        Node::Leaf { size } => depth as f64 + c(*size),
        Node::Split {
            feature,
            value,
            left,
            right,
        } => {
            let next = if x[*feature] < *value { left } else { right };
            path_length(next, x, depth + 1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cluster(rng: &mut Rng, n: usize) -> Vec<Vec<f64>> {
        (0..n)
            .map(|_| vec![rng.noise(0.1), rng.noise(0.1)])
            .collect()
    }

    #[test]
    fn outlier_scores_higher_than_inlier() {
        let mut rng = Rng::new(1);
        let data = cluster(&mut rng, 300);
        let forest = IsolationForest::fit(&data, 100, 128, 7).unwrap();
        let inlier = forest.score(&[0.0, 0.0]);
        let outlier = forest.score(&[3.0, 3.0]);
        assert!(
            outlier > inlier + 0.15,
            "inlier {inlier}, outlier {outlier}"
        );
        assert!(
            outlier > 0.6 && inlier < 0.5,
            "inlier {inlier}, outlier {outlier}"
        );
    }

    #[test]
    fn fitting_is_deterministic_for_a_seed() {
        let mut rng = Rng::new(2);
        let data = cluster(&mut rng, 100);
        let a = IsolationForest::fit(&data, 20, 64, 9)
            .unwrap()
            .score(&[1.0, 1.0]);
        let b = IsolationForest::fit(&data, 20, 64, 9)
            .unwrap()
            .score(&[1.0, 1.0]);
        assert_eq!(a, b);
    }

    #[test]
    fn rejects_bad_input() {
        assert!(IsolationForest::fit(&[vec![1.0]], 10, 8, 1).is_err());
        assert!(IsolationForest::fit(&[vec![1.0], vec![1.0, 2.0]], 10, 8, 1).is_err());
        assert!(IsolationForest::fit(&[vec![1.0], vec![f64::NAN]], 10, 8, 1).is_err());
        assert!(IsolationForest::fit(&[vec![1.0], vec![2.0]], 0, 8, 1).is_err());
    }

    #[test]
    fn constant_data_does_not_panic() {
        let data = vec![vec![1.0, 1.0]; 20];
        let forest = IsolationForest::fit(&data, 10, 16, 3).unwrap();
        assert!(forest.score(&[1.0, 1.0]).is_finite());
    }

    #[test]
    fn expected_path_length_constant() {
        assert_eq!(c(1), 0.0);
        assert_eq!(c(2), 1.0);
        assert!((c(256) - 10.24).abs() < 0.05);
    }
}
