use std::collections::{HashMap, HashSet};

use serde::Deserialize;
use zrima::{
    analytics::FeedMetrics,
    domain::{Interaction, InteractionEvent, UserProfile, Video},
    error::ZrimaError,
    feed::FeedEngine,
    indexing::VideoIndex,
    optimization::FeedOptimizer,
    profiling::ProfileProcessor,
    ranking::{Ranker, Weights},
};

const FIXTURE: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../models/conformance.json"
));

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Fixture {
    now: i64,
    bulk_now: i64,
    users: Vec<FixtureUser>,
    base_videos: Vec<FixtureVideo>,
    bulk_videos: Vec<FixtureVideo>,
    base_scores: Vec<ScoreEntry>,
    bulk_scores: Vec<ScoreEntry>,
    ranked: Vec<ScoreEntry>,
    optimized: Vec<ScoreEntry>,
    base_feeds: Vec<FeedEntry>,
    bulk_feeds: Vec<FeedEntry>,
    tag_index: HashMap<String, Vec<String>>,
    creator_index: HashMap<String, Vec<String>>,
    profile: ProfileFixture,
    metrics: MetricsFixture,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FixtureUser {
    id: String,
    interests: HashMap<String, f32>,
    followed_creators: Vec<String>,
    watched_videos: Vec<String>,
    liked_videos: Vec<String>,
    skipped_videos: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FixtureVideo {
    id: String,
    creator_id: String,
    tags: Vec<String>,
    category: String,
    views: u64,
    likes: u64,
    shares: u64,
    duration_secs: u32,
    created_at: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ScoreEntry {
    video_id: String,
    score: f32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FeedEntry {
    limit: usize,
    cursor: usize,
    video_ids: Vec<String>,
    next_cursor: Option<usize>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProfileFixture {
    events: Vec<ProfileEvent>,
    result: FixtureUser,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProfileEvent {
    video_id: String,
    kind: String,
    watch_duration_secs: Option<u32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct MetricsFixture {
    impressions: u64,
    clicks: u64,
    completed_views: u64,
    skips: u64,
    likes: u64,
    ctr: f32,
}

fn fixture() -> Fixture {
    serde_json::from_str(FIXTURE).expect("fixture parses")
}

fn video_from_json(data: &FixtureVideo) -> Video {
    Video {
        id: data.id.clone(),
        creator_id: data.creator_id.clone(),
        tags: data.tags.iter().cloned().collect(),
        category: data.category.clone(),
        views: data.views,
        likes: data.likes,
        shares: data.shares,
        duration_secs: data.duration_secs,
        created_at: data.created_at,
    }
}

fn user_from_json(data: &FixtureUser) -> UserProfile {
    UserProfile {
        id: data.id.clone(),
        interests: data.interests.clone(),
        followed_creators: data.followed_creators.iter().cloned().collect(),
        watched_videos: data.watched_videos.iter().cloned().collect(),
        liked_videos: data.liked_videos.iter().cloned().collect(),
        skipped_videos: data.skipped_videos.iter().cloned().collect(),
    }
}

fn page_ids(engine: &FeedEngine, user: &UserProfile, videos: &[Video], entry: &FeedEntry, now: i64) {
    let index = VideoIndex::build(videos);
    let page = engine.generate(user, videos, &index, entry.limit, entry.cursor, now);
    let ids: Vec<String> = page.videos.iter().map(|video| video.id.clone()).collect();

    assert_eq!(ids, entry.video_ids, "cursor {}", entry.cursor);
    assert_eq!(page.next_cursor, entry.next_cursor, "cursor {}", entry.cursor);
}

#[test]
fn scores_match_legacy_engine() {
    let fixture = fixture();
    let user = user_from_json(&fixture.users[0]);
    let videos: Vec<Video> = fixture.base_videos.iter().map(video_from_json).collect();
    let ranker = Ranker::new();

    for expected in &fixture.base_scores {
        let video = videos.iter().find(|video| video.id == expected.video_id).unwrap();
        let score = ranker.score(&user, video, fixture.now);
        assert!(
            (score - expected.score).abs() < 1e-5,
            "{}: {} != {}",
            expected.video_id,
            score,
            expected.score
        );
    }
}

#[test]
fn bulk_scores_match_legacy_engine() {
    let fixture = fixture();
    let user = user_from_json(&fixture.users[1]);
    let videos: Vec<Video> = fixture.bulk_videos.iter().map(video_from_json).collect();
    let ranker = Ranker::new();

    for expected in &fixture.bulk_scores {
        let video = videos.iter().find(|video| video.id == expected.video_id).unwrap();
        let score = ranker.score(&user, video, fixture.bulk_now);
        assert!(
            (score - expected.score).abs() < 1e-5,
            "{}: {} != {}",
            expected.video_id,
            score,
            expected.score
        );
    }
}

#[test]
fn ranked_order_matches_legacy_engine() {
    let fixture = fixture();
    let user = user_from_json(&fixture.users[0]);
    let videos: Vec<Video> = fixture.base_videos.iter().map(video_from_json).collect();
    let ranked = Ranker::new().rank(&user, videos, fixture.now);
    let ids: Vec<String> = ranked.iter().map(|item| item.video.id.clone()).collect();

    assert_eq!(
        ids,
        fixture.ranked.iter().map(|entry| entry.video_id.clone()).collect::<Vec<_>>()
    );
}

#[test]
fn optimizer_order_matches_legacy_engine() {
    let fixture = fixture();
    let user = user_from_json(&fixture.users[0]);
    let videos: Vec<Video> = fixture.base_videos.iter().map(video_from_json).collect();
    let ranked = Ranker::new().rank(&user, videos, fixture.now);
    let optimized = FeedOptimizer::diversify(ranked, 6);
    let ids: Vec<String> = optimized.iter().map(|item| item.video.id.clone()).collect();

    assert_eq!(
        ids,
        fixture
            .optimized
            .iter()
            .map(|entry| entry.video_id.clone())
            .collect::<Vec<_>>()
    );
}

#[test]
fn feed_pages_match_legacy_engine() {
    let fixture = fixture();
    let engine = FeedEngine::new();

    let base_user = user_from_json(&fixture.users[0]);
    let base_videos: Vec<Video> = fixture.base_videos.iter().map(video_from_json).collect();
    for entry in &fixture.base_feeds {
        page_ids(&engine, &base_user, &base_videos, entry, fixture.now);
    }

    let bulk_user = user_from_json(&fixture.users[1]);
    let bulk_videos: Vec<Video> = fixture.bulk_videos.iter().map(video_from_json).collect();
    for entry in &fixture.bulk_feeds {
        page_ids(&engine, &bulk_user, &bulk_videos, entry, fixture.bulk_now);
    }
}

#[test]
fn pagination_is_contiguous_and_complete() {
    let fixture = fixture();
    let user = user_from_json(&fixture.users[0]);
    let videos: Vec<Video> = fixture.base_videos.iter().map(video_from_json).collect();
    let index = VideoIndex::build(&videos);
    let engine = FeedEngine::new();
    let mut seen = Vec::new();
    let mut cursor = Some(0usize);

    while let Some(position) = cursor {
        let page = engine.generate(&user, &videos, &index, 3, position, fixture.now);
        seen.extend(page.videos.iter().map(|video| video.id.clone()));
        cursor = page.next_cursor;
    }

    let expected: Vec<String> = fixture
        .base_feeds
        .iter()
        .flat_map(|entry| entry.video_ids.clone())
        .collect();
    let unique: HashSet<&String> = seen.iter().collect();

    assert_eq!(seen.len(), unique.len());
    assert_eq!(seen, expected);
}

#[test]
fn index_matches_legacy_engine() {
    let fixture = fixture();
    let videos: Vec<Video> = fixture.base_videos.iter().map(video_from_json).collect();
    let index = VideoIndex::build(&videos);

    for (tag, expected) in &fixture.tag_index {
        let mut actual: Vec<String> = index.get_by_tag(tag).unwrap().iter().cloned().collect();
        actual.sort();
        let mut expected = expected.clone();
        expected.sort();
        assert_eq!(actual, expected, "tag {tag}");
    }

    for (creator, expected) in &fixture.creator_index {
        let mut actual: Vec<String> = index
            .get_by_creator(creator)
            .unwrap()
            .iter()
            .cloned()
            .collect();
        actual.sort();
        let mut expected = expected.clone();
        expected.sort();
        assert_eq!(actual, expected, "creator {creator}");
    }
}

#[test]
fn profile_processing_matches_legacy_engine() {
    let fixture = fixture();
    let videos: HashMap<String, Video> = fixture
        .base_videos
        .iter()
        .map(|data| (data.id.clone(), video_from_json(data)))
        .collect();
    let mut user = UserProfile::new("profile_user");

    for event in &fixture.profile.events {
        let interaction = match event.kind.as_str() {
            "view" => Interaction::View {
                watch_duration_secs: event.watch_duration_secs.unwrap(),
            },
            "like" => Interaction::Like,
            "share" => Interaction::Share,
            "save" => Interaction::Save,
            "skip" => Interaction::Skip,
            "dislike" => Interaction::Dislike,
            other => panic!("unknown event kind {other}"),
        };
        let event = InteractionEvent {
            user_id: "profile_user".into(),
            video_id: event.video_id.clone(),
            interaction,
            timestamp: fixture.now,
        };
        ProfileProcessor::process(&mut user, &videos[&event.video_id], &event);
    }

    let expected = &fixture.profile.result;
    assert_eq!(user.id, expected.id);
    assert_eq!(
        user.followed_creators,
        expected.followed_creators.iter().cloned().collect::<HashSet<_>>()
    );
    assert_eq!(
        user.watched_videos,
        expected.watched_videos.iter().cloned().collect::<HashSet<_>>()
    );
    assert_eq!(
        user.liked_videos,
        expected.liked_videos.iter().cloned().collect::<HashSet<_>>()
    );
    assert_eq!(
        user.skipped_videos,
        expected.skipped_videos.iter().cloned().collect::<HashSet<_>>()
    );
    assert_eq!(
        user.interests.keys().cloned().collect::<HashSet<_>>(),
        expected.interests.keys().cloned().collect::<HashSet<_>>()
    );
    for (tag, value) in &expected.interests {
        assert!(
            (user.interests[tag] - value).abs() < 1e-6,
            "tag {tag}: {} != {}",
            user.interests[tag],
            value
        );
    }
}

#[test]
fn metrics_match_legacy_engine() {
    let fixture = fixture();
    let mut metrics = FeedMetrics::default();

    for interaction in [
        Interaction::View {
            watch_duration_secs: 10,
        },
        Interaction::View {
            watch_duration_secs: 20,
        },
        Interaction::Like,
        Interaction::Skip,
        Interaction::Save,
    ] {
        metrics.record(&interaction);
    }
    metrics.impressions = 100;
    metrics.clicks = 25;

    assert_eq!(metrics.impressions, fixture.metrics.impressions);
    assert_eq!(metrics.clicks, fixture.metrics.clicks);
    assert_eq!(metrics.completed_views, fixture.metrics.completed_views);
    assert_eq!(metrics.skips, fixture.metrics.skips);
    assert_eq!(metrics.likes, fixture.metrics.likes);
    assert_eq!(metrics.click_through_rate(), fixture.metrics.ctr);
}

#[test]
fn custom_model_loading_and_weights() {
    let fixture = fixture();
    let user = user_from_json(&fixture.users[0]);
    let videos: Vec<Video> = fixture.base_videos.iter().map(video_from_json).collect();
    let weights = Weights {
        interest: 0.1,
        engagement: 0.4,
        popularity: 0.2,
        freshness: 0.05,
        relationship: 0.25,
    };
    let ranker = Ranker::with_weights(weights);
    let default_ranker = Ranker::new();

    let custom_score = ranker.score(&user, &videos[0], fixture.now);
    let default_score = default_ranker.score(&user, &videos[0], fixture.now);
    assert!(custom_score.is_finite());
    assert_ne!(custom_score, default_score);

    let invalid = Ranker::from_model_bytes(b"not an onnx model", Weights::default());
    assert!(matches!(invalid, Err(ZrimaError::ModelLoad(_))));
}

#[test]
fn shared_session_supports_concurrent_rankers_and_engines() {
    let fixture = fixture();
    let user = user_from_json(&fixture.users[0]);
    let videos: Vec<Video> = fixture.base_videos.iter().map(video_from_json).collect();
    let expected = Ranker::new().score(&user, &videos[0], fixture.now);

    let handles: Vec<_> = (0..4)
        .map(|_| {
            let user = user.clone();
            let video = videos[0].clone();
            let now = fixture.now;
            std::thread::spawn(move || {
                let ranker = Ranker::new();
                ranker.score(&user, &video, now)
            })
        })
        .collect();

    for handle in handles {
        let score = handle.join().expect("worker thread panicked");
        assert!((score - expected).abs() < 1e-6);
    }

    let engine = FeedEngine::new().clone();
    let index = VideoIndex::build(&videos);
    let page = engine.generate(&user, &videos, &index, 3, 0, fixture.now);
    assert_eq!(page.videos.len(), 3);
}
