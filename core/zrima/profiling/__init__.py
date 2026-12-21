from __future__ import annotations

from ..domain import (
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


class ProfileProcessor:
    @staticmethod
    def process(user: UserProfile, video: Video, event: InteractionEvent) -> None:
        interaction = event.interaction

        if isinstance(interaction, View):
            completion = interaction.watch_duration_secs / max(video.duration_secs, 1)

            if completion >= 0.9:
                weight = 3.0
            elif completion >= 0.5:
                weight = 1.5
            else:
                weight = 0.3
        elif isinstance(interaction, Like):
            user.liked_videos.add(video.id)
            weight = 4.0
        elif isinstance(interaction, Share):
            weight = 5.0
        elif isinstance(interaction, Save):
            weight = 4.0
        elif isinstance(interaction, Skip):
            user.skipped_videos.add(video.id)
            weight = -3.0
        elif isinstance(interaction, Dislike):
            weight = -5.0
        else:
            raise TypeError(f"unsupported interaction: {interaction!r}")

        user.watched_videos.add(video.id)

        for tag in video.tags:
            interest = user.interests.get(tag, 0.0)

            interest = min(max(interest + weight * 0.05, 0.0), 1.0)
            user.interests[tag] = interest
