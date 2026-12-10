//! RAW white-balance pad: temperature and tint as one centred pad
//! (`RawWhiteBalancePad` in `Inspector.swift`).

use serde_json::json;

use super::Model;
use crate::json;
use crate::white_balance;

impl Model {
    /// Kelvin and tint as pad offsets: -100 cool/magenta to +100 warm/green.
    pub fn white_balance_pad(&self) -> (f64, f64) {
        let mode = json::string(self.value("io.raw_white_balance.mode"));
        let kelvin = match mode {
            "custom" => json::number(self.value("io.raw_white_balance.temperature")),
            "tungsten" => 2850.0,
            _ => 6504.0,
        };
        let tint = match mode {
            "custom" => json::number(self.value("io.raw_white_balance.tint")),
            _ => 1.0,
        };
        white_balance::offsets(kelvin, tint)
    }

    /// Pad press: custom Kelvin and tint at the offsets, one undo step.
    pub fn set_white_balance_pad(&mut self, temperature: f64, tint: f64) {
        let kelvin = snap(white_balance::temperature_at(temperature), 1667.0, 25000.0, 1.0);
        let tint = snap(white_balance::tint_value(tint), 0.01, 4.0, 0.001);
        let mut next = self.state.clone();
        self.set_in(&mut next, "io.raw_white_balance.mode", json!("custom"));
        self.set_in(&mut next, "io.raw_white_balance.temperature", json::num(kelvin));
        self.set_in(&mut next, "io.raw_white_balance.tint", json::num(tint));
        self.apply(next, "RAW White Balance");
    }

    /// White balance back to its defaults, one undo step.
    pub fn reset_white_balance(&mut self) {
        let mut next = self.state.clone();
        for path in [
            "io.raw_white_balance.mode",
            "io.raw_white_balance.temperature",
            "io.raw_white_balance.tint",
        ] {
            let value = self.default_value(path).clone();
            self.set_in(&mut next, path, value);
        }
        self.apply(next, "Reset White Balance");
    }
}

fn snap(value: f64, low: f64, high: f64, step: f64) -> f64 {
    (value.clamp(low, high) / step).round() * step
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pad_rounds_kelvin_and_tint_to_their_steps() {
        let kelvin = snap(white_balance::temperature_at(-40.0), 1667.0, 25000.0, 1.0);
        assert_eq!(kelvin.fract(), 0.0, "{kelvin}");
        assert!(kelvin < 6504.0);
        let tint = snap(white_balance::tint_value(60.0), 0.01, 4.0, 0.001);
        let thousandths = tint * 1000.0;
        assert!((thousandths - thousandths.round()).abs() < 1e-6, "{tint}");
        assert!(tint > 1.0);
    }
}
