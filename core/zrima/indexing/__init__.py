from __future__ import annotations

from dataclasses import dataclass, field
from typing import Sequence

from ..domain import CreatorId, Video, VideoId


@dataclass
class VideoIndex:
    tag_index: dict[str, set[VideoId]] = field(default_factory=dict)
    creator_index: dict[CreatorId, set[VideoId]] = field(default_factory=dict)

    @classmethod
    def build(cls, videos: Sequence[Video]) -> "VideoIndex":
        index = cls()

        for video in videos:
            for tag in video.tags:
                index.tag_index.setdefault(tag, set()).add(video.id)

            index.creator_index.setdefault(video.creator_id, set()).add(video.id)

        return index

    def get_by_tag(self, tag: str) -> set[VideoId] | None:
        return self.tag_index.get(tag)

    def get_by_creator(self, creator_id: str) -> set[VideoId] | None:
        return self.creator_index.get(creator_id)
