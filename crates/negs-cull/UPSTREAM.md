# Upstream

Pinned: `zwoodard/OpenPhotoCull@8824c83b8b2dce461e1d33f0ac77e0d7168d5053` (MIT).

| Port | Upstream |
|---|---|
| `src/blur.rs` | `src-tauri/src/commands/scan.rs`: `compute_blur`, `largest_cluster_size`, `exif_intent`, `parse_shutter_secs` |
| `src/exposure.rs` | `scan.rs`: `compute_exposure` |
| `src/subject.rs` | `scan.rs`: `compute_subject_focus` |
| `src/hash.rs` | `scan.rs`: the `image_hasher` hasher setup and `hamming_distance` |
| `src/grouping.rs` | `scan.rs`: `find_duplicate_groups`, `find_scene_groups` |
| `src/cluster.rs` | `pipeline/face_grouping.rs`: `cluster_faces` |
| `src/types.rs` | `index/store.rs`: `BlurResult` … `AnalysisResults` |

Vision stays in Swift: `pipeline/closed_eyes.rs`, `pipeline/saliency.rs` and
the per-face feature print in `pipeline/face_grouping.rs` become the same
requests through the app's Vision framework. Eye openness is the same formula:
`((boxHeight / boxWidth - 0.05) / 0.30).clamp(0, 1)`, closed below `0.3`.

Differences, all outside the maths:

- Analysis frame: DarkNeg's 1024 px ImageIO/RAW decode. OpenPhotoCull decodes
  with Image I/O or turbojpeg before resizing. Resampling can move variance
  and hash values slightly; thresholds and verdicts are unchanged.
- Results persist in DarkNeg's catalog and `.negs` sidecars; OpenPhotoCull
  keeps them in memory per scan.
- Grouping runs through the native helper (`cull_regroup`, `cull_cluster`) so
  Swift and Rust share one implementation and threshold changes need no
  re-decode.
