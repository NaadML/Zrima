use std::collections::HashMap;

use crate::{
    domain::{UserProfile, Video, VideoId},
    indexing::VideoIndex,
    optimization::FeedOptimizer,
    ranking::Ranker,
    retrieval::CandidateRetriever,
};

pub struct FeedPage {
    pub videos: Vec<Video>,
    pub next_cursor: Option<usize>,
}

pub struct FeedEngine {
    ranker: Ranker,
}

impl FeedEngine {
    pub fn new() -> Self {
        Self {
            ranker: Ranker::new(),
        }
    }

    pub fn generate(
        &self,
        user: &UserProfile,
        videos: &[Video],
        index: &VideoIndex,
        limit: usize,
        cursor: usize,
        now: i64,
    ) -> FeedPage {
        let video_map: HashMap<VideoId, Video> = videos
            .iter()
            .cloned()
            .map(|video| (video.id.clone(), video))
            .collect();

        let candidates = CandidateRetriever::retrieve(user, videos, &video_map, index);

        let ranked = self.ranker.rank(user, candidates, now);

        let optimized = FeedOptimizer::diversify(ranked, cursor + limit + 20);

        let total = optimized.len();

        let videos: Vec<Video> = optimized
            .into_iter()
            .skip(cursor)
            .take(limit)
            .map(|item| item.video)
            .collect();

        let next_cursor = if cursor + videos.len() < total {
            Some(cursor + videos.len())
        } else {
            None
        };

        FeedPage {
            videos,
            next_cursor,
        }
    }
}
