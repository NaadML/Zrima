import { expect, test } from "bun:test";

import {
  FeedEngine,
  FeedMetrics,
  FeedOptimizer,
  ProfileProcessor,
  Ranker,
  UserProfile,
  VideoIndex,
  ZrimaError,
  generateFeed,
} from "../dist/index.js";

const fixture = await Bun.file(
  new URL("../../../models/conformance.json", import.meta.url),
).json();

type FixtureVideo = {
  id: string;
  creatorId: string;
  tags: string[];
  category: string;
  views: number;
  likes: number;
  shares: number;
  durationSecs: number;
  createdAt: number;
};

function videoFromJson(data: FixtureVideo) {
  return {
    id: data.id,
    creatorId: data.creatorId,
    tags: new Set(data.tags),
    category: data.category,
    views: data.views,
    likes: data.likes,
    shares: data.shares,
    durationSecs: data.durationSecs,
    createdAt: data.createdAt,
  };
}

function userFromJson(data: {
  id: string;
  interests: Record<string, number>;
  followedCreators: string[];
  watchedVideos: string[];
  likedVideos: string[];
  skippedVideos: string[];
}) {
  const user = UserProfile.new(data.id);
  for (const [tag, weight] of Object.entries(data.interests)) {
    user.interests.set(tag, weight);
  }
  for (const creator of data.followedCreators) {
    user.followedCreators.add(creator);
  }
  for (const id of data.watchedVideos) {
    user.watchedVideos.add(id);
  }
  for (const id of data.likedVideos) {
    user.likedVideos.add(id);
  }
  for (const id of data.skippedVideos) {
    user.skippedVideos.add(id);
  }
  return user;
}

const baseUser = userFromJson(fixture.users[0]);
const bulkUser = userFromJson(fixture.users[1]);
const baseVideos = fixture.baseVideos.map(videoFromJson);
const bulkVideos = fixture.bulkVideos.map(videoFromJson);

function sessionOf(ranker: Ranker): unknown {
  return (ranker as unknown as { session: unknown }).session;
}

test("scores match legacy engine", async () => {
  const ranker = await Ranker.create();

  for (const expected of fixture.baseScores) {
    const video = baseVideos.find((item) => item.id === expected.videoId)!;
    const score = await ranker.score(baseUser, video, fixture.now);
    expect(Math.abs(score - expected.score)).toBeLessThan(1e-5);
  }
});

test("bulk scores match legacy engine", async () => {
  const ranker = await Ranker.create();

  for (const expected of fixture.bulkScores) {
    const video = bulkVideos.find((item) => item.id === expected.videoId)!;
    const score = await ranker.score(bulkUser, video, fixture.bulkNow);
    expect(Math.abs(score - expected.score)).toBeLessThan(1e-5);
  }
});

test("ranked order matches legacy engine", async () => {
  const ranker = await Ranker.create();
  const ranked = await ranker.rank(baseUser, baseVideos, fixture.now);

  expect(ranked.map((item) => item.video.id)).toEqual(
    fixture.ranked.map((item: { videoId: string }) => item.videoId),
  );
});

test("optimizer order matches legacy engine", async () => {
  const ranker = await Ranker.create();
  const ranked = await ranker.rank(baseUser, baseVideos, fixture.now);
  const optimized = FeedOptimizer.diversify(ranked, 6);

  expect(optimized.map((item) => item.video.id)).toEqual(
    fixture.optimized.map((item: { videoId: string }) => item.videoId),
  );
});

test("feed pages match legacy engine", async () => {
  const engine = await FeedEngine.create();

  const baseIndex = VideoIndex.build(baseVideos);
  for (const expected of fixture.baseFeeds) {
    const page = await engine.generate(
      baseUser,
      baseVideos,
      baseIndex,
      expected.limit,
      expected.cursor,
      fixture.now,
    );
    expect(page.videos.map((video) => video.id)).toEqual(expected.videoIds);
    expect(page.nextCursor).toBe(expected.nextCursor);
  }

  const bulkIndex = VideoIndex.build(bulkVideos);
  for (const expected of fixture.bulkFeeds) {
    const page = await engine.generate(
      bulkUser,
      bulkVideos,
      bulkIndex,
      expected.limit,
      expected.cursor,
      fixture.bulkNow,
    );
    expect(page.videos.map((video) => video.id)).toEqual(expected.videoIds);
    expect(page.nextCursor).toBe(expected.nextCursor);
  }
});

test("pagination is contiguous and complete", async () => {
  const engine = await FeedEngine.create();
  const index = VideoIndex.build(baseVideos);
  const seen: string[] = [];
  let cursor: number | null = 0;

  while (cursor !== null) {
    const page = await engine.generate(baseUser, baseVideos, index, 3, cursor, fixture.now);
    seen.push(...page.videos.map((video) => video.id));
    cursor = page.nextCursor;
  }

  const expected = fixture.baseFeeds.flatMap(
    (feed: { videoIds: string[] }) => feed.videoIds,
  );
  expect(new Set(seen).size).toBe(seen.length);
  expect(seen).toEqual(expected);
});

test("index matches legacy engine", () => {
  const index = VideoIndex.build(baseVideos);

  for (const [tag, expected] of Object.entries(fixture.tagIndex) as [string, string[]][]) {
    expect([...index.getByTag(tag)].sort()).toEqual([...expected].sort());
  }
  for (const [creator, expected] of Object.entries(fixture.creatorIndex) as [
    string,
    string[],
  ][]) {
    expect([...index.getByCreator(creator)].sort()).toEqual([...expected].sort());
  }
});

test("profile processing matches legacy engine", () => {
  const videos = new Map(baseVideos.map((video) => [video.id, video]));
  const user = UserProfile.new("profile_user");

  for (const event of fixture.profile.events) {
    const interaction =
      event.kind === "view"
        ? { type: "view" as const, watchDurationSecs: event.watchDurationSecs }
        : { type: event.kind };

    ProfileProcessor.process(user, videos.get(event.videoId)!, {
      userId: "profile_user",
      videoId: event.videoId,
      interaction,
      timestamp: fixture.now,
    });
  }

  const expected = fixture.profile.result;
  expect(user.id).toBe(expected.id);
  expect([...user.followedCreators].sort()).toEqual([...expected.followedCreators].sort());
  expect([...user.watchedVideos].sort()).toEqual([...expected.watchedVideos].sort());
  expect([...user.likedVideos].sort()).toEqual([...expected.likedVideos].sort());
  expect([...user.skippedVideos].sort()).toEqual([...expected.skippedVideos].sort());
  expect([...user.interests.keys()].sort()).toEqual(Object.keys(expected.interests).sort());

  for (const [tag, value] of Object.entries(expected.interests) as [string, number][]) {
    expect(Math.abs(user.interests.get(tag)! - value)).toBeLessThan(1e-6);
  }
});

test("metrics match legacy engine", () => {
  const metrics = new FeedMetrics();
  for (const interaction of [
    { type: "view" as const, watchDurationSecs: 10 },
    { type: "view" as const, watchDurationSecs: 20 },
    { type: "like" as const },
    { type: "skip" as const },
    { type: "save" as const },
  ]) {
    metrics.record(interaction);
  }
  metrics.impressions = 100;
  metrics.clicks = 25;

  expect(metrics.impressions).toBe(fixture.metrics.impressions);
  expect(metrics.clicks).toBe(fixture.metrics.clicks);
  expect(metrics.completedViews).toBe(fixture.metrics.completedViews);
  expect(metrics.skips).toBe(fixture.metrics.skips);
  expect(metrics.likes).toBe(fixture.metrics.likes);
  expect(metrics.clickThroughRate()).toBe(fixture.metrics.ctr);
});

test("custom weights and model loading", async () => {
  const defaultRanker = await Ranker.create();
  const customRanker = await Ranker.create({
    weights: {
      interest: 0.1,
      engagement: 0.4,
      popularity: 0.2,
      freshness: 0.05,
      relationship: 0.25,
    },
  });

  const defaultScore = await defaultRanker.score(baseUser, baseVideos[0], fixture.now);
  const customScore = await customRanker.score(baseUser, baseVideos[0], fixture.now);
  expect(customScore).not.toBe(defaultScore);
  expect(Number.isFinite(customScore)).toBe(true);

  let loadError: unknown;
  try {
    await Ranker.create({ modelPath: "/definitely/missing/model.onnx" });
  } catch (error) {
    loadError = error;
  }
  expect(loadError).toBeInstanceOf(ZrimaError);
  expect((loadError as ZrimaError).code).toBe("MODEL_LOAD");
});

test("one-shot generateFeed helper works", async () => {
  const page = await generateFeed({
    user: baseUser,
    videos: baseVideos,
    limit: 3,
    cursor: 0,
    now: fixture.now,
  });

  expect(page.videos.map((video) => video.id)).toEqual(fixture.baseFeeds[0].videoIds);
  expect(page.nextCursor).toBe(fixture.baseFeeds[0].nextCursor);
});

test("rankers and one-shot helpers reuse cached ONNX sessions per model path", async () => {
  const defaultRanker = await Ranker.create();
  const weightedRanker = await Ranker.create({
    weights: { interest: 0.5 },
  });
  const engine = await FeedEngine.create();
  const page = await generateFeed({
    user: baseUser,
    videos: baseVideos,
    limit: 3,
    cursor: 0,
    now: fixture.now,
  });

  expect(sessionOf(defaultRanker)).toBe(sessionOf(weightedRanker));
  expect(sessionOf(defaultRanker)).toBe(sessionOf(engine.ranker));
  expect(page.videos.length).toBe(3);
});
