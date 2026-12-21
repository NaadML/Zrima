import type { InteractionEvent, UserProfile, Video } from "./domain.js";

export class ProfileProcessor {
  static process(user: UserProfile, video: Video, event: InteractionEvent): void {
    const interaction = event.interaction;
    let weight: number;

    switch (interaction.type) {
      case "view": {
        const completion =
          interaction.watchDurationSecs / Math.max(video.durationSecs, 1);

        if (completion >= 0.9) {
          weight = 3;
        } else if (completion >= 0.5) {
          weight = 1.5;
        } else {
          weight = 0.3;
        }
        break;
      }
      case "like":
        user.likedVideos.add(video.id);
        weight = 4;
        break;
      case "share":
        weight = 5;
        break;
      case "save":
        weight = 4;
        break;
      case "skip":
        user.skippedVideos.add(video.id);
        weight = -3;
        break;
      case "dislike":
        weight = -5;
        break;
    }

    user.watchedVideos.add(video.id);

    for (const tag of video.tags) {
      const current = user.interests.get(tag) ?? 0;
      const delta = Math.fround(weight * 0.05);
      const next = Math.min(Math.max(Math.fround(current + delta), 0), 1);
      user.interests.set(tag, next);
    }
  }
}
