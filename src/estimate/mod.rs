use infomeasure::estimators::traits::GlobalValue;
use infomeasure::estimators::transfer_entropy::TransferEntropy;
use ndarray::{Array1, Axis};

use crate::config::{Estimator, MAX_KERNEL_LAG};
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

fn all_equal(values: &Array1<f64>) -> bool {
    let mut iter = values.iter();
    let Some(first) = iter.next() else {
        return true;
    };
    iter.all(|value| value == first)
}

fn kernel_transfer_entropy(
    source: &Array1<f64>,
    target: &Array1<f64>,
    lags: [usize; 2],
) -> Result<f64, CausonError> {
    macro_rules! kernel_te {
        ($source:expr, $target:expr, $src_lag:literal, $dst_lag:literal) => {
            infomeasure::new_kernel_te!(
                $source,
                $target,
                $src_lag,
                $dst_lag,
                1,
                1,
                1,
                "box".to_string(),
                1.0
            )
            .global_value()
        };
    }
    macro_rules! kernel_match {
        (@emit $lags:ident, $source:ident, $target:ident, { $($arms:tt)* }) => {
            match $lags {
                $($arms)*
                _ => Err(CausonError::Data(format!(
                    "kernel lags must be between 1 and {MAX_KERNEL_LAG}, got [{}, {}]",
                    $lags[0], $lags[1]
                ))),
            }
        };
        (@sources $lags:ident, $source:ident, $target:ident, { $($arms:tt)* }, [], $all_dsts:tt) => {
            kernel_match!(@emit $lags, $source, $target, { $($arms)* })
        };
        (@sources $lags:ident, $source:ident, $target:ident, { $($arms:tt)* }, [$src_lag:literal $(, $rest_src:literal)*], $all_dsts:tt) => {
            kernel_match!(
                @dests $lags,
                $source,
                $target,
                { $($arms)* },
                [$($rest_src),*],
                $src_lag,
                $all_dsts,
                $all_dsts
            )
        };
        (@dests $lags:ident, $source:ident, $target:ident, { $($arms:tt)* }, $rest_srcs:tt, $src_lag:literal, [], $all_dsts:tt) => {
            kernel_match!(@sources $lags, $source, $target, { $($arms)* }, $rest_srcs, $all_dsts)
        };
        (@dests $lags:ident, $source:ident, $target:ident, { $($arms:tt)* }, $rest_srcs:tt, $src_lag:literal, [$dst_lag:literal $(, $rest_dst:literal)*], $all_dsts:tt) => {
            kernel_match!(
                @dests $lags,
                $source,
                $target,
                { $($arms)* [$src_lag, $dst_lag] => Ok(kernel_te!(&$source, &$target, $src_lag, $dst_lag)), },
                $rest_srcs,
                $src_lag,
                [$($rest_dst),*],
                $all_dsts
            )
        };
        ($lags:ident, $source:ident, $target:ident, $srcs:tt, $dsts:tt) => {
            kernel_match!(@sources $lags, $source, $target, {}, $srcs, $dsts)
        };
    }
    let source = source.clone().insert_axis(Axis(1));
    let target = target.clone().insert_axis(Axis(1));
    kernel_match!(
        lags,
        source,
        target,
        [1, 2, 3, 4, 5, 6, 7, 8],
        [1, 2, 3, 4, 5, 6, 7, 8]
    )
}

pub(crate) fn continuous_transfer_entropy(
    source: &[f64],
    target: &[f64],
    estimator: Estimator,
    lags: [usize; 2],
) -> Result<f64, CausonError> {
    let extra = match estimator {
        Estimator::Ordinal | Estimator::Kernel => 3,
        Estimator::Ksg => 5,
        Estimator::Discrete => {
            return Err(CausonError::Data(
                "discrete estimator requires discrete columns".to_string(),
            ));
        }
    };
    let (source_array, target_array) =
        prepare_arrays(source, target, lags, minimum_length(lags, extra))?;
    if estimator == Estimator::Ksg && (all_equal(&source_array) || all_equal(&target_array)) {
        return Ok(0.0);
    }
    let estimate = match estimator {
        Estimator::Ordinal => {
            TransferEntropy::new_ordinal(&source_array, &target_array, 3, lags[0], lags[1], 1, true)
                .global_value()
        }
        Estimator::Kernel => kernel_transfer_entropy(&source_array, &target_array, lags)?,
        Estimator::Ksg => {
            TransferEntropy::new_ksg(&source_array, &target_array, lags[0], lags[1], 1, 3, 0.0)
                .global_value()
        }
        Estimator::Discrete => unreachable!(),
    };
    normalize_estimate(estimate)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kernel_rejects_lags_outside_supported_range() {
        let source: Vec<f64> = (0..16).map(|i| ((i * 7 + 1) % 11) as f64).collect();
        let target: Vec<f64> = (0..16).map(|i| ((i * 5 + 3) % 13) as f64).collect();
        for lags in [[9, 1], [1, 9]] {
            let message =
                match continuous_transfer_entropy(&source, &target, Estimator::Kernel, lags) {
                    Err(CausonError::Data(message)) => message,
                    other => panic!("expected data error, got {other:?}"),
                };
            assert!(message.contains("between 1 and 8"), "{message}");
        }
        let (short_source, short_target) = (source[..11].to_vec(), target[..11].to_vec());
        let message = match continuous_transfer_entropy(
            &short_source,
            &short_target,
            Estimator::Kernel,
            [9, 1],
        ) {
            Err(CausonError::Data(message)) => message,
            other => panic!("expected data error, got {other:?}"),
        };
        assert!(message.contains("length"), "{message}");
    }
}
