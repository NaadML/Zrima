use std::sync::{Arc, Mutex, OnceLock};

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
    static ENV: OnceLock<Result<Environment, String>> = OnceLock::new();

    match ENV.get_or_init(|| build_environment().map_err(|error| error.to_string())) {
        Ok(env) => Ok(env),
        Err(message) => Err(ZrimaError::ModelLoad(message.clone())),
    }
}

/// On musl targets there are no glibc prebuilt binaries for `ort`'s download
/// feature, so the `ort` dependency is built with `load-dynamic` and attaches
/// to the system ONNX Runtime (for example Alpine's `onnxruntime` package).
#[cfg(all(target_os = "linux", target_env = "musl"))]
fn build_environment() -> Result<Environment, String> {
    let explicit = std::env::var("ZRIMA_ORT_DYLIB")
        .ok()
        .filter(|value| !value.is_empty())
        .or_else(|| {
            std::env::var("ORT_DYLIB_PATH")
                .ok()
                .filter(|value| !value.is_empty())
        });
    let candidates: Vec<String> = match explicit {
        Some(path) => vec![path],
        None => vec![
            "libonnxruntime.so".to_owned(),
            "libonnxruntime.so.1".to_owned(),
        ],
    };

    let mut errors = Vec::new();
    for candidate in candidates {
        match ort::init_from(&candidate) {
            Ok(builder) => {
                return builder.with_telemetry(false).build().map_err(|error| {
                    format!(
                        "loaded ONNX Runtime from `{candidate}`, but environment creation failed: {error}"
                    )
                });
            }
            Err(error) => errors.push(format!("{candidate}: {error}")),
        }
    }

    Err(format!(
        "could not load the ONNX Runtime dynamic library on musl; install Alpine's `onnxruntime` package or set ZRIMA_ORT_DYLIB / ORT_DYLIB_PATH ({})",
        errors.join("; ")
    ))
}

#[cfg(not(all(target_os = "linux", target_env = "musl")))]
fn build_environment() -> Result<Environment, String> {
    ort::init()
        .with_telemetry(false)
        .build()
        .map_err(|error| error.to_string())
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

fn embedded_session() -> Result<Arc<Mutex<Session>>, ZrimaError> {
    static SESSION: OnceLock<Result<Arc<Mutex<Session>>, ZrimaError>> = OnceLock::new();

    SESSION
        .get_or_init(|| {
            build_session(EMBEDDED_MODEL)
                .map(|session| Arc::new(Mutex::new(session)))
        })
        .clone()
}

/// Scores candidate videos with the embedded ONNX model.
///
/// `new()` and `with_weights()` share a single process-wide ONNX Runtime
/// session for the embedded model; custom weights are passed to the graph as an
/// input tensor, so creating a ranker with different weights does not reload
/// the session. Use `from_model_bytes` / `from_model_file` to create a separate
/// session for a custom model.
///
/// The infallible constructors panic only if the embedded artifact or runtime
/// cannot be loaded (validated in tests). Use the `try_*` constructors and
/// methods for explicit error handling.
#[derive(Clone)]
pub struct Ranker {
    pub weights: Weights,
    session: Arc<Mutex<Session>>,
}

impl Ranker {
    pub fn new() -> Self {
        Self::try_new()
            .unwrap_or_else(|error| panic!("zrima: failed to load embedded ONNX model: {error}"))
    }

    pub fn with_weights(weights: Weights) -> Self {
        Self::try_with_weights(weights)
            .unwrap_or_else(|error| panic!("zrima: failed to load embedded ONNX model: {error}"))
    }

    pub fn try_new() -> Result<Self, ZrimaError> {
        Self::try_with_weights(Weights::default())
    }

    pub fn try_with_weights(weights: Weights) -> Result<Self, ZrimaError> {
        let session = embedded_session()?;

        Ok(Self { weights, session })
    }

    pub fn from_model_bytes(model_bytes: &[u8], weights: Weights) -> Result<Self, ZrimaError> {
        let session = build_session(model_bytes)?;

        Ok(Self {
            weights,
            session: Arc::new(Mutex::new(session)),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_rankers_share_one_session() {
        let default_ranker = Ranker::new();
        let weighted_ranker = Ranker::with_weights(Weights {
            interest: 0.5,
            ..Weights::default()
        });
        let cloned_ranker = default_ranker.clone();

        assert!(Arc::ptr_eq(
            &default_ranker.session,
            &weighted_ranker.session
        ));
        assert!(Arc::ptr_eq(
            &default_ranker.session,
            &cloned_ranker.session
        ));
    }

    #[test]
    fn custom_model_bytes_use_a_separate_session() {
        let embedded = Ranker::new();
        let custom = Ranker::from_model_bytes(EMBEDDED_MODEL, Weights::default()).unwrap();

        assert!(!Arc::ptr_eq(&embedded.session, &custom.session));
    }
}
