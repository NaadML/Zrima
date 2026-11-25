use super::video::VideoId;

#[derive(Debug, Clone)]
pub enum Interaction {
    View { watch_duration_secs: u32 },
    Like,
    Share,
    Save,
    Skip,
    Dislike,
}

#[derive(Debug, Clone)]
pub struct InteractionEvent {
    pub user_id: String,
    pub video_id: VideoId,
    pub interaction: Interaction,
    pub timestamp: i64,
}
