//! RAW white-balance pad maths, ported from the Mac's `EditorModel`:
//! Kelvin and tint as the pad's centred offsets.

/// Pad travel for a Kelvin value: -100 cool to +100 warm, 0 at 6504 K.
pub fn temperature_position(kelvin: f64) -> f64 {
    let normalized = (kelvin.clamp(1667.0, 25000.0) / 1667.0).ln() / (25000.0f64 / 1667.0).ln();
    let neutral = (6504.0f64 / 1667.0).ln() / (25000.0f64 / 1667.0).ln();
    if normalized < neutral {
        -((neutral - normalized) / neutral).sqrt() * 100.0
    } else {
        ((normalized - neutral) / (1.0 - neutral)).sqrt() * 100.0
    }
}

/// Kelvin at a pad offset: -100 cool to +100 warm.
pub fn temperature_at(position: f64) -> f64 {
    let position = position.clamp(-100.0, 100.0);
    let neutral = (6504.0f64 / 1667.0).ln() / (25000.0f64 / 1667.0).ln();
    let amount = (position / 100.0) * (position / 100.0);
    let normalized = if position < 0.0 { neutral - amount * neutral } else { neutral + amount * (1.0 - neutral) };
    1667.0 * (25000.0f64 / 1667.0).powf(normalized)
}

/// Tint pad offset: -100 magenta to +100 green, 0 at 1.
pub fn tint_amount(tint: f64) -> f64 {
    let tint = tint.clamp(0.01, 4.0);
    if tint < 1.0 {
        -((tint).ln() / 0.01f64.ln()).sqrt() * 100.0
    } else {
        ((tint).ln() / 4.0f64.ln()).sqrt() * 100.0
    }
}

/// Tint value at a pad offset: 0.01 to 4.
pub fn tint_value(amount: f64) -> f64 {
    let amount = amount.clamp(-100.0, 100.0);
    let eased = (amount / 100.0) * (amount / 100.0);
    if amount < 0.0 { 0.01f64.powf(eased) } else { 4.0f64.powf(eased) }
}

/// The pad's offsets for a Kelvin value and tint, both centred at 0.
pub fn offsets(kelvin: f64, tint: f64) -> (f64, f64) {
    (temperature_position(kelvin), tint_amount(tint))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neutral_pad_offsets_are_zero() {
        assert!(offsets(6504.0, 1.0).0.abs() < 1e-6);
        assert!(offsets(6504.0, 1.0).1.abs() < 1e-6);
    }

    #[test]
    fn pad_offsets_round_trip() {
        for kelvin in [1667.0, 3000.0, 6504.0, 12000.0, 25000.0] {
            let position = temperature_position(kelvin);
            assert!((temperature_at(position) - kelvin).abs() < kelvin * 1e-6, "{kelvin}");
        }
        for tint in [0.01, 0.5, 1.0, 2.0, 4.0] {
            let amount = tint_amount(tint);
            assert!((tint_value(amount) - tint).abs() < 1e-9, "{tint}");
        }
    }

    #[test]
    fn cool_is_negative_and_warm_positive() {
        assert!(temperature_position(2850.0) < 0.0);
        assert!(temperature_position(9000.0) > 0.0);
        assert_eq!(temperature_position(1667.0), -100.0);
        assert_eq!(temperature_position(25000.0), 100.0);
    }
}
