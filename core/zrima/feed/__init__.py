from __future__ import annotations

import copy
from dataclasses import dataclass, field
from typing import Sequence

from ..domain import UserProfile, Video, VideoId
from ..indexing import VideoIndex
from ..optimization import FeedOptimizer
from ..ranking import Ranker
from ..retrieval import CandidateRetriever


@dataclass
class FeedPage:
    videos: list[Video]
    next_cursor: int | None


@dataclass
class FeedEngine:
    ranker: Ranker = field(default_factory=Ranker.new)

    @classmethod
    def new(cls) -> "FeedEngine":
        return cls(ranker=Ranker.new())

    def generate(
        self,
        user: UserProfile,
        videos: Sequence[Video],
        index: VideoIndex,
        limit: int,
        cursor: int,
        now: int,
    ) -> FeedPage:
        video_map: dict[VideoId, Video] = {
            video.id: copy.deepcopy(video) for video in videos
        }

        candidates = CandidateRetriever.retrieve(user, videos, video_map, index)

        ranked = self.ranker.rank(user, candidates, now)

        optimized = FeedOptimizer.diversify(ranked, cursor + limit + 20)

        total = len(optimized)

        page_videos: list[Video] = [
            item.video for item in optimized[cursor : cursor + limit]
        ]

        next_cursor = (
            cursor + len(page_videos) if cursor + len(page_videos) < total else None
        )

        return FeedPage(videos=page_videos, next_cursor=next_cursor)
