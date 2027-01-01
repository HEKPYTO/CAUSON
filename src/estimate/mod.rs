use infomeasure::estimators::traits::GlobalValue;
use infomeasure::estimators::transfer_entropy::TransferEntropy;
use ndarray::Array1;

use crate::config::Estimator;
use crate::error::CausonError;

fn validate_pairs(source_len: usize, target_len: usize) -> Result<(), CausonError> {
    if source_len != target_len {
        return Err(CausonError::Data(format!(
            "source length {source_len} does not match target length {target_len}"
        )));
    }
    Ok(())
}

fn minimum_length(lags: [usize; 2], extra: usize) -> usize {
    lags[0].max(lags[1]).saturating_add(extra)
}

fn validate_length(length: usize, lags: [usize; 2], minimum: usize) -> Result<(), CausonError> {
    if lags[0] == 0 || lags[1] == 0 {
        return Err(CausonError::Data("lags must be positive".to_string()));
    }
    if length < minimum {
        return Err(CausonError::Data(format!(
            "series length {length} is too short for lags [{}, {}]; at least {minimum} samples are required",
            lags[0], lags[1]
        )));
    }
    Ok(())
}

type ContinuousEstimate = fn(&Array1<f64>, &Array1<f64>, [usize; 2]) -> f64;

fn normalize_estimate(estimate: f64) -> Result<f64, CausonError> {
    if !estimate.is_finite() {
        return Err(CausonError::Data(format!(
            "transfer entropy estimate is not finite: {estimate}"
        )));
    }
    if estimate == 0.0 {
        Ok(0.0)
    } else {
        Ok(estimate)
    }
}

fn prepare_arrays<T: Clone>(
    source: &[T],
    target: &[T],
    lags: [usize; 2],
    minimum: usize,
) -> Result<(Array1<T>, Array1<T>), CausonError> {
    validate_pairs(source.len(), target.len())?;
    validate_length(source.len(), lags, minimum)?;
    Ok((Array1::from(source.to_vec()), Array1::from(target.to_vec())))
}

pub(crate) fn discrete_transfer_entropy(
    source: &[i32],
    target: &[i32],
    lags: [usize; 2],
) -> Result<f64, CausonError> {
    let (source_array, target_array) =
        prepare_arrays(source, target, lags, minimum_length(lags, 1))?;
    let estimate =
        TransferEntropy::new_discrete_mle(&source_array, &target_array, lags[0], lags[1], 1)
            .global_value();
    normalize_estimate(estimate)
}

pub(crate) fn continuous_transfer_entropy(
    source: &[f64],
    target: &[f64],
    estimator: Estimator,
    lags: [usize; 2],
) -> Result<f64, CausonError> {
    let (extra, estimate): (usize, ContinuousEstimate) = match estimator {
        Estimator::Ordinal => (3, |source, target, lags| {
            TransferEntropy::new_ordinal(source, target, 3, lags[0], lags[1], 1, true)
                .global_value()
        }),
        Estimator::Kernel => (3, |source, target, lags| {
            TransferEntropy::new_kernel(source, target, lags[0], lags[1], 1, 1.0).global_value()
        }),
        Estimator::Ksg => (5, |source, target, lags| {
            TransferEntropy::new_ksg(source, target, lags[0], lags[1], 1, 3, 0.0).global_value()
        }),
        Estimator::Discrete => {
            return Err(CausonError::Data(
                "discrete estimator requires discrete columns".to_string(),
            ));
        }
    };
    let (source_array, target_array) =
        prepare_arrays(source, target, lags, minimum_length(lags, extra))?;
    normalize_estimate(estimate(&source_array, &target_array, lags))
}
