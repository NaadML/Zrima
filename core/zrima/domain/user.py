from __future__ import annotations

from dataclasses import dataclass, field
from typing import TypeAlias

from .video import CreatorId, VideoId

UserId: TypeAlias = str


@dataclass
class UserProfile:
    id: UserId
    interests: dict[str, float] = field(default_factory=dict)
    followed_creators: set[CreatorId] = field(default_factory=set)
    watched_videos: set[VideoId] = field(default_factory=set)
    liked_videos: set[VideoId] = field(default_factory=set)
    skipped_videos: set[VideoId] = field(default_factory=set)

    @classmethod
    def new(cls, id: str) -> "UserProfile":
        return cls(
            id=id,
            interests={},
            followed_creators=set(),
            watched_videos=set(),
            liked_videos=set(),
            skipped_videos=set(),
        )
