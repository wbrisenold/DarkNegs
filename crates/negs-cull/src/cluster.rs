//! Average-linkage face clustering, translated from `OpenPhotoCull`
//! `cluster_faces`. Cosine similarity, Lance-Williams updates.
//!
//! Average linkage stops the chaining problem of single linkage: two
//! dissimilar faces do not merge because each resembles a shared third.

use crate::num::usize_f32;

/// Minimum average cosine similarity to merge a face into a cluster.
pub const PERSON_SIMILARITY: f32 = 0.65;

/// Group non-empty face embeddings by average cosine similarity.
pub fn cluster_faces(embeddings: &[Vec<f32>], similarity_threshold: f32) -> Vec<Vec<usize>> {
    let valid: Vec<usize> = (0..embeddings.len())
        .filter(|&i| !embeddings[i].is_empty())
        .collect();
    if valid.len() < 2 {
        return Vec::new();
    }

    let n = valid.len();
    let norms: Vec<f32> = valid
        .iter()
        .map(|&i| embeddings[i].iter().map(|x| x * x).sum::<f32>().sqrt())
        .collect();

    let mut sim = vec![vec![0.0f32; n]; n];
    for i in 0..n {
        sim[i][i] = 1.0;
        if norms[i] == 0.0 {
            continue;
        }
        for j in (i + 1)..n {
            if norms[j] == 0.0 {
                continue;
            }
            let dot: f32 = embeddings[valid[i]]
                .iter()
                .zip(embeddings[valid[j]].iter())
                .map(|(a, b)| a * b)
                .sum();
            let s = dot / (norms[i] * norms[j]);
            sim[i][j] = s;
            sim[j][i] = s;
        }
    }

    let mut clusters: Vec<Vec<usize>> = (0..n).map(|i| vec![i]).collect();
    let mut alive: Vec<bool> = vec![true; n];
    let mut csim = sim.clone();

    loop {
        let mut best_sim = f32::NEG_INFINITY;
        let mut best_i = 0;
        let mut best_j = 0;
        for i in 0..clusters.len() {
            if !alive[i] {
                continue;
            }
            for j in (i + 1)..clusters.len() {
                if !alive[j] {
                    continue;
                }
                if csim[i][j] > best_sim {
                    best_sim = csim[i][j];
                    best_i = i;
                    best_j = j;
                }
            }
        }

        if best_sim < similarity_threshold || best_i == best_j {
            break;
        }

        let ni = usize_f32(clusters[best_i].len());
        let nj = usize_f32(clusters[best_j].len());
        for k in 0..clusters.len() {
            if !alive[k] || k == best_i || k == best_j {
                continue;
            }
            let new_sim = (ni * csim[best_i][k] + nj * csim[best_j][k]) / (ni + nj);
            csim[best_i][k] = new_sim;
            csim[k][best_i] = new_sim;
        }

        let members_j = std::mem::take(&mut clusters[best_j]);
        clusters[best_i].extend(members_j);
        alive[best_j] = false;
    }

    let mut result = Vec::new();
    for (ci, cluster) in clusters.iter().enumerate() {
        if !alive[ci] || cluster.is_empty() {
            continue;
        }
        result.push(cluster.iter().map(|&i| valid[i]).collect());
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn similar_embeddings_merge() {
        let embeddings = vec![
            vec![1.0, 0.0, 0.0],
            vec![0.99, 0.01, 0.0],
            vec![0.0, 1.0, 0.0],
        ];
        let groups = cluster_faces(&embeddings, 0.65);
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0], vec![0, 1]);
        assert_eq!(groups[1], vec![2]);
    }

    #[test]
    fn empty_embeddings_are_skipped() {
        let embeddings = vec![vec![1.0, 0.0], Vec::new(), vec![1.0, 0.0]];
        let groups = cluster_faces(&embeddings, 0.65);
        assert_eq!(groups, vec![vec![0, 2]]);
    }

    #[test]
    fn fewer_than_two_faces_is_empty() {
        assert_eq!(
            cluster_faces(&[vec![1.0, 0.0]], 0.65),
            Vec::<Vec<usize>>::new()
        );
        assert_eq!(cluster_faces(&[], 0.65), Vec::<Vec<usize>>::new());
    }

    #[test]
    fn average_linkage_blocks_chaining() {
        let a = vec![1.0f32, 0.0];
        let b = vec![1.0f32, 0.9];
        let c = vec![0.0f32, 1.0];
        let groups = cluster_faces(&[a, b, c], 0.65);
        // b resembles both, but a and c do not: average linkage keeps them
        // apart where single linkage would chain all three.
        assert_eq!(groups.len(), 2);
        assert!(groups.iter().any(|g| g == &vec![0, 1]));
        assert!(groups.iter().any(|g| g == &vec![2]));
    }
}
