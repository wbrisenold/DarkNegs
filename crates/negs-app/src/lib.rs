//! Pure-Rust shared application core for Negs.
//!
//! Contains all UI-toolkit-agnostic domain rules, state, inspector view model,
//! engine client, preview/thumbnail pipeline, theme tokens, color/ICC math,
//! and the `Model` orchestrator behind minimal `platform` and `host`
//! boundaries.

pub mod auto_straighten;
pub mod batch;
pub mod border;
pub mod brightness;
pub mod compare;
pub mod crop;
pub mod cull;
pub mod defaults;
/// Timing harness for the cull analyser: tests only, absent from the app.
#[cfg(test)]
pub mod cull_timing;
pub mod edited_store;
pub mod edits;
pub mod engine;
pub mod erase_export;
pub mod exact_fit;
pub mod export_flow;
pub mod film_cache_release;
pub mod help;
pub mod histogram;
pub mod host;
pub mod icc;
pub mod inspector_view;
pub mod json;
pub mod library_layout;
/// The Library's Statistics page numbers (`LibraryStats.swift`).
pub mod library_stats;
pub mod lightroom;
pub mod masks;
pub mod match_cache;
pub mod model;
pub mod negative;
/// The photograph's diagnostic overlays (`ImageScopes`).
pub mod overlay;
pub mod photo_facts;
pub mod picture;
pub mod platform;
pub mod presets;
pub mod previews;
pub mod rendered_preview;
pub mod reset;
pub mod retouch_engine;
pub mod session;
pub mod social;
pub mod sheet_rules;
pub mod sky;
pub mod state;
pub mod theme;
pub mod white_balance;
pub mod thumb_compose;
pub mod thumbnail;
pub mod tone_graph;
pub mod trace;
pub mod tray_rules;
