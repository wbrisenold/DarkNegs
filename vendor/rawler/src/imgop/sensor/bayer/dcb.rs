// SPDX-License-Identifier: LGPL-2.1
// Copyright 2025 Daniel Vogelbacher <daniel@chaospixel.com>
//
// DCB (Directional Color Block) demosaic, ported from LibRaw's
// `dcb_demosaic.cpp`.
//
//    Copyright (C) 2010,  Jacek Gozdz (cuniek@kft.umcs.lublin.pl)
//
//    This code is licensed under a (3-clause) BSD license as follows :
//
//    Redistribution and use in source and binary forms, with or without
//    modification, are permitted provided that the following conditions are
//    met:
//
//    * Redistributions of source code must retain the above copyright
//      notice, this list of conditions and the following disclaimer.
//    * Redistributions in binary form must reproduce the above copyright
//      notice, this list of conditions and the following disclaimer in the
//      documentation and/or other materials provided with the distribution.
//    * Neither the name of the author nor the names of its contributors may
//      be used to endorse or promote products derived from this software
//      without specific prior written permission.
//
//    THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS
//    IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED
//    TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A
//    PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
//    OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
//    SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
//    LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
//    DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
//    THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
//    (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
//    OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
//
// The original works on 16-bit samples (0..=65535); this port keeps the same
// arithmetic on rawler's f32 samples, where `apply_scaling` puts the white
// level at 1.0. `CLIP` is therefore a clamp to 0..=1, the `> 1` sample test in
// `dcb_refinement` is `> 0`, and the truncating averages in `dcb_pp` are plain
// averages (truncating an f32 in 0..1 would floor everything to 0).

use web_time::Instant;

use crate::{
  cfa::{CFA, CFA_COLOR_G, PlaneColor},
  imgop::{Rect, sensor::Demosaic},
  pixarray::{Color2D, PixF32},
};

use super::ppg::PPGDemosaic;

/// Below this size the stage margins do not fit; such images get PPG.
const MIN_SIZE: usize = 16;

/// Width of the bilinear border LibRaw interpolates before DCB runs.
const BORDER: usize = 6;

#[inline(always)]
fn clip(v: f32) -> f32 {
  v.clamp(0.0, 1.0)
}

#[inline(always)]
fn ulim(v: f32, hi: f32, lo: f32) -> f32 {
  v.clamp(lo, hi)
}

fn spread(a: f32, b: f32, c: f32, d: f32) -> f32 {
  a.max(b).max(c).max(d) - a.min(b).min(c).min(d)
}

/// `FC(row, col) & 1` in LibRaw: 1 where the pixel is green.
#[inline(always)]
fn green_start(cfa: &CFA, row: usize, col: usize) -> usize {
  (cfa.color_at(row, col) == CFA_COLOR_G) as usize
}

/// LibRaw's `image`: three colour channels plus channel 3, the interpolation
/// direction map (0 = horizontal, 1 = vertical).
struct Img {
  w: usize,
  h: usize,
  px: Vec<[f32; 4]>,
}

impl Img {
  fn new(w: usize, h: usize) -> Self {
    Self {
      w,
      h,
      px: vec![[0.0; 4]; w * h],
    }
  }
}

type Aux = [[f32; 3]];

fn aux(w: usize, h: usize) -> Vec<[f32; 3]> {
  vec![[0.0; 3]; w * h]
}

/// LibRaw's `border_interpolate`: fill the missing channels of the outer
/// `border` rows and columns from the same-colour samples in a 3x3 window.
fn border_interpolate(img: &mut Img, cfa: &CFA, border: usize) {
  let (w, h) = (img.w, img.h);
  for row in 0..h {
    for col in 0..w {
      if row >= border && row < h - border && col >= border && col < w - border {
        continue;
      }
      let mut sum = [(0.0f32, 0usize); 3];
      for y in row.saturating_sub(1)..=(row + 1).min(h - 1) {
        for x in col.saturating_sub(1)..=(col + 1).min(w - 1) {
          let f = cfa.color_at(y, x);
          sum[f].0 += img.px[y * w + x][f];
          sum[f].1 += 1;
        }
      }
      let here = cfa.color_at(row, col);
      for (c, (total, count)) in sum.iter().enumerate() {
        if c != here && *count > 0 {
          img.px[row * w + col][c] = total / *count as f32;
        }
      }
    }
  }
}

/// Interpolate green vertically into `out` (LibRaw's `dcb_ver`).
fn dcb_ver(img: &Img, out: &mut Aux, cfa: &CFA) {
  let (w, h) = (img.w, img.h);
  for row in 2..h - 2 {
    let mut col = 2 + green_start(cfa, row, 2);
    while col < w - 2 {
      let i = row * w + col;
      out[i][1] = clip((img.px[i + w][1] + img.px[i - w][1]) / 2.0);
      col += 2;
    }
  }
}

/// Interpolate green horizontally into `out` (LibRaw's `dcb_hor`).
fn dcb_hor(img: &Img, out: &mut Aux, cfa: &CFA) {
  let (w, h) = (img.w, img.h);
  for row in 2..h - 2 {
    let mut col = 2 + green_start(cfa, row, 2);
    while col < w - 2 {
      let i = row * w + col;
      out[i][1] = clip((img.px[i + 1][1] + img.px[i - 1][1]) / 2.0);
      col += 2;
    }
  }
}

/// Fill the missing colour at red and blue sites (LibRaw's `dcb_color`).
fn dcb_color(img: &mut Img, cfa: &CFA) {
  let (w, h, u) = (img.w, img.h, img.w);

  for row in 1..h - 1 {
    let mut col = 1 + green_start(cfa, row, 1);
    while col < w - 1 {
      let i = row * w + col;
      let c = 2 - cfa.color_at(row, col);
      let g = img.px[i][1];
      img.px[i][c] = clip(
        (4.0 * g
          - img.px[i + u + 1][1]
          - img.px[i + u - 1][1]
          - img.px[i - u + 1][1]
          - img.px[i - u - 1][1]
          + img.px[i + u + 1][c]
          + img.px[i + u - 1][c]
          + img.px[i - u + 1][c]
          + img.px[i - u - 1][c])
          / 4.0,
      );
      col += 2;
    }
  }

  for row in 1..h - 1 {
    let mut col = 1 + green_start(cfa, row, 2);
    while col < w - 1 {
      let i = row * w + col;
      let c = cfa.color_at(row, col + 1);
      let d = 2 - c;
      let g = img.px[i][1];
      img.px[i][c] = clip(
        (2.0 * g - img.px[i + 1][1] - img.px[i - 1][1] + img.px[i + 1][c] + img.px[i - 1][c]) / 2.0,
      );
      img.px[i][d] = clip(
        (2.0 * g - img.px[i + u][1] - img.px[i - u][1] + img.px[i + u][d] + img.px[i - u][d]) / 2.0,
      );
      col += 2;
    }
  }
}

/// Horizontal red/blue into `out` (LibRaw's `dcb_color2`).
fn dcb_color2(img: &Img, out: &mut Aux, cfa: &CFA) {
  let (w, h, u) = (img.w, img.h, img.w);

  for row in 1..h - 1 {
    let mut col = 1 + green_start(cfa, row, 1);
    while col < w - 1 {
      let i = row * w + col;
      let c = 2 - cfa.color_at(row, col);
      out[i][c] = clip(
        (4.0 * out[i][1]
          - out[i + u + 1][1]
          - out[i + u - 1][1]
          - out[i - u + 1][1]
          - out[i - u - 1][1]
          + img.px[i + u + 1][c]
          + img.px[i + u - 1][c]
          + img.px[i - u + 1][c]
          + img.px[i - u - 1][c])
          / 4.0,
      );
      col += 2;
    }
  }

  for row in 1..h - 1 {
    let mut col = 1 + green_start(cfa, row, 2);
    while col < w - 1 {
      let i = row * w + col;
      let c = cfa.color_at(row, col + 1);
      let d = 2 - c;
      out[i][c] = clip((img.px[i + 1][c] + img.px[i - 1][c]) / 2.0);
      out[i][d] = clip(
        (2.0 * out[i][1] - out[i + u][1] - out[i - u][1] + img.px[i + u][d] + img.px[i - u][d]) / 2.0,
      );
      col += 2;
    }
  }
}

/// Vertical red/blue into `out` (LibRaw's `dcb_color3`).
fn dcb_color3(img: &Img, out: &mut Aux, cfa: &CFA) {
  let (w, h, u) = (img.w, img.h, img.w);

  for row in 1..h - 1 {
    let mut col = 1 + green_start(cfa, row, 1);
    while col < w - 1 {
      let i = row * w + col;
      let c = 2 - cfa.color_at(row, col);
      out[i][c] = clip(
        (4.0 * out[i][1]
          - out[i + u + 1][1]
          - out[i + u - 1][1]
          - out[i - u + 1][1]
          - out[i - u - 1][1]
          + img.px[i + u + 1][c]
          + img.px[i + u - 1][c]
          + img.px[i - u + 1][c]
          + img.px[i - u - 1][c])
          / 4.0,
      );
      col += 2;
    }
  }

  for row in 1..h - 1 {
    let mut col = 1 + green_start(cfa, row, 2);
    while col < w - 1 {
      let i = row * w + col;
      let c = cfa.color_at(row, col + 1);
      let d = 2 - c;
      out[i][c] = clip(
        (2.0 * out[i][1] - out[i + 1][1] - out[i - 1][1] + img.px[i + 1][c] + img.px[i - 1][c]) / 2.0,
      );
      out[i][d] = clip((img.px[i + u][d] + img.px[i - u][d]) / 2.0);
      col += 2;
    }
  }
}

/// Pick the horizontal or vertical green by local contrast (LibRaw's
/// `dcb_decide`).
fn dcb_decide(img: &mut Img, horiz: &Aux, vert: &Aux, cfa: &CFA) {
  let (w, h, u, v) = (img.w, img.h, img.w, 2 * img.w);

  for row in 2..h - 2 {
    let mut col = 2 + green_start(cfa, row, 2);
    while col < w - 2 {
      let i = row * w + col;
      let c = cfa.color_at(row, col);
      let d = 2 - c;

      let current = spread(img.px[i + v][c], img.px[i - v][c], img.px[i - 2][c], img.px[i + 2][c])
        + spread(
          img.px[i + 1 + u][d],
          img.px[i + 1 - u][d],
          img.px[i - 1 + u][d],
          img.px[i - 1 - u][d],
        );
      let current2 = spread(horiz[i + v][d], horiz[i - v][d], horiz[i - 2][d], horiz[i + 2][d])
        + spread(
          horiz[i + 1 + u][c],
          horiz[i + 1 - u][c],
          horiz[i - 1 + u][c],
          horiz[i - 1 - u][c],
        );
      let current3 = spread(vert[i + v][d], vert[i - v][d], vert[i - 2][d], vert[i + 2][d])
        + spread(
          vert[i + 1 + u][c],
          vert[i + 1 - u][c],
          vert[i - 1 + u][c],
          vert[i - 1 - u][c],
        );

      img.px[i][1] = if (current - current2).abs() < (current - current3).abs() {
        horiz[i][1]
      } else {
        vert[i][1]
      };
      col += 2;
    }
  }
}

/// Copy red and blue into `out` (LibRaw's `dcb_copy_to_buffer`).
fn dcb_copy_to_buffer(img: &Img, out: &mut Aux) {
  for (o, p) in out.iter_mut().zip(img.px.iter()) {
    o[0] = p[0];
    o[2] = p[2];
  }
}

/// Restore red and blue from `src` (LibRaw's `dcb_restore_from_buffer`).
fn dcb_restore_from_buffer(img: &mut Img, src: &Aux) {
  for (p, s) in img.px.iter_mut().zip(src.iter()) {
    p[0] = s[0];
    p[2] = s[2];
  }
}

/// Smooth red and blue with the local green contrast (LibRaw's `dcb_pp`).
fn dcb_pp(img: &mut Img) {
  let (w, h, u) = (img.w, img.h, img.w);
  for row in 2..h - 2 {
    for col in 2..w - 2 {
      let i = row * w + col;
      let neighbours = [i - 1, i + 1, i - u, i + u, i - u - 1, i + u + 1, i - u + 1, i + u - 1];
      let mut r1 = 0.0;
      let mut g1 = 0.0;
      let mut b1 = 0.0;
      for n in neighbours {
        r1 += img.px[n][0];
        g1 += img.px[n][1];
        b1 += img.px[n][2];
      }
      let (r1, g1, b1) = (r1 / 8.0, g1 / 8.0, b1 / 8.0);
      let g = img.px[i][1];
      img.px[i][0] = clip(r1 + (g - g1));
      img.px[i][2] = clip(b1 + (g - g1));
    }
  }
}

/// Green blurring correction (LibRaw's `dcb_nyquist`).
fn dcb_nyquist(img: &mut Img, cfa: &CFA) {
  let (w, h, v) = (img.w, img.h, 2 * img.w);
  for row in 2..h - 2 {
    let mut col = 2 + green_start(cfa, row, 2);
    while col < w - 2 {
      let i = row * w + col;
      let c = cfa.color_at(row, col);
      img.px[i][1] = clip(
        (img.px[i + v][1] + img.px[i - v][1] + img.px[i - 2][1] + img.px[i + 2][1]) / 4.0 + img.px[i][c]
          - (img.px[i + v][c] + img.px[i - v][c] + img.px[i - 2][c] + img.px[i + 2][c]) / 4.0,
      );
      col += 2;
    }
  }
}

/// Missing colours by high-quality chroma interpolation (LibRaw's
/// `dcb_color_full`, by Luis Sanz Rodríguez).
fn dcb_color_full(img: &mut Img, cfa: &CFA) {
  let (w, h, u, w3) = (img.w, img.h, img.w, 3 * img.w);
  let mut chroma = vec![[0.0f32; 2]; w * h];

  for row in 1..h - 1 {
    let mut col = 1 + green_start(cfa, row, 1);
    while col < w - 1 {
      let i = row * w + col;
      let c = cfa.color_at(row, col);
      chroma[i][c / 2] = img.px[i][c] - img.px[i][1];
      col += 2;
    }
  }

  for row in 3..h - 3 {
    let mut col = 3 + green_start(cfa, row, 1);
    while col < w - 3 {
      let i = row * w + col;
      let c = 1 - cfa.color_at(row, col) / 2;
      let mut f = [0.0f32; 4];
      let mut g = [0.0f32; 4];
      f[0] = 1.0
        / (1.0
          + (chroma[i - u - 1][c] - chroma[i + u + 1][c]).abs()
          + (chroma[i - u - 1][c] - chroma[i - w3 - 3][c]).abs()
          + (chroma[i + u + 1][c] - chroma[i - w3 - 3][c]).abs());
      f[1] = 1.0
        / (1.0
          + (chroma[i - u + 1][c] - chroma[i + u - 1][c]).abs()
          + (chroma[i - u + 1][c] - chroma[i - w3 + 3][c]).abs()
          + (chroma[i + u - 1][c] - chroma[i - w3 + 3][c]).abs());
      f[2] = 1.0
        / (1.0
          + (chroma[i + u - 1][c] - chroma[i - u + 1][c]).abs()
          + (chroma[i + u - 1][c] - chroma[i + w3 + 3][c]).abs()
          + (chroma[i - u + 1][c] - chroma[i + w3 - 3][c]).abs());
      f[3] = 1.0
        / (1.0
          + (chroma[i + u + 1][c] - chroma[i - u - 1][c]).abs()
          + (chroma[i + u + 1][c] - chroma[i + w3 - 3][c]).abs()
          + (chroma[i - u - 1][c] - chroma[i + w3 + 3][c]).abs());
      g[0] = 1.325 * chroma[i - u - 1][c] - 0.175 * chroma[i - w3 - 3][c] - 0.075 * chroma[i - w3 - 1][c] - 0.075 * chroma[i - u - 3][c];
      g[1] = 1.325 * chroma[i - u + 1][c] - 0.175 * chroma[i - w3 + 3][c] - 0.075 * chroma[i - w3 + 1][c] - 0.075 * chroma[i - u + 3][c];
      g[2] = 1.325 * chroma[i + u - 1][c] - 0.175 * chroma[i + w3 - 3][c] - 0.075 * chroma[i + w3 - 1][c] - 0.075 * chroma[i + u - 3][c];
      g[3] = 1.325 * chroma[i + u + 1][c] - 0.175 * chroma[i + w3 + 3][c] - 0.075 * chroma[i + w3 + 1][c] - 0.075 * chroma[i + u + 3][c];
      chroma[i][c] = (f[0] * g[0] + f[1] * g[1] + f[2] * g[2] + f[3] * g[3]) / (f[0] + f[1] + f[2] + f[3]);
      col += 2;
    }
  }

  for row in 3..h - 3 {
    let mut col = 3 + green_start(cfa, row, 2);
    while col < w - 3 {
      let i = row * w + col;
      let mut c = cfa.color_at(row, col + 1) / 2;
      for _ in 0..2 {
        let mut f = [0.0f32; 4];
        let mut g = [0.0f32; 4];
        f[0] = 1.0
          / (1.0
            + (chroma[i - u][c] - chroma[i + u][c]).abs()
            + (chroma[i - u][c] - chroma[i - w3][c]).abs()
            + (chroma[i + u][c] - chroma[i - w3][c]).abs());
        f[1] = 1.0
          / (1.0
            + (chroma[i + 1][c] - chroma[i - 1][c]).abs()
            + (chroma[i + 1][c] - chroma[i + 3][c]).abs()
            + (chroma[i - 1][c] - chroma[i + 3][c]).abs());
        f[2] = 1.0
          / (1.0
            + (chroma[i - 1][c] - chroma[i + 1][c]).abs()
            + (chroma[i - 1][c] - chroma[i - 3][c]).abs()
            + (chroma[i + 1][c] - chroma[i - 3][c]).abs());
        f[3] = 1.0
          / (1.0
            + (chroma[i + u][c] - chroma[i - u][c]).abs()
            + (chroma[i + u][c] - chroma[i + w3][c]).abs()
            + (chroma[i - u][c] - chroma[i + w3][c]).abs());
        g[0] = 0.875 * chroma[i - u][c] + 0.125 * chroma[i - w3][c];
        g[1] = 0.875 * chroma[i + 1][c] + 0.125 * chroma[i + 3][c];
        g[2] = 0.875 * chroma[i - 1][c] + 0.125 * chroma[i - 3][c];
        g[3] = 0.875 * chroma[i + u][c] + 0.125 * chroma[i + w3][c];
        chroma[i][c] = (f[0] * g[0] + f[1] * g[1] + f[2] * g[2] + f[3] * g[3]) / (f[0] + f[1] + f[2] + f[3]);
        c = 1 - c;
      }
      col += 2;
    }
  }

  for row in 6..h - 6 {
    for col in 6..w - 6 {
      let i = row * w + col;
      img.px[i][0] = clip(chroma[i][0] + img.px[i][1]);
      img.px[i][2] = clip(chroma[i][1] + img.px[i][1]);

      let ring = |ch: usize, px: &[[f32; 4]]| -> (f32, f32) {
        let n = [
          i + 1 + u,
          i + 1 - u,
          i - 1 + u,
          i - 1 - u,
          i - 1,
          i + 1,
          i - u,
          i + u,
        ];
        let lo = n.iter().map(|&k| px[k][ch]).fold(f32::INFINITY, f32::min);
        let hi = n.iter().map(|&k| px[k][ch]).fold(f32::NEG_INFINITY, f32::max);
        (lo, hi)
      };
      let (lo, hi) = ring(0, &img.px);
      img.px[i][0] = ulim(img.px[i][0], hi, lo);
      let (lo, hi) = ring(2, &img.px);
      img.px[i][2] = ulim(img.px[i][2], hi, lo);
    }
  }
}

/// Mark the interpolation direction per pixel into channel 3 (LibRaw's
/// `dcb_map`).
fn dcb_map(img: &mut Img) {
  let (w, h, u) = (img.w, img.h, img.w);
  for row in 1..h - 1 {
    for col in 1..w - 1 {
      let i = row * w + col;
      let g = img.px[i][1];
      let h_pair = img.px[i - 1][1] + img.px[i + 1][1];
      let v_pair = img.px[i - u][1] + img.px[i + u][1];
      let vertical = if g > (h_pair + v_pair) / 4.0 {
        (img.px[i - 1][1].min(img.px[i + 1][1]) + h_pair)
          < (img.px[i - u][1].min(img.px[i + u][1]) + v_pair)
      } else {
        (img.px[i - 1][1].max(img.px[i + 1][1]) + h_pair)
          > (img.px[i - u][1].max(img.px[i + u][1]) + v_pair)
      };
      img.px[i][3] = if vertical { 1.0 } else { 0.0 };
    }
  }
}

/// Correct the interpolated greens with the direction map (LibRaw's
/// `dcb_correction`).
fn dcb_correction(img: &mut Img, cfa: &CFA) {
  let (w, h, u, v) = (img.w, img.h, img.w, 2 * img.w);
  for row in 2..h - 2 {
    let mut col = 2 + green_start(cfa, row, 2);
    while col < w - 2 {
      let i = row * w + col;
      let current = 4.0 * img.px[i][3]
        + 2.0 * (img.px[i + u][3] + img.px[i - u][3] + img.px[i + 1][3] + img.px[i - 1][3])
        + img.px[i + v][3]
        + img.px[i - v][3]
        + img.px[i + 2][3]
        + img.px[i - 2][3];
      img.px[i][1] = ((16.0 - current) * (img.px[i - 1][1] + img.px[i + 1][1]) / 2.0
        + current * (img.px[i - u][1] + img.px[i + u][1]) / 2.0)
        / 16.0;
      col += 2;
    }
  }
}

/// Direction-map correction with contrast correction (LibRaw's
/// `dcb_correction2`).
fn dcb_correction2(img: &mut Img, cfa: &CFA) {
  let (w, h, u, v) = (img.w, img.h, img.w, 2 * img.w);
  for row in 4..h - 4 {
    let mut col = 4 + green_start(cfa, row, 2);
    while col < w - 4 {
      let i = row * w + col;
      let c = cfa.color_at(row, col);
      let current = 4.0 * img.px[i][3]
        + 2.0 * (img.px[i + u][3] + img.px[i - u][3] + img.px[i + 1][3] + img.px[i - 1][3])
        + img.px[i + v][3]
        + img.px[i - v][3]
        + img.px[i + 2][3]
        + img.px[i - 2][3];
      img.px[i][1] = clip(
        ((16.0 - current)
          * ((img.px[i - 1][1] + img.px[i + 1][1]) / 2.0 + img.px[i][c]
            - (img.px[i + 2][c] + img.px[i - 2][c]) / 2.0)
          + current
            * ((img.px[i - u][1] + img.px[i + u][1]) / 2.0 + img.px[i][c]
              - (img.px[i + v][c] + img.px[i - v][c]) / 2.0))
          / 16.0,
      );
      col += 2;
    }
  }
}

/// Green refinement by chroma ratios (LibRaw's `dcb_refinement`).
fn dcb_refinement(img: &mut Img, cfa: &CFA) {
  let (w, h, u, v, w3) = (img.w, img.h, img.w, 2 * img.w, 3 * img.w);
  for row in 4..h - 4 {
    let mut col = 4 + green_start(cfa, row, 2);
    while col < w - 4 {
      let i = row * w + col;
      let c = cfa.color_at(row, col);
      let current = 4.0 * img.px[i][3]
        + 2.0 * (img.px[i + u][3] + img.px[i - u][3] + img.px[i + 1][3] + img.px[i - 1][3])
        + img.px[i + v][3]
        + img.px[i - v][3]
        + img.px[i + 2][3]
        + img.px[i - 2][3];

      if img.px[i][c] > 0.0 {
        let mut f = [0.0f32; 5];
        f[0] = (img.px[i - u][1] + img.px[i + u][1]) / (2.0 * img.px[i][c]);
        if img.px[i - v][c] > 0.0 {
          f[1] = 2.0 * img.px[i - u][1] / (img.px[i - v][c] + img.px[i][c]);
          f[2] = (img.px[i - u][1] + img.px[i - w3][1]) / (2.0 * img.px[i - v][c]);
        } else {
          f[1] = f[0];
          f[2] = f[0];
        }
        if img.px[i + v][c] > 0.0 {
          f[3] = 2.0 * img.px[i + u][1] / (img.px[i + v][c] + img.px[i][c]);
          f[4] = (img.px[i + u][1] + img.px[i + w3][1]) / (2.0 * img.px[i + v][c]);
        } else {
          f[3] = f[0];
          f[4] = f[0];
        }
        let g1 = (5.0 * f[0] + 3.0 * f[1] + f[2] + 3.0 * f[3] + f[4]) / 13.0;

        f[0] = (img.px[i - 1][1] + img.px[i + 1][1]) / (2.0 * img.px[i][c]);
        if img.px[i - 2][c] > 0.0 {
          f[1] = 2.0 * img.px[i - 1][1] / (img.px[i - 2][c] + img.px[i][c]);
          f[2] = (img.px[i - 1][1] + img.px[i - 3][1]) / (2.0 * img.px[i - 2][c]);
        } else {
          f[1] = f[0];
          f[2] = f[0];
        }
        if img.px[i + 2][c] > 0.0 {
          f[3] = 2.0 * img.px[i + 1][1] / (img.px[i + 2][c] + img.px[i][c]);
          f[4] = (img.px[i + 1][1] + img.px[i + 3][1]) / (2.0 * img.px[i + 2][c]);
        } else {
          f[3] = f[0];
          f[4] = f[0];
        }
        let g2 = (5.0 * f[0] + 3.0 * f[1] + f[2] + 3.0 * f[3] + f[4]) / 13.0;

        img.px[i][1] = clip(img.px[i][c] * (current * g1 + (16.0 - current) * g2) / 16.0);
      } else {
        img.px[i][1] = img.px[i][c];
      }

      // get rid of overshooted pixels
      let lo = [
        i + 1 + u,
        i + 1 - u,
        i - 1 + u,
        i - 1 - u,
        i - 1,
        i + 1,
        i - u,
        i + u,
      ]
      .iter()
      .map(|&k| img.px[k][1])
      .fold(f32::INFINITY, f32::min);
      let hi = [
        i + 1 + u,
        i + 1 - u,
        i - 1 + u,
        i - 1 - u,
        i - 1,
        i + 1,
        i - u,
        i + u,
      ]
      .iter()
      .map(|&k| img.px[k][1])
      .fold(f32::NEG_INFINITY, f32::max);
      img.px[i][1] = ulim(img.px[i][1], hi, lo);
      col += 2;
    }
  }
}

/// How [`RawDevelop`](crate::imgop::develop::RawDevelop) demosaics a Bayer sensor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DcbDemosaic {
  /// Extra Nyquist/map/correction rounds (`dcb_iterations` in LibRaw, 0).
  pub iterations: usize,
  /// Finish with green refinement and full chroma interpolation
  /// (`dcb_enhance_fl` in LibRaw, on).
  pub enhance: bool,
}

impl DcbDemosaic {
  pub fn new() -> Self {
    Self::default()
  }

  /// DCB without the enhancement pass: LibRaw's `-q 4`, cheaper.
  pub fn fast() -> Self {
    Self {
      iterations: 0,
      enhance: false,
    }
  }
}

/// DCB demosaic (Directional Color Block), the LibRaw `user_qual` 4 algorithm.
///
/// Slower than PPG and better on fine detail, edges and stars: it decides the
/// green interpolation direction per pixel from local contrast, corrects it
/// with a direction map, then interpolates red and blue through chroma rather
/// than per-channel averaging.
///
/// # Panics
///
/// Panics for CFA patterns that are not RGGB or variants, like the other Bayer
/// demosaics. Images smaller than 16 pixels on a side are demosaiced with PPG,
/// because the stage margins do not fit.
impl Demosaic<f32, 3> for DcbDemosaic {
  fn demosaic(&self, pixels: &PixF32, cfa: &CFA, colors: &PlaneColor, roi: Rect) -> Color2D<f32, 3> {
    if !cfa.is_rgb() {
      panic!("CFA pattern '{}' is not a RGB pattern, can not demosaic with DCB", cfa);
    }
    let (w, h) = (roi.width(), roi.height());
    if w < MIN_SIZE || h < MIN_SIZE {
      return PPGDemosaic::new().demosaic(pixels, cfa, colors, roi);
    }

    let now = Instant::now();
    let cfa_roi = cfa.shift(roi.p.x, roi.p.y);
    let mut img = Img::new(w, h);

    // Expand the ROI to RGB with only the sampled channel set.
    let source = pixels.pixels();
    for row in 0..h {
      let base = (roi.p.y + row) * pixels.width + roi.p.x;
      for col in 0..w {
        img.px[row * w + col][cfa_roi.color_at(row, col)] = source[base + col];
      }
    }

    border_interpolate(&mut img, &cfa_roi, BORDER);

    let mut horiz = aux(w, h);
    let mut vert = aux(w, h);

    dcb_hor(&img, &mut horiz, &cfa_roi);
    dcb_color2(&img, &mut horiz, &cfa_roi);

    dcb_ver(&img, &mut vert, &cfa_roi);
    dcb_color3(&img, &mut vert, &cfa_roi);

    dcb_decide(&mut img, &horiz, &vert, &cfa_roi);
    drop(vert);

    dcb_copy_to_buffer(&img, &mut horiz);

    for _ in 1..=self.iterations {
      dcb_nyquist(&mut img, &cfa_roi);
      dcb_nyquist(&mut img, &cfa_roi);
      dcb_nyquist(&mut img, &cfa_roi);
      dcb_map(&mut img);
      dcb_correction(&mut img, &cfa_roi);
    }

    dcb_color(&mut img, &cfa_roi);
    dcb_pp(&mut img);

    dcb_map(&mut img);
    dcb_correction2(&mut img, &cfa_roi);

    for _ in 0..3 {
      dcb_map(&mut img);
      dcb_correction(&mut img, &cfa_roi);
    }

    dcb_map(&mut img);
    dcb_restore_from_buffer(&mut img, &horiz);
    dcb_color(&mut img, &cfa_roi);

    if self.enhance {
      dcb_refinement(&mut img, &cfa_roi);
      dcb_color_full(&mut img, &cfa_roi);
    }

    let out = img.px.iter().map(|p| [p[0], p[1], p[2]]).collect();
    log::debug!("DCB total debayer time: {:.5}s", now.elapsed().as_secs_f32());
    Color2D::new_with(out, w, h)
  }
}
