use std::collections::{HashMap, HashSet};

use crate::{
    domain::{UserProfile, Video, VideoId},
    indexing::VideoIndex,
};

pub struct CandidateRetriever;

impl CandidateRetriever {
    pub fn retrieve(
        user: &UserProfile,
        videos: &[Video],
        video_map: &HashMap<VideoId, Video>,
        index: &VideoIndex,
    ) -> Vec<Video> {
        let mut candidates: HashSet<VideoId> = HashSet::new();

        for (tag, weight) in &user.interests {
            if *weight < 0.2 {
                continue;
            }

            if let Some(ids) = index.get_by_tag(tag) {
                candidates.extend(ids.iter().cloned());
            }
        }

        for creator_id in &user.followed_creators {
            if let Some(ids) = index.get_by_creator(creator_id) {
                candidates.extend(ids.iter().cloned());
            }
        }

        let mut trending: Vec<&Video> = videos.iter().collect();

        trending.sort_by(|a, b| b.views.cmp(&a.views));

        for video in trending.into_iter().take(50) {
            candidates.insert(video.id.clone());
        }

        let mut recent: Vec<&Video> = videos.iter().collect();

        recent.sort_by(|a, b| b.created_at.cmp(&a.created_at));

        for video in recent.into_iter().take(30) {
            candidates.insert(video.id.clone());
        }

        candidates
            .into_iter()
            .filter(|id| !user.watched_videos.contains(id) && !user.skipped_videos.contains(id))
            .filter_map(|id| video_map.get(&id).cloned())
            .collect()
    }
}
