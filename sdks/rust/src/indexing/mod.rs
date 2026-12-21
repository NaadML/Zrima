use std::collections::{HashMap, HashSet};

use crate::domain::{CreatorId, Video, VideoId};

#[derive(Debug, Default)]
pub struct VideoIndex {
    pub tag_index: HashMap<String, HashSet<VideoId>>,
    pub creator_index: HashMap<CreatorId, HashSet<VideoId>>,
}

impl VideoIndex {
    pub fn build(videos: &[Video]) -> Self {
        let mut index = Self::default();

        for video in videos {
            for tag in &video.tags {
                index
                    .tag_index
                    .entry(tag.clone())
                    .or_default()
                    .insert(video.id.clone());
            }

            index
                .creator_index
                .entry(video.creator_id.clone())
                .or_default()
                .insert(video.id.clone());
        }

        index
    }

    pub fn get_by_tag(&self, tag: &str) -> Option<&HashSet<VideoId>> {
        self.tag_index.get(tag)
    }

    pub fn get_by_creator(&self, creator_id: &str) -> Option<&HashSet<VideoId>> {
        self.creator_index.get(creator_id)
    }
}
