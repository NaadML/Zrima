from __future__ import annotations

from dataclasses import dataclass
from typing import TypeAlias

VideoId: TypeAlias = str
CreatorId: TypeAlias = str


@dataclass
class Video:
    id: VideoId
    creator_id: CreatorId
    tags: set[str]
    category: str
    views: int
    likes: int
    shares: int
    duration_secs: int
    created_at: int
