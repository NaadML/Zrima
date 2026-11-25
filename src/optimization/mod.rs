use std::collections::HashMap;

use crate::ranking::ScoredVideo;

pub struct FeedOptimizer;

impl FeedOptimizer {
    pub fn diversify(videos: Vec<ScoredVideo>, limit: usize) -> Vec<ScoredVideo> {
        let mut remaining = videos;
        let mut result = Vec::new();

        let mut creator_counts: HashMap<String, usize> = HashMap::new();

        while result.len() < limit && !remaining.is_empty() {
            let mut best_index = 0;
            let mut best_score = f32::NEG_INFINITY;

            for (i, item) in remaining.iter().enumerate() {
                let count = creator_counts
                    .get(&item.video.creator_id)
                    .copied()
                    .unwrap_or(0);

                let penalty = count as f32 * 0.15;

                let adjusted_score = item.score - penalty;

                if adjusted_score > best_score {
                    best_score = adjusted_score;
                    best_index = i;
                }
            }

            let selected = remaining.remove(best_index);

            *creator_counts
                .entry(selected.video.creator_id.clone())
                .or_insert(0) += 1;

            result.push(selected);
        }

        result
    }
}
