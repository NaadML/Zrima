use std::collections::HashSet;

pub type VideoId = String;
pub type CreatorId = String;

#[derive(Debug, Clone)]
pub struct Video {
    pub id: VideoId,
    pub creator_id: CreatorId,
    pub tags: HashSet<String>,
    pub category: String,
    pub views: u64,
    pub likes: u64,
    pub shares: u64,
    pub duration_secs: u32,
    pub created_at: i64,
}
