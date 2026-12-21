import { cloneVideo, type UserProfile, type Video, type VideoId } from "./domain.js";
import { VideoIndex } from "./indexing.js";
import { FeedOptimizer } from "./optimization.js";
import { Ranker, type RankerOptions } from "./ranking.js";
import { CandidateRetriever } from "./retrieval.js";

export interface FeedPage {
  videos: Video[];
  nextCursor: number | null;
}

export interface FeedEngineOptions extends RankerOptions {}

export class FeedEngine {
  readonly ranker: Ranker;

  private constructor(ranker: Ranker) {
    this.ranker = ranker;
  }

  /** Creates a reusable feed engine backed by a cached per-model session. */
  static async create(options: FeedEngineOptions = {}): Promise<FeedEngine> {
    const ranker = await Ranker.create(options);
    return new FeedEngine(ranker);
  }

  static fromRanker(ranker: Ranker): FeedEngine {
    return new FeedEngine(ranker);
  }

  async generate(
    user: UserProfile,
    videos: readonly Video[],
    index: VideoIndex,
    limit: number,
    cursor: number,
    now: number,
  ): Promise<FeedPage> {
    const videoMap = new Map<VideoId, Video>();
    for (const video of videos) {
      videoMap.set(video.id, cloneVideo(video));
    }

    const candidates = CandidateRetriever.retrieve(user, videos, videoMap, index);
    const ranked = await this.ranker.rank(user, candidates, now);
    const optimized = FeedOptimizer.diversify(ranked, cursor + limit + 20);

    const total = optimized.length;
    const pageVideos = optimized
      .slice(cursor, cursor + limit)
      .map((item) => item.video);

    const nextCursor =
      cursor + pageVideos.length < total ? cursor + pageVideos.length : null;

    return { videos: pageVideos, nextCursor };
  }
}

export interface GenerateFeedInput {
  user: UserProfile;
  videos: readonly Video[];
  index?: VideoIndex;
  limit?: number;
  cursor?: number;
  now?: number;
}

/**
 * Convenience one-shot helper for tools, scripts, and agents. It reuses the
 * cached ONNX Runtime session for the resolved model path; still prefer a
 * long-lived `FeedEngine.create()` to also reuse the compiled index and ranker.
 */
export async function generateFeed(
  input: GenerateFeedInput & FeedEngineOptions,
): Promise<FeedPage> {
  const engine = await FeedEngine.create({
    weights: input.weights,
    modelPath: input.modelPath,
  });
  const index = input.index ?? VideoIndex.build(input.videos);

  return engine.generate(
    input.user,
    input.videos,
    index,
    input.limit ?? 20,
    input.cursor ?? 0,
    input.now ?? Math.floor(Date.now() / 1000),
  );
}
