import type { ScoredVideo } from "./ranking.js";

export class FeedOptimizer {
  static diversify(videos: readonly ScoredVideo[], limit: number): ScoredVideo[] {
    const remaining = [...videos];
    const result: ScoredVideo[] = [];
    const creatorCounts = new Map<string, number>();

    while (result.length < limit && remaining.length > 0) {
      let bestIndex = 0;
      let bestScore = Number.NEGATIVE_INFINITY;

      for (let i = 0; i < remaining.length; i += 1) {
        const item = remaining[i];
        const count = creatorCounts.get(item.video.creatorId) ?? 0;

        const penalty = Math.fround(count * 0.15);
        const adjustedScore = Math.fround(item.score - penalty);

        if (adjustedScore > bestScore) {
          bestScore = adjustedScore;
          bestIndex = i;
        }
      }

      const [selected] = remaining.splice(bestIndex, 1);
      creatorCounts.set(
        selected.video.creatorId,
        (creatorCounts.get(selected.video.creatorId) ?? 0) + 1,
      );
      result.push(selected);
    }

    return result;
  }
}
