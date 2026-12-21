//! Duplicate and scene grouping for Negs culling.
//! `find_duplicate_groups` and `find_scene_groups`.
//!
//! Hash-only and timestamp-only: no image decode, so threshold changes are
//! instant.

use std::collections::HashMap;

use crate::hash::hamming_distance;

/// One frame's grouping inputs.
#[derive(Debug, Clone, PartialEq)]
pub struct DupEntry {
    /// Caller's frame index.
    pub index: usize,
    /// Capture time in seconds.
    pub timestamp: i64,
    /// 32-byte dHash, if present.
    pub phash: Option<Vec<u8>>,
}

/// Perceptual hash distance at or below this clusters duplicates.
pub const DUPLICATE_HASH_DISTANCE: u32 = 10;
/// Timestamps within this many seconds may be duplicates.
pub const DUPLICATE_WINDOW_SECS: i64 = 5;
/// Scene window: temporally proximate frames.
pub const SCENE_WINDOW_SECS: i64 = 60;

fn find(parent: &mut [usize], x: usize) -> usize {
    if parent[x] != x {
        parent[x] = find(parent, parent[x]);
    }
    parent[x]
}

fn timestamp_clusters(entries: &[DupEntry], window_secs: i64) -> Vec<Vec<usize>> {
    if entries.len() < 2 {
        return Vec::new();
    }

    let mut sorted: Vec<(usize, i64)> = entries.iter().map(|e| (e.index, e.timestamp)).collect();
    sorted.sort_by_key(|&(_, ts)| ts);

    let mut clusters: Vec<Vec<usize>> = Vec::new();
    let mut current: Vec<usize> = vec![sorted[0].0];
    let mut last_ts = sorted[0].1;

    for &(idx, ts) in &sorted[1..] {
        if (ts - last_ts).abs() <= window_secs {
            current.push(idx);
        } else {
            if current.len() >= 2 {
                clusters.push(std::mem::take(&mut current));
            } else {
                current.clear();
            }
            current.push(idx);
        }
        last_ts = ts;
    }
    if current.len() >= 2 {
        clusters.push(current);
    }
    clusters
}

/// Union-find over hashes inside 5 s timestamp clusters.
pub fn find_duplicate_groups(
    entries: &[DupEntry],
    time_window_secs: i64,
    hash_distance_threshold: u32,
) -> HashMap<usize, String> {
    if entries.len() < 2 {
        return HashMap::new();
    }

    let clusters = timestamp_clusters(entries, time_window_secs);

    let n = entries.len();
    let mut parent: Vec<usize> = (0..n).collect();

    for cluster in &clusters {
        for i in 0..cluster.len() {
            for j in (i + 1)..cluster.len() {
                let a = cluster[i];
                let b = cluster[j];
                if let (Some(ha), Some(hb)) = (&entries[a].phash, &entries[b].phash)
                    && hamming_distance(ha, hb) <= hash_distance_threshold
                {
                    let ra = find(&mut parent, a);
                    let rb = find(&mut parent, b);
                    if ra != rb {
                        parent[ra] = rb;
                    }
                }
            }
        }
    }

    let mut root_to_group: HashMap<usize, String> = HashMap::new();
    let mut result: HashMap<usize, String> = HashMap::new();
    let mut group_counter = 0u64;

    for i in 0..n {
        let root = find(&mut parent, i);
        if root == i {
            let has_members = (0..n).any(|j| j != i && find(&mut parent, j) == root);
            if !has_members {
                continue;
            }
        }
        let group_id = root_to_group.entry(root).or_insert_with(|| {
            group_counter += 1;
            format!("dup-{group_counter}")
        });
        result.insert(i, group_id.clone());
    }

    result
}

/// Timestamp-only scene groups; every group has at least two frames.
pub fn find_scene_groups(entries: &[DupEntry], scene_window_secs: i64) -> HashMap<usize, String> {
    if entries.len() < 2 {
        return HashMap::new();
    }

    let groups = timestamp_clusters(entries, scene_window_secs);
    let mut result = HashMap::new();
    for (i, group) in groups.iter().enumerate() {
        let scene_id = format!("scene-{}", i + 1);
        for &idx in group {
            result.insert(idx, scene_id.clone());
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(index: usize, timestamp: i64, byte: u8) -> DupEntry {
        DupEntry {
            index,
            timestamp,
            phash: Some(vec![byte; 32]),
        }
    }

    #[test]
    fn identical_hashes_within_the_window_group() {
        let entries = [entry(0, 100, 0), entry(1, 103, 0), entry(2, 200, 0)];
        let groups =
            find_duplicate_groups(&entries, DUPLICATE_WINDOW_SECS, DUPLICATE_HASH_DISTANCE);
        assert_eq!(groups.get(&0), groups.get(&1));
        assert!(!groups.contains_key(&2));
    }

    #[test]
    fn far_hashes_do_not_group() {
        let entries = [entry(0, 100, 0), entry(1, 101, 255)];
        assert!(find_duplicate_groups(&entries, 5, 10).is_empty());
    }

    #[test]
    fn duplicates_chain_across_similarity() {
        let a = vec![0b0000_0000u8; 32];
        let b = vec![0b0000_0111u8; 32];
        let c = vec![0b0011_1111u8; 32];
        let entries = [
            DupEntry {
                index: 0,
                timestamp: 0,
                phash: Some(a),
            },
            DupEntry {
                index: 1,
                timestamp: 1,
                phash: Some(b),
            },
            DupEntry {
                index: 2,
                timestamp: 2,
                phash: Some(c),
            },
        ];
        let groups = find_duplicate_groups(&entries, 5, 10);
        assert_eq!(groups.get(&0), groups.get(&1));
        assert_eq!(groups.get(&1), groups.get(&2));
    }

    #[test]
    fn scenes_split_at_the_window() {
        let entries = [
            entry(0, 0, 0),
            entry(1, 10, 0),
            entry(2, 100, 0),
            entry(3, 120, 0),
        ];
        let scenes = find_scene_groups(&entries, 60);
        assert_eq!(scenes.get(&0), scenes.get(&1));
        assert_eq!(scenes.get(&2), scenes.get(&3));
        assert_ne!(scenes.get(&0), scenes.get(&2));
    }

    #[test]
    fn singletons_are_absent() {
        let entries = [entry(0, 0, 0), entry(1, 500, 0)];
        assert!(find_scene_groups(&entries, 60).is_empty());
    }
}
