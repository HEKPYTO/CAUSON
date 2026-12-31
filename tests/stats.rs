use causon::CausonError;
use causon::stats::{benjamini_hochberg, empirical_p_value};

#[test]
fn empirical_p_value_matches_formula_at_bounds_and_middle() {
    assert_eq!(empirical_p_value(0, 199).expect("zero exceedances"), 0.005);
    assert_eq!(empirical_p_value(5, 199).expect("mid exceedances"), 0.03);
    assert_eq!(empirical_p_value(10, 10).expect("all exceedances"), 1.0);
    assert_eq!(empirical_p_value(0, 1).expect("one surrogate"), 0.5);
    assert_eq!(empirical_p_value(1, 1).expect("one exceedance"), 1.0);
}

#[test]
fn empirical_p_value_rejects_invalid_counts() {
    assert!(matches!(empirical_p_value(0, 0), Err(CausonError::Data(_))));
    assert!(matches!(empirical_p_value(1, 0), Err(CausonError::Data(_))));
    assert!(matches!(empirical_p_value(2, 1), Err(CausonError::Data(_))));
    assert!(matches!(
        empirical_p_value(200, 199),
        Err(CausonError::Data(_))
    ));
}

#[test]
fn benjamini_hochberg_matches_hand_computed_vector() {
    let p_values = [0.0625, 0.125, 0.25, 0.5];
    let expected = vec![0.25, 0.25, 0.3333333333333333, 0.5];
    assert_eq!(benjamini_hochberg(&p_values).expect("q values"), expected);
}

#[test]
fn benjamini_hochberg_maps_sorted_adjustments_back_to_input_order() {
    let p_values = [0.5, 0.0625, 0.25, 0.125];
    let expected = vec![0.5, 0.25, 0.3333333333333333, 0.25];
    assert_eq!(benjamini_hochberg(&p_values).expect("q values"), expected);
}

#[test]
fn benjamini_hochberg_preserves_ties_single_values_and_empty_input() {
    assert_eq!(
        benjamini_hochberg(&[0.25, 0.25]).expect("tied q values"),
        vec![0.25, 0.25]
    );
    assert_eq!(
        benjamini_hochberg(&[0.03]).expect("single q value"),
        vec![0.03]
    );
    assert_eq!(
        benjamini_hochberg(&[]).expect("empty q values"),
        Vec::<f64>::new()
    );
}

#[test]
fn benjamini_hochberg_caps_adjusted_values_at_one() {
    assert_eq!(
        benjamini_hochberg(&[0.9, 1.0]).expect("capped q values"),
        vec![1.0, 1.0]
    );
}

#[test]
fn benjamini_hochberg_rejects_invalid_p_values() {
    assert!(matches!(
        benjamini_hochberg(&[0.0]),
        Err(CausonError::Data(_))
    ));
    assert!(matches!(
        benjamini_hochberg(&[-0.1]),
        Err(CausonError::Data(_))
    ));
    assert!(matches!(
        benjamini_hochberg(&[1.1]),
        Err(CausonError::Data(_))
    ));
    assert!(matches!(
        benjamini_hochberg(&[f64::NAN]),
        Err(CausonError::Data(_))
    ));
    assert!(matches!(
        benjamini_hochberg(&[f64::INFINITY]),
        Err(CausonError::Data(_))
    ));
    assert!(matches!(
        benjamini_hochberg(&[f64::NEG_INFINITY]),
        Err(CausonError::Data(_))
    ));
    assert!(matches!(
        benjamini_hochberg(&[0.5, 0.0]),
        Err(CausonError::Data(_))
    ));
}
