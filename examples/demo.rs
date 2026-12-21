use std::collections::HashSet;

use zrima::{
    domain::{UserProfile, Video},
    feed::FeedEngine,
    indexing::VideoIndex,
};

fn main() {
    let videos = vec![
        Video {
            id: "v1".into(),
            creator_id: "creator1".into(),
            tags: HashSet::from(["rust".into(), "programming".into()]),
            category: "technology".into(),
            views: 10_000,
            likes: 2_000,
            shares: 300,
            duration_secs: 45,
            created_at: 1_700_000_000,
        },
        Video {
            id: "v2".into(),
            creator_id: "creator2".into(),
            tags: HashSet::from(["football".into(), "sports".into()]),
            category: "sports".into(),
            views: 50_000,
            likes: 5_000,
            shares: 500,
            duration_secs: 30,
            created_at: 1_700_000_000,
        },
    ];

    let mut user = UserProfile::new("user1");

    user.interests.insert("rust".into(), 0.9);
    user.interests.insert("programming".into(), 0.8);

    let index = VideoIndex::build(&videos);
    let engine = FeedEngine::new();

    let feed = engine.generate(&user, &videos, &index, 20, 0, 1_700_000_000);

    for video in feed.videos {
        println!("Recommended: {}", video.id);
    }

    println!("Next cursor: {:?}", feed.next_cursor);
}
