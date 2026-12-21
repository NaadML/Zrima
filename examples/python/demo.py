#!/usr/bin/env python3
"""Runnable Zrima Python core demo.

Run from anywhere:
    python examples/python/demo.py
"""

from __future__ import annotations

import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "core"))

from zrima.analytics import FeedMetrics
from zrima.domain import InteractionEvent, Like, Share, UserProfile, Video, View
from zrima.feed import FeedEngine
from zrima.indexing import VideoIndex
from zrima.profiling import ProfileProcessor


def demo_videos() -> list[Video]:
    return [
        Video(
            id="v1",
            creator_id="c1",
            tags={"rust", "programming"},
            category="tech",
            views=5000,
            likes=300,
            shares=40,
            duration_secs=600,
            created_at=1_700_000_000,
        ),
        Video(
            id="v2",
            creator_id="c2",
            tags={"cooking", "recipe"},
            category="food",
            views=1200,
            likes=80,
            shares=5,
            duration_secs=480,
            created_at=1_700_000_100,
        ),
        Video(
            id="v3",
            creator_id="c1",
            tags={"web", "typescript"},
            category="tech",
            views=8000,
            likes=500,
            shares=70,
            duration_secs=720,
            created_at=1_700_000_200,
        ),
        Video(
            id="v4",
            creator_id="c3",
            tags={"rust", "onnx"},
            category="tech",
            views=900,
            likes=120,
            shares=15,
            duration_secs=540,
            created_at=1_700_000_300,
        ),
    ]


def main() -> None:
    now = 1_700_010_000
    videos = demo_videos()
    index = VideoIndex.build(videos)

    user = UserProfile.new("demo-user")
    user.interests["rust"] = 0.6
    user.interests["programming"] = 0.4
    user.followed_creators.add("c2")

    engine = FeedEngine.new()
    page = engine.generate(user, videos, index, limit=2, cursor=0, now=now)

    print("First page:", [video.id for video in page.videos])
    print("Next cursor:", page.next_cursor)

    video = page.videos[0]
    print(f"Score for {video.id}: {engine.ranker.score(user, video, now):.6f}")

    metrics = FeedMetrics()
    metrics.impressions += 1
    metrics.clicks += 1

    for interaction in [
        View(watch_duration_secs=video.duration_secs),
        Like(),
        Share(),
    ]:
        event = InteractionEvent(
            user_id=user.id,
            video_id=video.id,
            interaction=interaction,
            timestamp=now,
        )
        ProfileProcessor.process(user, video, event)
        metrics.record(interaction)

    print("After interactions:", sorted(user.interests.items()))
    print("CTR:", metrics.click_through_rate())


if __name__ == "__main__":
    main()
