use crate::domain::{UserProfile, Video};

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

pub struct ScoredVideo {
    pub video: Video,
    pub score: f32,
}

pub struct Ranker {
    pub weights: Weights,
}

impl Ranker {
    pub fn new() -> Self {
        Self {
            weights: Weights::default(),
        }
    }

    pub fn score(&self, user: &UserProfile, video: &Video, now: i64) -> f32 {
        let interest = video
            .tags
            .iter()
            .map(|tag| user.interests.get(tag).copied().unwrap_or(0.0))
            .sum::<f32>()
            / video.tags.len().max(1) as f32;

        let engagement = (video.likes + video.shares * 2) as f32 / (video.views as f32 + 10.0);

        let popularity = (video.views as f32).ln_1p() / 20.0;

        let age_hours = (now - video.created_at).max(0) as f32 / 3600.0;

        let freshness = (-age_hours / 72.0).exp();

        let relationship = if user.followed_creators.contains(&video.creator_id) {
            1.0
        } else {
            0.0
        };

        interest * self.weights.interest
            + engagement.clamp(0.0, 1.0) * self.weights.engagement
            + popularity.clamp(0.0, 1.0) * self.weights.popularity
            + freshness * self.weights.freshness
            + relationship * self.weights.relationship
    }

    pub fn rank(&self, user: &UserProfile, videos: Vec<Video>, now: i64) -> Vec<ScoredVideo> {
        let mut scored: Vec<ScoredVideo> = videos
            .into_iter()
            .map(|video| {
                let score = self.score(user, &video, now);

                ScoredVideo { video, score }
            })
            .collect();

        scored.sort_by(|a, b| b.score.total_cmp(&a.score));

        scored
    }
}
