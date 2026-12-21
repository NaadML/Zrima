use zrima::{
    analytics::FeedMetrics,
    domain::{Interaction, InteractionEvent, UserProfile, Video},
    feed::FeedEngine,
    indexing::VideoIndex,
    profiling::ProfileProcessor,
    ranking::Ranker,
};

fn video(
    id: &str,
    creator_id: &str,
    tags: &[&str],
    category: &str,
    views: u64,
    likes: u64,
    shares: u64,
    duration_secs: u32,
    created_at: i64,
) -> Video {
    Video {
        id: id.into(),
        creator_id: creator_id.into(),
        tags: tags.iter().map(|tag| (*tag).to_string()).collect(),
        category: category.into(),
        views,
        likes,
        shares,
        duration_secs,
        created_at,
    }
}

fn demo_videos() -> Vec<Video> {
    vec![
        video("v1", "c1", &["rust", "programming"], "tech", 5000, 300, 40, 600, 1_700_000_000),
        video("v2", "c2", &["cooking", "recipe"], "food", 1200, 80, 5, 480, 1_700_000_100),
        video("v3", "c1", &["web", "typescript"], "tech", 8000, 500, 70, 720, 1_700_000_200),
        video("v4", "c3", &["rust", "onnx"], "tech", 900, 120, 15, 540, 1_700_000_300),
    ]
}

fn main() {
    let now = 1_700_010_000;
    let videos = demo_videos();
    let index = VideoIndex::build(&videos);

    let mut user = UserProfile::new("demo-user");
    user.interests.insert("rust".into(), 0.6);
    user.interests.insert("programming".into(), 0.4);
    user.followed_creators.insert("c2".into());

    let engine = FeedEngine::new();
    let page = engine.generate(&user, &videos, &index, 2, 0, now);

    let ids: Vec<&str> = page.videos.iter().map(|video| video.id.as_str()).collect();
    println!("First page: {ids:?}");
    println!("Next cursor: {:?}", page.next_cursor);

    let ranker = Ranker::new();
    let video = &page.videos[0];
    println!("Score for {}: {:.6}", video.id, ranker.score(&user, video, now));

    let mut metrics = FeedMetrics::default();
    metrics.impressions += 1;
    metrics.clicks += 1;

    for interaction in [
        Interaction::View {
            watch_duration_secs: video.duration_secs,
        },
        Interaction::Like,
        Interaction::Share,
    ] {
        let event = InteractionEvent {
            user_id: user.id.clone(),
            video_id: video.id.clone(),
            interaction: interaction.clone(),
            timestamp: now,
        };
        ProfileProcessor::process(&mut user, video, &event);
        metrics.record(&interaction);
    }

    let mut interests: Vec<(&String, &f32)> = user.interests.iter().collect();
    interests.sort_by(|a, b| a.0.cmp(b.0));
    println!("After interactions: {interests:?}");
    println!("CTR: {}", metrics.click_through_rate());
}
