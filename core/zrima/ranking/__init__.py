from __future__ import annotations

import math
from dataclasses import dataclass, field
from typing import Sequence

from ..domain import UserProfile, Video


@dataclass
class Weights:
    interest: float = 0.35
    engagement: float = 0.25
    popularity: float = 0.10
    freshness: float = 0.15
    relationship: float = 0.15


@dataclass
class ScoredVideo:
    video: Video
    score: float


@dataclass
class Ranker:
    weights: Weights = field(default_factory=Weights)

    @classmethod
    def new(cls) -> "Ranker":
        return cls(weights=Weights())

    def score(self, user: UserProfile, video: Video, now: int) -> float:
        interest = (
            sum(user.interests.get(tag, 0.0) for tag in video.tags)
            / max(len(video.tags), 1)
        )

        engagement = (video.likes + video.shares * 2) / (video.views + 10.0)

        popularity = math.log1p(video.views) / 20.0

        age_hours = max(now - video.created_at, 0) / 3600.0

        freshness = math.exp(-age_hours / 72.0)

        relationship = 1.0 if video.creator_id in user.followed_creators else 0.0

        return (
            interest * self.weights.interest
            + min(max(engagement, 0.0), 1.0) * self.weights.engagement
            + min(max(popularity, 0.0), 1.0) * self.weights.popularity
            + freshness * self.weights.freshness
            + relationship * self.weights.relationship
        )

    def rank(self, user: UserProfile, videos: Sequence[Video], now: int) -> list[ScoredVideo]:
        scored = [
            ScoredVideo(video=video, score=self.score(user, video, now))
            for video in videos
        ]

        scored.sort(key=lambda item: item.score, reverse=True)

        return scored
