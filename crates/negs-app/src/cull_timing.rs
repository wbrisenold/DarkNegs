//! Cull timing, run by hand: frames per second, mean ms per frame and
//! resident memory, once with a worker's kept buffer and once with a fresh one
//! per frame, so the reuse shows in one output.
//!
//!   cargo test --manifest-path crates/negs-app/Cargo.toml -- cull_timing --ignored --nocapture
//!
//! A number without host, profile and frame size says nothing; the test prints
//! all three. `#[cfg(test)]` in `lib.rs`: the app carries none of this.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::cull::{Scratch, analyze_frame_with};

/// Frames the run writes and measures.
const FRAMES: usize = 12;
/// Frame size the JPEGs carry; the analysis still resizes to 1024 px.
const WIDTH: u32 = 1600;
const HEIGHT: u32 = 1200;

/// One run's numbers. `peak_kb` is the process high-water mark, which never
/// falls, so the second run's peak covers the first.
#[derive(Clone, Debug)]
pub struct Timing {
    pub frames: usize,
    pub elapsed: Duration,
    pub resident_kb: Option<u64>,
    pub peak_kb: Option<u64>,
}

impl Timing {
    pub fn per_second(&self) -> f64 {
        if self.elapsed.is_zero() {
            return 0.0;
        }
        self.frames as f64 / self.elapsed.as_secs_f64()
    }

    pub fn mean_ms(&self) -> f64 {
        if self.frames == 0 {
            return 0.0;
        }
        self.elapsed.as_secs_f64() * 1000.0 / self.frames as f64
    }

    /// One line: frames, rate, mean, resident and peak memory.
    pub fn line(&self) -> String {
        let memory = |value: Option<u64>| value.map_or_else(|| "n/a".to_string(), |kb| format!("{:.1} MB", kb as f64 / 1024.0));
        format!(
            "{} frames, {:.2} frames/s, {:.1} ms/frame, resident {}, peak {}",
            self.frames,
            self.per_second(),
            self.mean_ms(),
            memory(self.resident_kb),
            memory(self.peak_kb),
        )
    }
}

/// Times one worker over `paths`, its buffer kept between frames.
pub fn time_kept(paths: &[PathBuf]) -> Timing {
    let mut scratch = Scratch::default();
    let started = Instant::now();
    let frames = measure(paths, |path| analyze_frame_with(path, &mut scratch));
    Timing { frames, elapsed: started.elapsed(), resident_kb: resident_kb(), peak_kb: peak_kb() }
}

/// Times one frame per worker: a fresh buffer each time, as before the reuse.
pub fn time_fresh(paths: &[PathBuf]) -> Timing {
    let started = Instant::now();
    let frames = measure(paths, |path| analyze_frame_with(path, &mut Scratch::default()));
    Timing { frames, elapsed: started.elapsed(), resident_kb: resident_kb(), peak_kb: peak_kb() }
}

fn measure(paths: &[PathBuf], mut frame: impl FnMut(&Path) -> Result<negs_library::cull::Analysis, String>) -> usize {
    paths.iter().filter(|path| frame(path).is_ok()).count()
}

/// Writes `frames` sharp checkerboard JPEGs into `folder`: distinct dHashes,
/// same Laplacian, so the run measures decode and maths, not content.
pub fn write_frames(folder: &Path, frames: usize) -> Vec<PathBuf> {
    std::fs::create_dir_all(folder).expect("timing folder");
    (0..frames)
        .map(|index| {
            let path = folder.join(format!("frame-{index:04}.jpg"));
            let mut image = image::RgbImage::new(WIDTH, HEIGHT);
            for y in 0..HEIGHT {
                for x in 0..WIDTH {
                    let lit = ((x / 8) ^ (y / 8) ^ index as u32) & 1 == 0;
                    image.put_pixel(x, y, image::Rgb([if lit { 200 } else { 55 }; 3]));
                }
            }
            image.save(&path).expect("frame");
            path
        })
        .collect()
}

/// `VmHWM`: the process's largest resident set so far, or `None` off Linux.
fn peak_kb() -> Option<u64> {
    status_kb("VmHWM:")
}

/// `VmRSS`: what the process holds now.
fn resident_kb() -> Option<u64> {
    status_kb("VmRSS:")
}

/// A `/proc/self/status` field in kB; `None` when the field or the file is
/// missing.
fn status_kb(field: &str) -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = status.lines().find(|line| line.starts_with(field))?;
    line.split_whitespace().nth(1)?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Writes frames, then times the run with and without the kept buffer.
    /// Prints host, profile, frame size and both lines; asserts nothing about
    /// speed, only that every frame measured.
    #[test]
    #[ignore = "timing, run by hand"]
    fn cull_frames_per_second() {
        let folder = std::env::temp_dir().join(format!("negs-cull-timing-{}", std::process::id()));
        let paths = write_frames(&folder, FRAMES);
        // Warm the decoder on one frame, so neither run pays first-read cost
        // the other avoids.
        let _ = analyze_frame_with(&paths[0], &mut Scratch::default());
        let kept = time_kept(&paths);
        let fresh = time_fresh(&paths);
        let profile = if cfg!(debug_assertions) { "debug" } else { "release" };
        println!("cull timing: host {}-{} profile {profile} frames {WIDTH}x{HEIGHT}", std::env::consts::OS, std::env::consts::ARCH);
        println!("kept buffer:  {}", kept.line());
        println!("fresh buffer: {}", fresh.line());
        assert_eq!(kept.frames, FRAMES);
        assert_eq!(fresh.frames, FRAMES);
        std::fs::remove_dir_all(&folder).expect("cleanup");
    }
}
