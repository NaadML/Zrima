import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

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

const fixture = JSON.parse(
  await readFile(new URL("../../../models/conformance.json", import.meta.url), "utf8"),
);

function videoFromJson(data) {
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

function userFromJson(data) {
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

test("scores match legacy engine", async () => {
  const ranker = await Ranker.create();

  for (const expected of fixture.baseScores) {
    const video = baseVideos.find((item) => item.id === expected.videoId);
    const score = await ranker.score(baseUser, video, fixture.now);
    assert.ok(
      Math.abs(score - expected.score) < 1e-5,
      `${expected.videoId}: ${score} != ${expected.score}`,
    );
  }
});

test("bulk scores match legacy engine", async () => {
  const ranker = await Ranker.create();

  for (const expected of fixture.bulkScores) {
    const video = bulkVideos.find((item) => item.id === expected.videoId);
    const score = await ranker.score(bulkUser, video, fixture.bulkNow);
    assert.ok(
      Math.abs(score - expected.score) < 1e-5,
      `${expected.videoId}: ${score} != ${expected.score}`,
    );
  }
});

test("ranked order matches legacy engine", async () => {
  const ranker = await Ranker.create();
  const ranked = await ranker.rank(baseUser, baseVideos, fixture.now);

  assert.deepEqual(
    ranked.map((item) => item.video.id),
    fixture.ranked.map((item) => item.videoId),
  );
});

test("optimizer order matches legacy engine", async () => {
  const ranker = await Ranker.create();
  const ranked = await ranker.rank(baseUser, baseVideos, fixture.now);
  const optimized = FeedOptimizer.diversify(ranked, 6);

  assert.deepEqual(
    optimized.map((item) => item.video.id),
    fixture.optimized.map((item) => item.videoId),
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
    assert.deepEqual(
      page.videos.map((video) => video.id),
      expected.videoIds,
      `base cursor ${expected.cursor}`,
    );
    assert.equal(page.nextCursor, expected.nextCursor, `base cursor ${expected.cursor}`);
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
    assert.deepEqual(
      page.videos.map((video) => video.id),
      expected.videoIds,
      `bulk cursor ${expected.cursor}`,
    );
    assert.equal(page.nextCursor, expected.nextCursor, `bulk cursor ${expected.cursor}`);
  }
});

test("pagination is contiguous and complete", async () => {
  const engine = await FeedEngine.create();
  const index = VideoIndex.build(baseVideos);
  const seen = [];
  let cursor = 0;

  while (cursor !== null) {
    const page = await engine.generate(baseUser, baseVideos, index, 3, cursor, fixture.now);
    seen.push(...page.videos.map((video) => video.id));
    cursor = page.nextCursor;
  }

  const expected = fixture.baseFeeds.flatMap((feed) => feed.videoIds);
  assert.equal(new Set(seen).size, seen.length);
  assert.deepEqual(seen, expected);
});

test("index matches legacy engine", () => {
  const index = VideoIndex.build(baseVideos);

  for (const [tag, expected] of Object.entries(fixture.tagIndex)) {
    assert.deepEqual([...index.getByTag(tag)].sort(), [...expected].sort(), `tag ${tag}`);
  }
  for (const [creator, expected] of Object.entries(fixture.creatorIndex)) {
    assert.deepEqual(
      [...index.getByCreator(creator)].sort(),
      [...expected].sort(),
      `creator ${creator}`,
    );
  }
});

test("profile processing matches legacy engine", () => {
  const videos = new Map(baseVideos.map((video) => [video.id, video]));
  const user = UserProfile.new("profile_user");

  for (const event of fixture.profile.events) {
    const interaction =
      event.kind === "view"
        ? { type: "view", watchDurationSecs: event.watchDurationSecs }
        : { type: event.kind };

    ProfileProcessor.process(user, videos.get(event.videoId), {
      userId: "profile_user",
      videoId: event.videoId,
      interaction,
      timestamp: fixture.now,
    });
  }

  const expected = fixture.profile.result;
  assert.equal(user.id, expected.id);
  assert.deepEqual([...user.followedCreators].sort(), [...expected.followedCreators].sort());
  assert.deepEqual([...user.watchedVideos].sort(), [...expected.watchedVideos].sort());
  assert.deepEqual([...user.likedVideos].sort(), [...expected.likedVideos].sort());
  assert.deepEqual([...user.skippedVideos].sort(), [...expected.skippedVideos].sort());
  assert.deepEqual([...user.interests.keys()].sort(), Object.keys(expected.interests).sort());

  for (const [tag, value] of Object.entries(expected.interests)) {
    assert.ok(
      Math.abs(user.interests.get(tag) - value) < 1e-6,
      `${tag}: ${user.interests.get(tag)} != ${value}`,
    );
  }
});

test("metrics match legacy engine", () => {
  const metrics = new FeedMetrics();
  for (const interaction of [
    { type: "view", watchDurationSecs: 10 },
    { type: "view", watchDurationSecs: 20 },
    { type: "like" },
    { type: "skip" },
    { type: "save" },
  ]) {
    metrics.record(interaction);
  }
  metrics.impressions = 100;
  metrics.clicks = 25;

  assert.equal(metrics.impressions, fixture.metrics.impressions);
  assert.equal(metrics.clicks, fixture.metrics.clicks);
  assert.equal(metrics.completedViews, fixture.metrics.completedViews);
  assert.equal(metrics.skips, fixture.metrics.skips);
  assert.equal(metrics.likes, fixture.metrics.likes);
  assert.equal(metrics.clickThroughRate(), fixture.metrics.ctr);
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
  assert.notEqual(customScore, defaultScore);
  assert.ok(Number.isFinite(customScore));

  await assert.rejects(
    () => Ranker.create({ modelPath: "/definitely/missing/model.onnx" }),
    (error) => error instanceof ZrimaError && error.code === "MODEL_LOAD",
  );
});

test("one-shot generateFeed helper works", async () => {
  const page = await generateFeed({
    user: baseUser,
    videos: baseVideos,
    limit: 3,
    cursor: 0,
    now: fixture.now,
  });

  assert.deepEqual(
    page.videos.map((video) => video.id),
    fixture.baseFeeds[0].videoIds,
  );
  assert.equal(page.nextCursor, fixture.baseFeeds[0].nextCursor);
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

  assert.equal(defaultRanker.session, weightedRanker.session);
  assert.equal(defaultRanker.session, engine.ranker.session);
  assert.equal(page.videos.length, 3);
});
