//! Scope rasters for Negs's Develop panel.
//!
//! Input: one encoded, display-gamma RGB preview frame. Output: a normalised
//! four-channel [`Histogram`] and four [`Planes`]. Each plane is exactly
//! [`SCOPE_W`]×[`SCOPE_H`] RGBA8, row-major, top row first, straight
//! (non-premultiplied) alpha:
//!
//! * [`Planes::rgb`] — three channels over one another, each at its own density
//!   in its own RGB component, alpha at the densest channel.
//! * [`Planes::luma`] — same trace as white.
//! * [`Planes::parade`] — three 82-column panels, red / green / blue, with
//!   five-column transparent gutters between them.
//! * [`Planes::vector`] — Cb/Cr wheel with burnt-in graticule: centre axes,
//!   rings at 64 and 127 pixels, skin-tone line.
//!
//! ```no_run
//! use negs_scopes::{histogram, planes, Frame, Mode};
//!
//! # fn run() -> Option<()> {
//! let rgba = vec![0u8; 1024 * 768 * 4];
//! let frame = Frame::new(&rgba, 1024, 768)?;
//! let histogram = histogram(&frame);
//! let planes = planes(&frame);
//! let shown = planes.plane(Mode::Vector)?;
//! # let _ = (histogram, shown);
//! # Some(())
//! # }
//! ```
//!
//! # Contract
//!
//! * Input is **encoded** display RGB (sRGB 8-bit), RGBA row-major with an
//!   explicit byte stride, so a padded GPU read-back is read in place.
//! * Empty frames are not an error: every histogram bin is `0.0`, every plane
//!   fully transparent.
//! * Alpha is monotone in a cell's sample count, `0` for empty, `255` in the
//!   densest cell of each plane.
//! * Zero-size or too-short buffer is rejected by [`Frame::new`], never read out
//!   of bounds.
//!
//! # Provenance
//!
//! Look is a behavioural port of `RapidRAW`'s analytics panel. No `RapidRAW` source
//! copied or translated; see `NOTICE`.

#![forbid(unsafe_code)]

mod color;
mod frame;
mod histogram;
mod num;
mod plane;

pub use frame::Frame;
pub use histogram::{Histogram, histogram};
pub use plane::{Mode, PLANE_BYTES, Planes, SCOPE_H, SCOPE_W, planes};
