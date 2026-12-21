import type { CreatorId, Video, VideoId } from "./domain.js";

export class VideoIndex {
  readonly tagIndex = new Map<string, Set<VideoId>>();
  readonly creatorIndex = new Map<CreatorId, Set<VideoId>>();

  static build(videos: Iterable<Video>): VideoIndex {
    const index = new VideoIndex();

    for (const video of videos) {
      for (const tag of video.tags) {
        let ids = index.tagIndex.get(tag);
        if (!ids) {
          ids = new Set();
          index.tagIndex.set(tag, ids);
        }
        ids.add(video.id);
      }

      let ids = index.creatorIndex.get(video.creatorId);
      if (!ids) {
        ids = new Set();
        index.creatorIndex.set(video.creatorId, ids);
      }
      ids.add(video.id);
    }

    return index;
  }

  getByTag(tag: string): Set<VideoId> | undefined {
    return this.tagIndex.get(tag);
  }

  getByCreator(creatorId: string): Set<VideoId> | undefined {
    return this.creatorIndex.get(creatorId);
  }
}
