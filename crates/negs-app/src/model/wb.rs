//! RAW white-balance pad: temperature and tint as one centred pad
//! (`RawWhiteBalancePad` in `Inspector.swift`).

use serde_json::json;

use super::Model;
use crate::engine;
use crate::host;
use crate::json;
use crate::white_balance;

use anyhow::Result;

impl Model {
    /// The values the pad shows, with the presets resolved: Kelvin and tint.
    pub fn white_balance_values(&self) -> (f64, f64) {
        match json::string(self.value("io.raw_white_balance.mode")) {
            "custom" => (
                json::number(self.value("io.raw_white_balance.temperature")),
                json::number(self.value("io.raw_white_balance.tint")),
            ),
            "tungsten" => (2850.0, 1.0),
            _ => (6504.0, 1.0),
        }
    }

    /// Pad press: custom Kelvin and tint at the offsets, one undo step.
    pub fn set_white_balance_pad(&mut self, temperature: f64, tint: f64) {
        self.set_white_balance(
            white_balance::temperature_at(temperature),
            white_balance::tint_value(tint),
            "RAW White Balance",
        );
    }

    /// Selects camera WB preset, one undo step.
    pub fn set_white_balance_preset(&mut self, mode: &'static str, label: &'static str) {
        let mut next = self.state.clone();
        self.set_in(&mut next, "io.raw_white_balance.mode", json!(mode));
        self.apply(next, label);
    }

    /// Sets custom Kelvin and tint, one undo step.
    fn set_white_balance(&mut self, temperature: f64, tint: f64, label: &'static str) {
        let kelvin = snap(temperature, 1667.0, 25000.0, 1.0);
        let tint = snap(tint, 0.01, 4.0, 0.001);
        let mut next = self.state.clone();
        self.set_in(&mut next, "io.raw_white_balance.mode", json!("custom"));
        self.set_in(&mut next, "io.raw_white_balance.temperature", json::num(kelvin));
        self.set_in(&mut next, "io.raw_white_balance.tint", json::num(tint));
        self.apply(next, label);
    }

    /// Pick White Balance: read the RAW where the canvas was clicked, and
    /// set Kelvin and tint so that spot reads neutral. The engine decodes
    /// the photograph again for its 7x7 sample, so the film look and the scan
    /// never bias the reading.
    pub fn pick_white_balance(&mut self, x: f64, y: f64) -> bool {
        let Some(source) = self.source.clone() else { return false };
        let Some(engine) = self.engine.clone() else {
            self.report(&anyhow::anyhow!("The image engine is not running."));
            return false;
        };
        let picked = source.clone();
        self.status = "Reading the light…".into();
        self.mark(super::dirty::STATUS);
        let command = json!({
            "command": "estimate_neutral_white_balance",
            "input": source,
            "x": x,
            "y": y
        });
        engine.request(command, engine::timeout_for("estimate_neutral_white_balance"), move |result| {
            host::post(move |model: &mut Model| model.white_balance_picked(picked, result));
        });
        true
    }

    fn white_balance_picked(&mut self, source: std::path::PathBuf, result: Result<(u64, serde_json::Value)>) {
        // The decode takes a moment; a reply for a photograph that has since
        // closed must not set this one's balance.
        if self.source.as_ref() != Some(&source) {
            return;
        }
        let reply = match result {
            Ok((_, reply)) => reply,
            Err(error) => {
                self.status.clear();
                self.mark(super::dirty::STATUS);
                self.report(&error);
                return;
            }
        };
        let temperature = json::number(&reply["temperature"]);
        let tint = json::number(&reply["tint"]);
        self.status.clear();
        self.mark(super::dirty::STATUS);
        if !temperature.is_finite() || !tint.is_finite() || temperature <= 0.0 || tint <= 0.0 {
            self.report(&anyhow::anyhow!("That spot cannot give a reliable white balance."));
            return;
        }
        self.set_white_balance(temperature, tint, "Pick White Balance");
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
