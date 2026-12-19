//! Exact counts of small non-negative sizes, such as tokens or candidates
//! per row.

use std::collections::BTreeMap;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Histogram {
    counts: BTreeMap<usize, u64>,
    samples: u64,
}

impl Histogram {
    pub fn record(&mut self, size: usize) {
        *self.counts.entry(size).or_default() += 1;
        self.samples += 1;
    }

    pub fn samples(&self) -> u64 {
        self.samples
    }

    pub fn max(&self) -> Option<usize> {
        self.counts.keys().next_back().copied()
    }

    /// The smallest recorded size with at least the fraction `quantile` of
    /// the samples at or below it. `quantile` is clamped to [0, 1].
    pub fn quantile(&self, quantile: f64) -> Option<usize> {
        if self.samples == 0 {
            return None;
        }
        let rank = (quantile.clamp(0.0, 1.0) * self.samples as f64)
            .ceil()
            .max(1.0) as u64;
        let mut seen = 0;
        self.counts.iter().find_map(|(size, count)| {
            seen += count;
            (seen >= rank).then_some(*size)
        })
    }

    pub fn mean(&self) -> Option<f64> {
        (self.samples > 0).then(|| {
            let total: f64 = self
                .counts
                .iter()
                .map(|(size, count)| *size as f64 * *count as f64)
                .sum();
            total / self.samples as f64
        })
    }

    /// Each recorded size with its count, smallest first.
    pub fn buckets(&self) -> impl Iterator<Item = (usize, u64)> + '_ {
        self.counts.iter().map(|(size, count)| (*size, *count))
    }
}
