import { existsSync } from "node:fs";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { InferenceSession, Tensor } from "onnxruntime-node";

import type { UserProfile, Video } from "./domain.js";
import { ZrimaError } from "./errors.js";

export interface Weights {
  interest: number;
  engagement: number;
  popularity: number;
  freshness: number;
  relationship: number;
}

export const DEFAULT_WEIGHTS: Weights = {
  interest: 0.35,
  engagement: 0.25,
  popularity: 0.1,
  freshness: 0.15,
  relationship: 0.15,
};

export interface ScoredVideo {
  video: Video;
  score: number;
}

export interface RankerOptions {
  weights?: Partial<Weights>;
  /** Overrides the bundled ONNX model (useful for tests/custom models). */
  modelPath?: string;
}

const INPUT_NAMES = [
  "tag_interest",
  "tag_mask",
  "views",
  "likes",
  "shares",
  "age_secs",
  "relationship",
  "weights",
] as const;

/** Resolves the bundled ONNX model path, or `ZRIMA_MODEL_PATH` when set. */
export function defaultModelPath(): string {
  const fromEnv = process.env.ZRIMA_MODEL_PATH;
  if (fromEnv) {
    return fromEnv;
  }

  const bundled = fileURLToPath(new URL("../models/zrima-scoring.onnx", import.meta.url));
  if (existsSync(bundled)) {
    return bundled;
  }

  const monorepoFallback = fileURLToPath(
    new URL("../../../models/zrima-scoring.onnx", import.meta.url),
  );
  if (existsSync(monorepoFallback)) {
    return monorepoFallback;
  }

  return bundled;
}

const sessions = new Map<string, Promise<InferenceSession>>();

async function loadSession(modelPath: string): Promise<InferenceSession> {
  const resolvedPath = resolve(modelPath);
  const existing = sessions.get(resolvedPath);
  if (existing) {
    return existing;
  }

  let pending: Promise<InferenceSession>;
  try {
    pending = InferenceSession.create(resolvedPath, {
      executionProviders: ["cpu"],
    });
  } catch (cause) {
    throw new ZrimaError("MODEL_LOAD", `failed to load ONNX model at ${modelPath}`, {
      cause,
    });
  }

  const cached = pending.catch((cause) => {
    sessions.delete(resolvedPath);
    throw new ZrimaError("MODEL_LOAD", `failed to load ONNX model at ${modelPath}`, {
      cause,
    });
  });
  sessions.set(resolvedPath, cached);
  return cached;
}

function resolveWeights(partial?: Partial<Weights>): Weights {
  return {
    interest: partial?.interest ?? DEFAULT_WEIGHTS.interest,
    engagement: partial?.engagement ?? DEFAULT_WEIGHTS.engagement,
    popularity: partial?.popularity ?? DEFAULT_WEIGHTS.popularity,
    freshness: partial?.freshness ?? DEFAULT_WEIGHTS.freshness,
    relationship: partial?.relationship ?? DEFAULT_WEIGHTS.relationship,
  };
}

/**
 * Scores candidate videos with the ONNX model.
 *
 * `Ranker.create()` resolves the model path and reuses a cached ONNX Runtime
 * session for that path; custom weights are passed as tensor input and do not
 * rebuild the session. Reuse the ranker or engine instance for many requests.
 */
export class Ranker {
  readonly weights: Weights;
  readonly modelPath: string;
  private readonly session: InferenceSession;

  private constructor(session: InferenceSession, weights: Weights, modelPath: string) {
    this.session = session;
    this.weights = weights;
    this.modelPath = modelPath;
  }

  static async create(options: RankerOptions = {}): Promise<Ranker> {
    const modelPath = options.modelPath ?? defaultModelPath();
    const weights = resolveWeights(options.weights);
    const session = await loadSession(modelPath);

    return new Ranker(session, weights, modelPath);
  }

  static async createFromBytes(
    modelBytes: Uint8Array,
    options: Omit<RankerOptions, "modelPath"> = {},
  ): Promise<Ranker> {
    const weights = resolveWeights(options.weights);
    let session: InferenceSession;

    try {
      session = await InferenceSession.create(Buffer.from(modelBytes), {
        executionProviders: ["cpu"],
      });
    } catch (cause) {
      throw new ZrimaError("MODEL_LOAD", "failed to load ONNX model bytes", { cause });
    }

    return new Ranker(session, weights, "<memory>");
  }

  async score(user: UserProfile, video: Video, now: number): Promise<number> {
    const scores = await this.scoreBatch(user, [video], now);
    return scores[0] ?? 0;
  }

  async scoreBatch(
    user: UserProfile,
    videos: readonly Video[],
    now: number,
  ): Promise<number[]> {
    if (videos.length === 0) {
      return [];
    }

    const batch = videos.length;
    let maxTags = 1;
    for (const video of videos) {
      if (video.tags.size > maxTags) {
        maxTags = video.tags.size;
      }
    }

    const tagInterest = new Float32Array(batch * maxTags);
    const tagMask = new Float32Array(batch * maxTags);
    const views = new Float32Array(batch);
    const likes = new Float32Array(batch);
    const shares = new Float32Array(batch);
    const ageSecs = new Float32Array(batch);
    const relationship = new Float32Array(batch);

    for (let i = 0; i < batch; i += 1) {
      const video = videos[i];
      let j = 0;
      for (const tag of video.tags) {
        tagInterest[i * maxTags + j] = user.interests.get(tag) ?? 0;
        tagMask[i * maxTags + j] = 1;
        j += 1;
      }

      views[i] = video.views;
      likes[i] = video.likes;
      shares[i] = video.shares;
      ageSecs[i] = now - video.createdAt;
      relationship[i] = user.followedCreators.has(video.creatorId) ? 1 : 0;
    }

    const weights = new Float32Array([
      this.weights.interest,
      this.weights.engagement,
      this.weights.popularity,
      this.weights.freshness,
      this.weights.relationship,
    ]);

    const feeds: Record<string, Tensor> = {
      tag_interest: new Tensor("float32", tagInterest, [batch, maxTags]),
      tag_mask: new Tensor("float32", tagMask, [batch, maxTags]),
      views: new Tensor("float32", views, [batch]),
      likes: new Tensor("float32", likes, [batch]),
      shares: new Tensor("float32", shares, [batch]),
      age_secs: new Tensor("float32", ageSecs, [batch]),
      relationship: new Tensor("float32", relationship, [batch]),
      weights: new Tensor("float32", weights, [5]),
    };

    for (const name of INPUT_NAMES) {
      if (!feeds[name]) {
        throw new ZrimaError("INFERENCE", `missing input tensor ${name}`);
      }
    }

    let results: InferenceSession.ReturnType;
    try {
      results = await this.session.run(feeds);
    } catch (cause) {
      throw new ZrimaError("INFERENCE", "ONNX Runtime scoring failed", { cause });
    }

    const output = results.score;
    if (!output) {
      throw new ZrimaError("INFERENCE", "model returned no score output");
    }

    const data = output.data as Float32Array;
    return Array.from(data);
  }

  async rank(
    user: UserProfile,
    videos: readonly Video[],
    now: number,
  ): Promise<ScoredVideo[]> {
    if (videos.length === 0) {
      return [];
    }

    const scores = await this.scoreBatch(user, videos, now);
    const scored: ScoredVideo[] = videos.map((video, index) => ({
      video,
      score: scores[index],
    }));

    scored.sort((a, b) => b.score - a.score);
    return scored;
  }
}
