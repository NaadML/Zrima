import {
  FeedEngine,
  FeedMetrics,
  ProfileProcessor,
  Ranker,
  UserProfile,
  VideoIndex,
  type Video,
} from "@zrima/sdk";

function video(
  id: string,
  creatorId: string,
  tags: string[],
  category: string,
  views: number,
  likes: number,
  shares: number,
  durationSecs: number,
  createdAt: number,
): Video {
  return {
    id,
    creatorId,
    tags: new Set(tags),
    category,
    views,
    likes,
    shares,
    durationSecs,
    createdAt,
  };
}

function demoVideos(): Video[] {
  return [
    video("v1", "c1", ["rust", "programming"], "tech", 5000, 300, 40, 600, 1_700_000_000),
    video("v2", "c2", ["cooking", "recipe"], "food", 1200, 80, 5, 480, 1_700_000_100),
    video("v3", "c1", ["web", "typescript"], "tech", 8000, 500, 70, 720, 1_700_000_200),
    video("v4", "c3", ["rust", "onnx"], "tech", 900, 120, 15, 540, 1_700_000_300),
  ];
}

const now = 1_700_010_000;
const videos = demoVideos();
const index = VideoIndex.build(videos);

const user = UserProfile.new("demo-user");
user.interests.set("rust", 0.6);
user.interests.set("programming", 0.4);
user.followedCreators.add("c2");

const engine = await FeedEngine.create();
const page = await engine.generate(user, videos, index, 2, 0, now);

console.log("First page:", JSON.stringify(page.videos.map((item) => item.id)));
console.log("Next cursor:", page.nextCursor);

const ranker = await Ranker.create();
const top = page.videos[0];
console.log(`Score for ${top.id}: ${(await ranker.score(user, top, now)).toFixed(6)}`);

const metrics = new FeedMetrics();
metrics.impressions += 1;
metrics.clicks += 1;

for (const interaction of [
  { type: "view" as const, watchDurationSecs: top.durationSecs },
  { type: "like" as const },
  { type: "share" as const },
]) {
  const event = {
    userId: user.id,
    videoId: top.id,
    interaction,
    timestamp: now,
  };
  ProfileProcessor.process(user, top, event);
  metrics.record(interaction);
}

const interests = [...user.interests.entries()].sort(([a], [b]) => a.localeCompare(b));
console.log("After interactions:", JSON.stringify(interests));
console.log("CTR:", metrics.clickThroughRate());
