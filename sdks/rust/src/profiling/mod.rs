use crate::domain::{Interaction, InteractionEvent, UserProfile, Video};

pub struct ProfileProcessor;

impl ProfileProcessor {
    pub fn process(user: &mut UserProfile, video: &Video, event: &InteractionEvent) {
        let weight = match &event.interaction {
            Interaction::View {
                watch_duration_secs,
            } => {
                let completion = *watch_duration_secs as f32 / video.duration_secs.max(1) as f32;

                if completion >= 0.9 {
                    3.0
                } else if completion >= 0.5 {
                    1.5
                } else {
                    0.3
                }
            }
            Interaction::Like => {
                user.liked_videos.insert(video.id.clone());
                4.0
            }
            Interaction::Share => 5.0,
            Interaction::Save => 4.0,
            Interaction::Skip => {
                user.skipped_videos.insert(video.id.clone());
                -3.0
            }
            Interaction::Dislike => -5.0,
        };

        user.watched_videos.insert(video.id.clone());

        for tag in &video.tags {
            let interest = user.interests.entry(tag.clone()).or_insert(0.0);

            *interest = (*interest + weight * 0.05).clamp(0.0, 1.0);
        }
    }
}
