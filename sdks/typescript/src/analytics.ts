import type { Interaction } from "./domain.js";

export class FeedMetrics {
  impressions = 0;
  clicks = 0;
  completedViews = 0;
  skips = 0;
  likes = 0;

  record(interaction: Interaction): void {
    switch (interaction.type) {
      case "view":
        this.completedViews += 1;
        break;
      case "like":
        this.likes += 1;
        break;
      case "skip":
        this.skips += 1;
        break;
      default:
        break;
    }
  }

  clickThroughRate(): number {
    if (this.impressions === 0) {
      return 0;
    }

    return this.clicks / this.impressions;
  }
}
