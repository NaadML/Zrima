import { cloneVideo, type UserProfile, type Video, type VideoId } from "./domain.js";
import type { VideoIndex } from "./indexing.js";

export class CandidateRetriever {
  static retrieve(
    user: UserProfile,
    videos: Iterable<Video>,
    videoMap: Map<VideoId, Video>,
    index: VideoIndex,
  ): Video[] {
    const candidates = new Set<VideoId>();

    for (const [tag, weight] of user.interests) {
      if (weight < 0.2) {
        continue;
      }

      const ids = index.getByTag(tag);
      if (ids) {
        for (const id of ids) {
          candidates.add(id);
        }
      }
    }

    for (const creatorId of user.followedCreators) {
      const ids = index.getByCreator(creatorId);
      if (ids) {
        for (const id of ids) {
          candidates.add(id);
        }
      }
    }

    const trending = [...videos];
    trending.sort((a, b) => b.views - a.views);

    for (const video of trending.slice(0, 50)) {
      candidates.add(video.id);
    }

    const recent = [...videos];
    recent.sort((a, b) => b.createdAt - a.createdAt);

    for (const video of recent.slice(0, 30)) {
      candidates.add(video.id);
    }

    const result: Video[] = [];
    for (const id of candidates) {
      if (user.watchedVideos.has(id) || user.skippedVideos.has(id)) {
        continue;
      }
      const video = videoMap.get(id);
      if (video) {
        result.push(cloneVideo(video));
      }
    }

    return result;
  }
}
