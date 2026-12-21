use std::sync::{Mutex, OnceLock};

use ort::{
    environment::Environment,
    session::{Session, builder::GraphOptimizationLevel},
    value::Tensor,
};

use crate::{
    domain::{UserProfile, Video},
    error::ZrimaError,
};

/// Scoring weights in ONNX weight order: interest, engagement, popularity,
/// freshness, relationship.
#[derive(Debug, Clone, Copy)]
pub struct Weights {
    pub interest: f32,
    pub engagement: f32,
    pub popularity: f32,
    pub freshness: f32,
    pub relationship: f32,
}

impl Default for Weights {
    fn default() -> Self {
        Self {
            interest: 0.35,
            engagement: 0.25,
            popularity: 0.10,
            freshness: 0.15,
            relationship: 0.15,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ScoredVideo {
    pub video: Video,
    pub score: f32,
}

const EMBEDDED_MODEL: &[u8] =
    include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/models/zrima-scoring.onnx"));

fn environment() -> Result<&'static Environment, ZrimaError> {
    static ENV: OnceLock<Environment> = OnceLock::new();

    if let Some(env) = ENV.get() {
        return Ok(env);
    }

    let built = ort::init()
        .build()
        .map_err(|error| ZrimaError::ModelLoad(error.to_string()))?;

    Ok(ENV.get_or_init(|| built))
}

fn build_session(model_bytes: &[u8]) -> Result<Session, ZrimaError> {
    let env = environment()?;
    let mut builder = Session::builder(env)
        .map_err(|error| ZrimaError::ModelLoad(error.to_string()))?
        .with_optimization_level(GraphOptimizationLevel::Level3)
        .map_err(|error| ZrimaError::ModelLoad(error.to_string()))?;

    builder
        .commit_from_memory(model_bytes)
        .map_err(|error| ZrimaError::ModelLoad(error.to_string()))
}

/// Scores candidate videos with the embedded ONNX model.
///
/// `new()` and `with_weights()` load the bundled model and panic only if the
/// embedded artifact cannot be loaded (validated in tests). Use
/// `from_model_bytes` to load a custom model and surface errors normally.
pub struct Ranker {
    pub weights: Weights,
    session: Mutex<Session>,
}

impl Ranker {
    pub fn new() -> Self {
        Self::try_new().expect("zrima: failed to load embedded ONNX model")
    }

    pub fn with_weights(weights: Weights) -> Self {
        Self::try_with_weights(weights).expect("zrima: failed to load embedded ONNX model")
    }

    pub fn try_new() -> Result<Self, ZrimaError> {
        Self::from_model_bytes(EMBEDDED_MODEL, Weights::default())
    }

    pub fn try_with_weights(weights: Weights) -> Result<Self, ZrimaError> {
        Self::from_model_bytes(EMBEDDED_MODEL, weights)
    }

    pub fn from_model_bytes(model_bytes: &[u8], weights: Weights) -> Result<Self, ZrimaError> {
        let session = build_session(model_bytes)?;

        Ok(Self {
            weights,
            session: Mutex::new(session),
        })
    }

    pub fn from_model_file(
        path: impl AsRef<std::path::Path>,
        weights: Weights,
    ) -> Result<Self, ZrimaError> {
        let bytes = std::fs::read(path).map_err(|error| ZrimaError::Io(error.to_string()))?;
        Self::from_model_bytes(&bytes, weights)
    }

    pub fn score(&self, user: &UserProfile, video: &Video, now: i64) -> f32 {
        self.try_score(user, video, now)
            .expect("zrima: ONNX scoring failed")
    }

    pub fn try_score(
        &self,
        user: &UserProfile,
        video: &Video,
        now: i64,
    ) -> Result<f32, ZrimaError> {
        let scores = self.score_batch(user, &[video], now)?;

        scores
            .first()
            .copied()
            .ok_or_else(|| ZrimaError::Inference("model returned no score".into()))
    }

    pub fn rank(&self, user: &UserProfile, videos: Vec<Video>, now: i64) -> Vec<ScoredVideo> {
        self.try_rank(user, videos, now)
            .expect("zrima: ONNX scoring failed")
    }

    pub fn try_rank(
        &self,
        user: &UserProfile,
        videos: Vec<Video>,
        now: i64,
    ) -> Result<Vec<ScoredVideo>, ZrimaError> {
        if videos.is_empty() {
            return Ok(Vec::new());
        }

        let refs: Vec<&Video> = videos.iter().collect();
        let scores = self.score_batch(user, &refs, now)?;

        let mut scored: Vec<ScoredVideo> = videos
            .into_iter()
            .zip(scores)
            .map(|(video, score)| ScoredVideo { video, score })
            .collect();

        scored.sort_by(|a, b| b.score.total_cmp(&a.score));

        Ok(scored)
    }

    fn score_batch(
        &self,
        user: &UserProfile,
        videos: &[&Video],
        now: i64,
    ) -> Result<Vec<f32>, ZrimaError> {
        if videos.is_empty() {
            return Ok(Vec::new());
        }

        let batch = videos.len();
        let max_tags = videos
            .iter()
            .map(|video| video.tags.len())
            .max()
            .unwrap_or(0)
            .max(1);

        let mut tag_interest = vec![0.0_f32; batch * max_tags];
        let mut tag_mask = vec![0.0_f32; batch * max_tags];
        let mut views = vec![0.0_f32; batch];
        let mut likes = vec![0.0_f32; batch];
        let mut shares = vec![0.0_f32; batch];
        let mut age_secs = vec![0.0_f32; batch];
        let mut relationship = vec![0.0_f32; batch];

        for (i, video) in videos.iter().enumerate() {
            for (j, tag) in video.tags.iter().enumerate() {
                tag_interest[i * max_tags + j] = user.interests.get(tag).copied().unwrap_or(0.0);
                tag_mask[i * max_tags + j] = 1.0;
            }

            views[i] = video.views as f32;
            likes[i] = video.likes as f32;
            shares[i] = video.shares as f32;
            age_secs[i] = now.saturating_sub(video.created_at) as f32;
            relationship[i] = if user.followed_creators.contains(&video.creator_id) {
                1.0
            } else {
                0.0
            };
        }

        let weights = vec![
            self.weights.interest,
            self.weights.engagement,
            self.weights.popularity,
            self.weights.freshness,
            self.weights.relationship,
        ];

        let tensor = |shape: Vec<usize>, data: Vec<f32>| -> Result<Tensor<f32>, ZrimaError> {
            Tensor::from_array((shape, data))
                .map_err(|error| ZrimaError::Inference(error.to_string()))
        };

        let inputs = ort::inputs![
            "tag_interest" => tensor(vec![batch, max_tags], tag_interest)?,
            "tag_mask" => tensor(vec![batch, max_tags], tag_mask)?,
            "views" => tensor(vec![batch], views)?,
            "likes" => tensor(vec![batch], likes)?,
            "shares" => tensor(vec![batch], shares)?,
            "age_secs" => tensor(vec![batch], age_secs)?,
            "relationship" => tensor(vec![batch], relationship)?,
            "weights" => tensor(vec![5], weights)?,
        ];

        let mut session = self
            .session
            .lock()
            .map_err(|_| ZrimaError::Inference("ONNX session lock poisoned".into()))?;

        let outputs = session
            .run(inputs)
            .map_err(|error| ZrimaError::Inference(error.to_string()))?;

        let (_, scores) = outputs["score"]
            .try_extract_tensor::<f32>()
            .map_err(|error| ZrimaError::Inference(error.to_string()))?;

        Ok(scores.to_vec())
    }
}

impl Default for Ranker {
    fn default() -> Self {
        Self::new()
    }
}
