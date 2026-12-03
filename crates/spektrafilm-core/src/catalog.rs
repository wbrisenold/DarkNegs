//! The stock catalog the apps build their pickers and parameter defaults
//! from: each profile's kind and pairing, the per-stock preset values an edit
//! shows while it leaves them unset (null), the engine's defaults and the
//! paths where null is a value. The native helper answers `catalog` with it,
//! and the browser build generates `web/catalog.json` from it.
use crate::{params::RuntimeParams, profile};
use serde_json::{Value, json};
use std::path::Path;

/// Parameter paths and value kinds derived from the runtime model's serialized
/// defaults. These dotted paths are the stable identities used by clients.
fn parameter_schema() -> Vec<Value> {
    fn kind(value: &Value, path: &str) -> &'static str {
        match value {
            Value::Object(_) => "object",
            Value::Array(items) if items.iter().all(Value::is_number) => "number_array",
            Value::Array(_) => "array",
            Value::String(_) => "string",
            Value::Number(_) => "number",
            Value::Bool(_) => "boolean",
            Value::Null => match path {
                // These Option fields use null as their unset value, then
                // accept a number (or three numeric lanes for grain presets).
                "film_render.development_time"
                | "film_render.dir_couplers.gamma_interlayer_b_to_rg"
                | "film_render.dir_couplers.gamma_interlayer_g_to_rb"
                | "film_render.dir_couplers.gamma_interlayer_r_to_gb"
                | "film_render.dir_couplers.gamma_samelayer_rgb"
                | "film_render.halation.halation_first_sigma_um"
                | "film_render.halation.halation_strength"
                | "io.photo_long_side_px"
                | "print_render.development_time" => "number_or_null",
                // `io.render_look` is an optional enum: null preserves the
                // legacy sidecar behavior; clients may set a named look.
                "io.render_look" => "string_or_null",
                "io.blender_agx_look" => "string",
                "film_render.grain.density_min"
                | "film_render.grain.particle_scale_sublayers"
                | "film_render.grain.rms_granularity"
                | "film_render.grain.uniformity" => "number_array_or_null",
                _ => "null",
            },
        }
    }

    fn walk(value: &Value, path: &str, out: &mut Vec<Value>) {
        if !path.is_empty() {
            out.push(json!({ "path": path, "kind": kind(value, path) }));
        }
        match value {
            Value::Object(fields) => {
                for (key, child) in fields {
                    let child_path = if path.is_empty() {
                        key.clone()
                    } else {
                        format!("{path}.{key}")
                    };
                    walk(child, &child_path, out);
                }
            }
            Value::Array(items) => {
                for (index, child) in items.iter().enumerate() {
                    walk(child, &format!("{path}.{index}"), out);
                }
            }
            _ => {}
        }
    }

    let defaults =
        serde_json::to_value(RuntimeParams::default()).expect("RuntimeParams serializes");
    let mut paths = Vec::new();
    walk(&defaults, "", &mut paths);
    paths
}

/// The catalog of `stocks` (profile names under `data/profiles`), sorted by
/// display name.
pub fn catalog(
    data: &Path,
    stocks: impl IntoIterator<Item = String>,
) -> Result<Value, profile::ProfileError> {
    let filters: Vec<_> = crate::color_filters::APP_ORDER
        .iter()
        .map(|key| {
            let spec = crate::color_filters::COLOR_FILTER_LIBRARY
                .iter()
                .find(|spec| spec.key == *key)
                .expect("APP_ORDER names library keys");
            let curve = crate::color_filters::transmittance(data, key)
                .map_err(profile::ProfileError::Validation)?
                .expect("a library key has a curve");
            Ok((spec, curve))
        })
        .collect::<Result<_, profile::ProfileError>>()?;
    let mut profiles = Vec::new();
    for stock in stocks {
        let p = profile::load_profile_by_name(data, &stock)?;
        // The stock's grain preset, resolved: the apps show it while the
        // edit leaves a value unset (null).
        let grain = crate::grain::grain_settings(&p, &Default::default());
        // Likewise the DIR gammas and halation baseline the stock's presets
        // give an edit that leaves them unset.
        let mut resolved = RuntimeParams::default();
        crate::pipeline::apply_film_specific_params(&p, &mut resolved);
        let dir = &resolved.film_render.dir_couplers;
        let halation = &resolved.film_render.halation;
        // How many stops each filter takes on a B&W camera film, for the
        // Color Filter hint. Colour films get none: the filters are for B&W.
        // A film the glass leaves blind (a blue-sensitive stock behind red)
        // has no factor for it rather than no catalog.
        let is_camera_film = !(p.info.support == "paper" || p.info.stage == "printing");
        let mut stops = serde_json::Map::new();
        if p.is_bw() && is_camera_film {
            for (spec, curve) in &filters {
                if let Ok(value) = crate::color_filters::factor_stops(&p, curve) {
                    stops.insert(spec.key.into(), json!((value * 10.0).round() / 10.0));
                }
            }
        }
        profiles.push(json!({
            "color_filter_stops": stops,
            "id": stock, "name": p.info.name.as_ref().unwrap_or(&stock),
            "paper": p.info.support == "paper" || p.info.stage == "printing",
            // A motion-picture print film (film printed onto, as Kodak 2383 and
            // the Eterna-CP prints), for the pickers' Motion Picture Print group.
            "cine_print": p.info.support == "film" && p.info.stage == "printing",
            "positive": p.is_positive(), "bw": p.is_bw(),
            "target_print": p.info.target_print, "development_times": p.data.development_time,
            // Where the profile comes from, for Settings' Fotufilm films choice.
            "fotufilm": p.metadata.version.starts_with("fotufilm-port"),
            "manufacturer_data": p.metadata.manufacturer_data,
            // Prepared by Negs itself from datasheets (tools/film_profiles), for
            // Settings' Show Negs-built films, off by default.
            "negs_built": p.metadata.version.starts_with("negs-"),
            "grain": {
                "rms_granularity": grain.rms_granularity, "density_min": grain.density_min,
                "uniformity": grain.uniformity, "particle_scale_sublayers": grain.particle_scale_sublayers,
            },
            "dir_couplers": {
                "gamma_samelayer_rgb": dir.gamma_samelayer(), "gamma_interlayer_r_to_gb": dir.gamma_r_to_gb(),
                "gamma_interlayer_g_to_rb": dir.gamma_g_to_rb(), "gamma_interlayer_b_to_rg": dir.gamma_b_to_rg(),
            },
            "halation": {
                "halation_strength": halation.strength(), "halation_first_sigma_um": halation.first_sigma_um(),
            },
        }));
    }
    let mut color_filters = Vec::new();
    for (spec, curve) in &filters {
        let [r, g, b] = crate::color_filters::glass_srgb(curve);
        color_filters.push(json!({"key": spec.key, "name": spec.colour, "glass": spec.glass, "colour": format!("#{r:02x}{g:02x}{b:02x}")}));
    }
    profiles.sort_by_key(|p| p["name"].as_str().unwrap_or_default().to_lowercase());
    Ok(
        json!({"profiles": profiles, "color_filters": color_filters, "defaults": RuntimeParams::default(), "nullable_paths": RuntimeParams::nullable_paths(), "parameter_schema": parameter_schema()}),
    )
}

#[cfg(test)]
mod tests {
    use super::parameter_schema;
    use serde_json::Value;

    #[test]
    fn runtime_parameter_schema_contains_stable_typed_paths() {
        let schema = parameter_schema();
        fn entry<'a>(schema: &'a [Value], path: &str) -> &'a Value {
            schema.iter().find(|entry| entry["path"] == path).unwrap()
        }
        assert_eq!(entry(&schema, "prep.exposure_ev")["kind"], "number");
        assert_eq!(entry(&schema, "io.render_look")["kind"], "string_or_null");
        assert_eq!(
            entry(&schema, "post.skin_subject_mask_png_base64")["kind"],
            "string"
        );
        assert_eq!(
            entry(&schema, "scanner.unsharp_mask")["kind"],
            "number_array"
        );
        assert_eq!(entry(&schema, "scanner.unsharp_mask.1")["kind"], "number");
        assert_eq!(
            entry(&schema, "film_render.grain.rms_granularity")["kind"],
            "number_array_or_null"
        );
        assert!(schema.iter().all(|entry| entry["path"].as_str().is_some()));
        assert!(!schema.iter().any(|entry| entry["path"] == "future.invalid"));
    }
}
