"""Zrima - shared recommendation engine reference core."""

from __future__ import annotations

from . import analytics, domain, feed, indexing, optimization, profiling, ranking, retrieval

__all__ = [
    "analytics",
    "domain",
    "feed",
    "indexing",
    "optimization",
    "profiling",
    "ranking",
    "retrieval",
]

__version__ = "0.1.0"
