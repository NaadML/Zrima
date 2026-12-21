from __future__ import annotations

import copy
from typing import Sequence

from ..domain import UserProfile, Video, VideoId
from ..indexing import VideoIndex


class CandidateRetriever:
    @staticmethod
    def retrieve(
        user: UserProfile,
        videos: Sequence[Video],
        video_map: dict[VideoId, Video],
        index: VideoIndex,
    ) -> list[Video]:
        candidates: set[VideoId] = set()

        for tag, weight in user.interests.items():
            if weight < 0.2:
                continue

            ids = index.get_by_tag(tag)
            if ids is not None:
                candidates.update(ids)

        for creator_id in user.followed_creators:
            ids = index.get_by_creator(creator_id)
            if ids is not None:
                candidates.update(ids)

        trending: list[Video] = list(videos)
        trending.sort(key=lambda video: video.views, reverse=True)

        for video in trending[:50]:
            candidates.add(video.id)

        recent: list[Video] = list(videos)
        recent.sort(key=lambda video: video.created_at, reverse=True)

        for video in recent[:30]:
            candidates.add(video.id)

        return [
            copy.deepcopy(video_map[video_id])
            for video_id in candidates
            if video_id not in user.watched_videos
            and video_id not in user.skipped_videos
            and video_id in video_map
        ]
