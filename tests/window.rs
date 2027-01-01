use causon::window::WindowIter;
use causon::{CausonError, Column, Config, Estimator, OutputFormat, Table, WindowBounds, analyze};

fn bounds(iter: WindowIter) -> Vec<(usize, usize)> {
    iter.map(|window| (window.start, window.end)).collect()
}

fn constructor_error(len: usize, window: Option<usize>, hop: Option<usize>) -> String {
    match WindowIter::new(len, window, hop) {
        Err(CausonError::Data(message)) => message,
        other => panic!("expected data error, got {other:?}"),
    }
}

#[test]
fn unset_window_yields_single_full_series_bounds() {
    let windows = WindowIter::new(10, None, None).expect("window iter");
    assert_eq!(
        windows.collect::<Vec<_>>(),
        vec![WindowBounds { start: 0, end: 10 }]
    );
    let empty = WindowIter::new(0, None, None).expect("window iter");
    assert_eq!(empty.collect::<Vec<_>>(), Vec::<WindowBounds>::new());
}

#[test]
fn fixed_window_defaults_hop_to_window_length() {
    let windows = WindowIter::new(12, Some(5), None).expect("window iter");
    assert_eq!(bounds(windows), vec![(0, 5), (5, 10)]);
    let quarter = WindowIter::new(10, Some(4), None).expect("window iter");
    assert_eq!(bounds(quarter), vec![(0, 4), (4, 8)]);
}

#[test]
fn explicit_hop_allows_overlap_and_drops_trailing_partial_window() {
    let windows = WindowIter::new(8, Some(3), Some(2)).expect("window iter");
    assert_eq!(bounds(windows), vec![(0, 3), (2, 5), (4, 7)]);
    let aligned = WindowIter::new(8, Some(4), Some(2)).expect("window iter");
    assert_eq!(bounds(aligned), vec![(0, 4), (2, 6), (4, 8)]);
}

#[test]
fn window_larger_than_series_is_empty() {
    let windows = WindowIter::new(5, Some(6), None).expect("window iter");
    assert_eq!(bounds(windows), Vec::new());
}

#[test]
fn window_equal_to_series_yields_single_full_window() {
    let windows = WindowIter::new(10, Some(10), Some(10)).expect("window iter");
    assert_eq!(bounds(windows), vec![(0, 10)]);
}

#[test]
fn maximum_window_is_empty_and_analyze_returns_data() {
    let windows = WindowIter::new(10, Some(usize::MAX), None).expect("window iter");
    assert_eq!(bounds(windows), Vec::new());
    let table = Table::from([
        (
            "X".to_string(),
            Column::Discrete(vec![0, 1, 2, 3, 0, 1, 2, 3, 0, 1]),
        ),
        (
            "Y".to_string(),
            Column::Discrete(vec![1, 2, 3, 0, 1, 2, 3, 0, 1, 2]),
        ),
    ]);
    let config = Config {
        source: "X".to_string(),
        target: "Y".to_string(),
        window: Some(usize::MAX),
        hop: None,
        estimator: Estimator::Discrete,
        lags: [1, 1],
        surrogates: 1,
        alpha: 0.05,
        seed: 7,
        format: OutputFormat::Jsonl,
    };
    match analyze(&table, &config) {
        Err(CausonError::Data(message)) => assert!(message.contains("window"), "{message}"),
        other => panic!("expected data error, got {other:?}"),
    }
}

#[test]
fn maximum_hop_yields_single_window_without_overflow() {
    let windows = WindowIter::new(10, Some(4), Some(usize::MAX)).expect("window iter");
    assert_eq!(bounds(windows), vec![(0, 4)]);
    let maximal = WindowIter::new(usize::MAX, Some(usize::MAX - 1), Some(usize::MAX - 1))
        .expect("window iter");
    assert_eq!(bounds(maximal), vec![(0, usize::MAX - 1)]);
}

#[test]
fn invalid_constructor_arguments_are_data_errors() {
    let zero_window = constructor_error(10, Some(0), None);
    assert!(zero_window.contains("window"), "{zero_window}");
    let zero_hop = constructor_error(10, Some(5), Some(0));
    assert!(zero_hop.contains("hop"), "{zero_hop}");
    let hop_without_window = constructor_error(10, None, Some(5));
    assert!(hop_without_window.contains("hop"), "{hop_without_window}");
    assert!(
        hop_without_window.contains("window"),
        "{hop_without_window}"
    );
}
