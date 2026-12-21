from __future__ import annotations

from dataclasses import dataclass

from .video import VideoId


@dataclass(frozen=True)
class View:
    watch_duration_secs: int


@dataclass(frozen=True)
class Like:
    pass


@dataclass(frozen=True)
class Share:
    pass


@dataclass(frozen=True)
class Save:
    pass


@dataclass(frozen=True)
class Skip:
    pass


@dataclass(frozen=True)
class Dislike:
    pass


Interaction = View | Like | Share | Save | Skip | Dislike


@dataclass
class InteractionEvent:
    user_id: str
    video_id: VideoId
    interaction: Interaction
    timestamp: int
