export type VideoId = string;
export type CreatorId = string;
export type UserId = string;

export interface Video {
  id: VideoId;
  creatorId: CreatorId;
  tags: Set<string>;
  category: string;
  views: number;
  likes: number;
  shares: number;
  durationSecs: number;
  createdAt: number;
}

export class UserProfile {
  id: UserId;
  interests = new Map<string, number>();
  followedCreators = new Set<CreatorId>();
  watchedVideos = new Set<VideoId>();
  likedVideos = new Set<VideoId>();
  skippedVideos = new Set<VideoId>();

  constructor(id: UserId) {
    this.id = id;
  }

  static new(id: UserId): UserProfile {
    return new UserProfile(id);
  }
}

export type Interaction =
  | { type: "view"; watchDurationSecs: number }
  | { type: "like" }
  | { type: "share" }
  | { type: "save" }
  | { type: "skip" }
  | { type: "dislike" };

export interface InteractionEvent {
  userId: string;
  videoId: VideoId;
  interaction: Interaction;
  timestamp: number;
}

export function cloneVideo(video: Video): Video {
  return { ...video, tags: new Set(video.tags) };
}
