use std::collections::HashMap;

use crate::{
    domain::{UserProfile, Video, VideoId},
    error::Result,
    indexing::VideoIndex,
    optimization::FeedOptimizer,
    ranking::{Ranker, Weights},
    retrieval::CandidateRetriever,
};

pub struct FeedPage {
    pub videos: Vec<Video>,
    pub next_cursor: Option<usize>,
}

#[derive(Clone)]
pub struct FeedEngine {
    ranker: Ranker,
}

impl FeedEngine {
    /// Creates an engine backed by the bundled ONNX model with default weights.
    /// The embedded model's ONNX session is shared process-wide.
    pub fn new() -> Self {
        Self {
            ranker: Ranker::new(),
        }
    }

    /// Creates an engine backed by the bundled ONNX model with custom weights
    /// without rebuilding the shared ONNX session.
    pub fn with_weights(weights: Weights) -> Self {
        Self {
            ranker: Ranker::with_weights(weights),
        }
    }

    /// Creates an engine from custom ONNX model bytes.
    pub fn from_model_bytes(model_bytes: &[u8], weights: Weights) -> Result<Self> {
        Ok(Self {
            ranker: Ranker::from_model_bytes(model_bytes, weights)?,
        })
    }

    /// Creates an engine from a custom ONNX model file.
    pub fn from_model_file(
        path: impl AsRef<std::path::Path>,
        weights: Weights,
    ) -> Result<Self> {
        Ok(Self {
            ranker: Ranker::from_model_file(path, weights)?,
        })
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
        self.try_generate(user, videos, index, limit, cursor, now)
            .expect("zrima: feed generation failed")
    }

    pub fn try_generate(
        &self,
        user: &UserProfile,
        videos: &[Video],
        index: &VideoIndex,
        limit: usize,
        cursor: usize,
        now: i64,
    ) -> Result<FeedPage> {
        let video_map: HashMap<VideoId, Video> = videos
            .iter()
            .cloned()
            .map(|video| (video.id.clone(), video))
            .collect();

        let candidates = CandidateRetriever::retrieve(user, videos, &video_map, index);

        let ranked = self.ranker.try_rank(user, candidates, now)?;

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

        Ok(FeedPage {
            videos,
            next_cursor,
        })
    }
}

impl Default for FeedEngine {
    fn default() -> Self {
        Self::new()
    }
}
