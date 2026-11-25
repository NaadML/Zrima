use std::collections::{HashMap, HashSet};

use super::video::{CreatorId, VideoId};

pub type UserId = String;

#[derive(Debug, Clone)]
pub struct UserProfile {
    pub id: UserId,
    pub interests: HashMap<String, f32>,
    pub followed_creators: HashSet<CreatorId>,
    pub watched_videos: HashSet<VideoId>,
    pub liked_videos: HashSet<VideoId>,
    pub skipped_videos: HashSet<VideoId>,
}

impl UserProfile {
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            interests: HashMap::new(),
            followed_creators: HashSet::new(),
            watched_videos: HashSet::new(),
            liked_videos: HashSet::new(),
            skipped_videos: HashSet::new(),
        }
    }
}
