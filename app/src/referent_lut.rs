//! Referent's viewing LUT is third-party: it is never shipped with Negs.
//! OUTPUT hides the look when the file is absent, and names the file where
//! the look was chosen.
//!
//! Lookup mirrors `crates/spektrafilm-core/src/referent.rs`; keep them in step.

use std::path::{Path, PathBuf};

/// The original Referent LogC3 / AWG3 viewing LUT.
pub const FILE: &str = "Referent_LogC3_to_Rec709.cube";

/// Where Resolve installs Luma Production's Referent viewing LUTs on macOS.
const RESOLVE_DIR: &str = "/Library/Application Support/Blackmagic Design/DaVinci Resolve/LUT/Luma Production LUTs/Viewing and Output/Referent";

/// The installed LUT, if the user has one.
fn path() -> Option<PathBuf> {
    if let Some(explicit) = std::env::var_os("NEGS_REFERENT_LUT") {
        let explicit = PathBuf::from(explicit);
        if explicit.is_file() {
            return Some(explicit);
        }
    }
    let bundled = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().and_then(Path::parent).map(Path::to_path_buf));
    if let Some(contents) = bundled {
        let candidate = contents.join("Resources/LUTs").join(FILE);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    let candidate = Path::new(RESOLVE_DIR).join(FILE);
    candidate.is_file().then_some(candidate)
}

/// Why the Referent look cannot run here, for the OUTPUT rail.
pub fn missing_note() -> Option<String> {
    path().is_none().then(|| {
        format!("Referent LUT missing: {FILE}. Set NEGS_REFERENT_LUT or install it in Resolve's LUT folder.")
    })
}
