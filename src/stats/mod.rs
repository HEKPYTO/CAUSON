use crate::error::CausonError;

pub fn empirical_p_value(exceedances: usize, surrogates: usize) -> Result<f64, CausonError> {
    if surrogates == 0 {
        return Err(CausonError::Data(
            "surrogate count must be greater than zero".to_string(),
        ));
    }
    if exceedances > surrogates {
        return Err(CausonError::Data(format!(
            "exceedance count {exceedances} exceeds surrogate count {surrogates}"
        )));
    }
    Ok((1.0 + exceedances as f64) / (surrogates as f64 + 1.0))
}

pub fn benjamini_hochberg(p_values: &[f64]) -> Result<Vec<f64>, CausonError> {
    let mut indexed = p_values
        .iter()
        .enumerate()
        .map(|(index, p)| {
            if !p.is_finite() || *p <= 0.0 || *p > 1.0 {
                Err(CausonError::Data(format!(
                    "p-value at index {index} must be finite and in (0, 1]: {p}"
                )))
            } else {
                Ok((index, *p))
            }
        })
        .collect::<Result<Vec<_>, _>>()?;
    let count = indexed.len();
    if count == 0 {
        return Ok(Vec::new());
    }
    indexed.sort_by(|left, right| left.1.total_cmp(&right.1).then(left.0.cmp(&right.0)));
    let mut adjusted = vec![0.0; count];
    let mut running = 1.0f64;
    for position in (0..count).rev() {
        let rank = position + 1;
        let (original_index, p) = indexed[position];
        let candidate = (count as f64 * p) / rank as f64;
        running = running.min(candidate).min(1.0);
        adjusted[original_index] = running;
    }
    Ok(adjusted)
}
