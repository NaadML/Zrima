from __future__ import annotations

from ..ranking import ScoredVideo


class FeedOptimizer:
    @staticmethod
    def diversify(videos: list[ScoredVideo], limit: int) -> list[ScoredVideo]:
        remaining = list(videos)
        result: list[ScoredVideo] = []

        creator_counts: dict[str, int] = {}

        while len(result) < limit and remaining:
            best_index = 0
            best_score = float("-inf")

            for i, item in enumerate(remaining):
                count = creator_counts.get(item.video.creator_id, 0)

                penalty = count * 0.15

                adjusted_score = item.score - penalty

                if adjusted_score > best_score:
                    best_score = adjusted_score
                    best_index = i

            selected = remaining.pop(best_index)

            creator_counts[selected.video.creator_id] = (
                creator_counts.get(selected.video.creator_id, 0) + 1
            )

            result.append(selected)

        return result
