from __future__ import annotations

from dataclasses import dataclass

from ..domain import Interaction, Like, Skip, View


@dataclass
class FeedMetrics:
    impressions: int = 0
    clicks: int = 0
    completed_views: int = 0
    skips: int = 0
    likes: int = 0

    def record(self, interaction: Interaction) -> None:
        if isinstance(interaction, View):
            self.completed_views += 1
        elif isinstance(interaction, Like):
            self.likes += 1
        elif isinstance(interaction, Skip):
            self.skips += 1

    def click_through_rate(self) -> float:
        if self.impressions == 0:
            return 0.0

        return self.clicks / self.impressions
