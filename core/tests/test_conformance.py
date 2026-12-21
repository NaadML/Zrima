from __future__ import annotations

import copy

from zrima.analytics import FeedMetrics
from zrima.domain import (
    Dislike,
    InteractionEvent,
    Like,
    Save,
    Share,
    Skip,
    UserProfile,
    Video,
    View,
)
from zrima.feed import FeedEngine
from zrima.indexing import VideoIndex
from zrima.optimization import FeedOptimizer
from zrima.profiling import ProfileProcessor
from zrima.ranking import Ranker


def video_from_json(data: dict) -> Video:
    return Video(
        id=data["id"],
        creator_id=data["creatorId"],
        tags=set(data["tags"]),
        category=data["category"],
        views=data["views"],
        likes=data["likes"],
        shares=data["shares"],
        duration_secs=data["durationSecs"],
        created_at=data["createdAt"],
    )


def user_from_json(data: dict) -> UserProfile:
    return UserProfile(
        id=data["id"],
        interests=dict(data["interests"]),
        followed_creators=set(data["followedCreators"]),
        watched_videos=set(data["watchedVideos"]),
        liked_videos=set(data["likedVideos"]),
        skipped_videos=set(data["skippedVideos"]),
    )


def test_ranker_scores_match_legacy_engine(fixture):
    user = user_from_json(fixture["users"][0])
    videos = [video_from_json(v) for v in fixture["baseVideos"]]
    ranker = Ranker.new()

    for expected in fixture["baseScores"]:
        video = next(v for v in videos if v.id == expected["videoId"])
        score = ranker.score(user, video, fixture["now"])
        assert abs(score - expected["score"]) < 1e-6


def test_bulk_ranker_scores_match_legacy_engine(fixture):
    user = user_from_json(fixture["users"][1])
    videos = [video_from_json(v) for v in fixture["bulkVideos"]]
    ranker = Ranker.new()

    for expected in fixture["bulkScores"]:
        video = next(v for v in videos if v.id == expected["videoId"])
        score = ranker.score(user, video, fixture["bulkNow"])
        assert abs(score - expected["score"]) < 1e-6


def test_ranked_order_matches_legacy_engine(fixture):
    user = user_from_json(fixture["users"][0])
    videos = [video_from_json(v) for v in fixture["baseVideos"]]
    ranked = Ranker.new().rank(user, videos, fixture["now"])

    assert [item.video.id for item in ranked] == [r["videoId"] for r in fixture["ranked"]]


def test_optimizer_order_matches_legacy_engine(fixture):
    user = user_from_json(fixture["users"][0])
    videos = [video_from_json(v) for v in fixture["baseVideos"]]
    ranked = Ranker.new().rank(user, videos, fixture["now"])
    optimized = FeedOptimizer.diversify(ranked, 6)

    assert [item.video.id for item in optimized] == [
        r["videoId"] for r in fixture["optimized"]
    ]


def feed_signature(page):
    return [v.id for v in page.videos], page.next_cursor


def test_base_feed_pages_match_legacy_engine(fixture):
    user = user_from_json(fixture["users"][0])
    videos = [video_from_json(v) for v in fixture["baseVideos"]]
    index = VideoIndex.build(videos)
    engine = FeedEngine.new()

    for expected in fixture["baseFeeds"]:
        page = engine.generate(
            user, videos, index, expected["limit"], expected["cursor"], fixture["now"]
        )
        assert feed_signature(page) == (expected["videoIds"], expected["nextCursor"])


def test_bulk_feed_pages_match_legacy_engine(fixture):
    user = user_from_json(fixture["users"][1])
    videos = [video_from_json(v) for v in fixture["bulkVideos"]]
    index = VideoIndex.build(videos)
    engine = FeedEngine.new()

    for expected in fixture["bulkFeeds"]:
        page = engine.generate(
            user, videos, index, expected["limit"], expected["cursor"], fixture["bulkNow"]
        )
        assert feed_signature(page) == (expected["videoIds"], expected["nextCursor"])


def test_base_feed_pagination_is_contiguous_and_complete(fixture):
    user = user_from_json(fixture["users"][0])
    videos = [video_from_json(v) for v in fixture["baseVideos"]]
    index = VideoIndex.build(videos)
    engine = FeedEngine.new()

    seen: list[str] = []
    cursor = 0
    while cursor is not None:
        page = engine.generate(user, videos, index, 3, cursor, fixture["now"])
        seen.extend(v.id for v in page.videos)
        cursor = page.next_cursor

    expected = [video_id for feed in fixture["baseFeeds"] for video_id in feed["videoIds"]]
    assert len(seen) == len(set(seen))
    assert seen == expected


def test_index_entries_match_legacy_engine(fixture):
    videos = [video_from_json(v) for v in fixture["baseVideos"]]
    index = VideoIndex.build(videos)

    assert {k: sorted(v) for k, v in index.tag_index.items()} == fixture["tagIndex"]
    assert {
        k: sorted(v) for k, v in index.creator_index.items()
    } == fixture["creatorIndex"]


def test_profile_processing_matches_legacy_engine(fixture):
    videos = {v["id"]: video_from_json(v) for v in fixture["baseVideos"]}
    user = UserProfile.new("profile_user")

    for event_data in fixture["profile"]["events"]:
        kind = event_data["kind"]
        if kind == "view":
            interaction = View(watch_duration_secs=event_data["watchDurationSecs"])
        elif kind == "like":
            interaction = Like()
        elif kind == "share":
            interaction = Share()
        elif kind == "save":
            interaction = Save()
        elif kind == "skip":
            interaction = Skip()
        elif kind == "dislike":
            interaction = Dislike()
        else:
            raise AssertionError(f"unknown event kind: {kind}")

        event = InteractionEvent(
            user_id="profile_user",
            video_id=event_data["videoId"],
            interaction=interaction,
            timestamp=fixture["now"],
        )
        ProfileProcessor.process(user, videos[event_data["videoId"]], event)

    expected = fixture["profile"]["result"]
    assert user.id == expected["id"]
    assert user.followed_creators == set(expected["followedCreators"])
    assert user.watched_videos == set(expected["watchedVideos"])
    assert user.liked_videos == set(expected["likedVideos"])
    assert user.skipped_videos == set(expected["skippedVideos"])
    assert set(user.interests) == set(expected["interests"])
    for tag, value in expected["interests"].items():
        assert abs(user.interests[tag] - value) < 1e-6


def test_analytics_metrics_match_legacy_engine(fixture):
    metrics = FeedMetrics()
    for interaction in [
        View(watch_duration_secs=10),
        View(watch_duration_secs=20),
        Like(),
        Skip(),
        Save(),
    ]:
        metrics.record(interaction)
    metrics.impressions = 100
    metrics.clicks = 25

    assert metrics.impressions == fixture["metrics"]["impressions"]
    assert metrics.clicks == fixture["metrics"]["clicks"]
    assert metrics.completed_views == fixture["metrics"]["completedViews"]
    assert metrics.skips == fixture["metrics"]["skips"]
    assert metrics.likes == fixture["metrics"]["likes"]
    assert metrics.click_through_rate() == fixture["metrics"]["ctr"]


def test_feed_does_not_mutate_catalog(fixture):
    user = user_from_json(fixture["users"][0])
    videos = [video_from_json(v) for v in fixture["baseVideos"]]
    before = copy.deepcopy(videos)
    index = VideoIndex.build(videos)

    FeedEngine.new().generate(user, videos, index, 20, 0, fixture["now"])

    assert videos == before
