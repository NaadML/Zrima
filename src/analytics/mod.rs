use crate::domain::Interaction;

#[derive(Debug, Default)]
pub struct FeedMetrics {
    pub impressions: u64,
    pub clicks: u64,
    pub completed_views: u64,
    pub skips: u64,
    pub likes: u64,
}

impl FeedMetrics {
    pub fn record(&mut self, interaction: &Interaction) {
        match interaction {
            Interaction::View { .. } => {
                self.completed_views += 1;
            }
            Interaction::Like => self.likes += 1,
            Interaction::Skip => self.skips += 1,
            _ => {}
        }
    }

    pub fn click_through_rate(&self) -> f32 {
        if self.impressions == 0 {
            return 0.0;
        }

        self.clicks as f32 / self.impressions as f32
    }
}
