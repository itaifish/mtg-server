use mtg_encode::Histogram;

#[test]
fn an_empty_histogram_has_no_statistics() {
    let histogram = Histogram::default();
    assert_eq!(histogram.samples(), 0);
    assert_eq!(histogram.max(), None);
    assert_eq!(histogram.quantile(0.5), None);
    assert_eq!(histogram.mean(), None);
}

#[test]
fn quantiles_mean_and_max_follow_the_samples() {
    let mut histogram = Histogram::default();
    for size in [1, 2, 2, 3, 10] {
        histogram.record(size);
    }
    assert_eq!(histogram.samples(), 5);
    assert_eq!(histogram.max(), Some(10));
    assert_eq!(histogram.quantile(0.0), Some(1));
    assert_eq!(histogram.quantile(0.5), Some(2));
    assert_eq!(histogram.quantile(0.8), Some(3));
    assert_eq!(histogram.quantile(1.0), Some(10));
    assert_eq!(histogram.mean(), Some(3.6));
    assert_eq!(
        histogram.buckets().collect::<Vec<_>>(),
        vec![(1, 1), (2, 2), (3, 1), (10, 1)]
    );
}
