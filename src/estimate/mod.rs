use infomeasure::estimators::traits::GlobalValue;
use infomeasure::estimators::transfer_entropy::TransferEntropy;
use ndarray::Array1;

use crate::error::CausonError;

fn validate_series(length: usize, lags: [usize; 2]) -> Result<(), CausonError> {
    if lags[0] == 0 || lags[1] == 0 {
        return Err(CausonError::Data("lags must be positive".to_string()));
    }
    let max_lag = lags[0].max(lags[1]);
    if length <= max_lag {
        return Err(CausonError::Data(format!(
            "series length {length} is too short for lags [{}, {}]; at least {} samples are required",
            lags[0],
            lags[1],
            max_lag.saturating_add(1)
        )));
    }
    Ok(())
}

pub(crate) fn discrete_transfer_entropy(
    source: &[i32],
    target: &[i32],
    lags: [usize; 2],
) -> Result<f64, CausonError> {
    if source.len() != target.len() {
        return Err(CausonError::Data(format!(
            "source length {} does not match target length {}",
            source.len(),
            target.len()
        )));
    }
    validate_series(source.len(), lags)?;
    let source_array = Array1::from(source.to_vec());
    let target_array = Array1::from(target.to_vec());
    let estimate =
        TransferEntropy::new_discrete_mle(&source_array, &target_array, lags[0], lags[1], 1)
            .global_value();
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
