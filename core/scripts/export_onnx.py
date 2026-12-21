#!/usr/bin/env python3
"""Compile Zrima's Python scoring core into an ONNX model.

The ranking model implemented by ``zrima.ranking.Ranker.score`` is expressed as
a small ``torch.nn.Module`` and exported to ``models/zrima-scoring.onnx``. The
graph covers the numeric scoring step only (interest aggregation, engagement,
popularity, freshness, relationship and the weighted sum). Indexing, retrieval,
diversity, pagination, profiling, and metrics stay in the SDKs because they are
graph/loop operations outside an ONNX graph.

Usage:
    PYTHONPATH=core python core/scripts/export_onnx.py
"""

from __future__ import annotations

import hashlib
import json
import sys
from pathlib import Path

import numpy as np
import torch

ROOT = Path(__file__).resolve().parents[2]
CORE = ROOT / "core"
if str(CORE) not in sys.path:
    sys.path.insert(0, str(CORE))

from zrima.domain import UserProfile, Video  # noqa: E402
from zrima.ranking import Ranker, Weights  # noqa: E402

MODEL_PATH = ROOT / "models" / "zrima-scoring.onnx"
MANIFEST_PATH = ROOT / "models" / "manifest.json"

INPUT_NAMES = [
    "tag_interest",
    "tag_mask",
    "views",
    "likes",
    "shares",
    "age_secs",
    "relationship",
    "weights",
]
WEIGHT_ORDER = ["interest", "engagement", "popularity", "freshness", "relationship"]


class ZrimaScoringModule(torch.nn.Module):
    """ONNX-exportable form of ``zrima.ranking.Ranker.score``.

    Inputs (all float32):
        tag_interest: [batch, max_tags] user interest value per video tag.
        tag_mask:     [batch, max_tags] 1.0 for real tags, 0.0 for padding.
        views, likes, shares: [batch] lifetime counters.
        age_secs:     [batch] now - created_at in seconds (clamped at 0 in-graph).
        relationship: [batch] 1.0 when the creator is followed, else 0.0.
        weights:      [5] interest, engagement, popularity, freshness, relationship.

    Output:
        score: [batch] float32, identical to ``Ranker.score`` within float32.
    """

    def forward(
        self,
        tag_interest: torch.Tensor,
        tag_mask: torch.Tensor,
        views: torch.Tensor,
        likes: torch.Tensor,
        shares: torch.Tensor,
        age_secs: torch.Tensor,
        relationship: torch.Tensor,
        weights: torch.Tensor,
    ) -> torch.Tensor:
        tag_count = torch.clamp(torch.sum(tag_mask, dim=1, keepdim=True), min=1.0)
        interest = torch.sum(tag_interest * tag_mask, dim=1, keepdim=True) / tag_count
        interest = interest.squeeze(1)

        engagement = (likes + shares * 2.0) / (views + 10.0)
        engagement = torch.clamp(engagement, min=0.0, max=1.0)

        popularity = torch.log1p(views) / 20.0
        popularity = torch.clamp(popularity, min=0.0, max=1.0)

        age_hours = torch.clamp(age_secs, min=0.0) / 3600.0
        freshness = torch.exp(-age_hours / 72.0)

        return (
            interest * weights[0]
            + engagement * weights[1]
            + popularity * weights[2]
            + freshness * weights[3]
            + relationship * weights[4]
        )


def default_weights_tensor(weights: Weights | None = None) -> np.ndarray:
    weights = weights if weights is not None else Weights()
    return np.array(
        [
            weights.interest,
            weights.engagement,
            weights.popularity,
            weights.freshness,
            weights.relationship,
        ],
        dtype=np.float32,
    )


def build_inputs(
    user: UserProfile,
    videos: list[Video],
    now: int,
    weights: Weights | None = None,
) -> dict[str, np.ndarray]:
    """Build the ONNX input tensors for one user and a batch of videos."""
    batch = len(videos)
    max_tags = max([len(video.tags) for video in videos] + [1])

    tag_interest = np.zeros((batch, max_tags), dtype=np.float32)
    tag_mask = np.zeros((batch, max_tags), dtype=np.float32)
    views = np.zeros(batch, dtype=np.float32)
    likes = np.zeros(batch, dtype=np.float32)
    shares = np.zeros(batch, dtype=np.float32)
    age_secs = np.zeros(batch, dtype=np.float32)
    relationship = np.zeros(batch, dtype=np.float32)

    for i, video in enumerate(videos):
        for j, tag in enumerate(video.tags):
            tag_interest[i, j] = user.interests.get(tag, 0.0)
            tag_mask[i, j] = 1.0

        views[i] = video.views
        likes[i] = video.likes
        shares[i] = video.shares
        age_secs[i] = now - video.created_at
        relationship[i] = 1.0 if video.creator_id in user.followed_creators else 0.0

    return {
        "tag_interest": tag_interest,
        "tag_mask": tag_mask,
        "views": views,
        "likes": likes,
        "shares": shares,
        "age_secs": age_secs,
        "relationship": relationship,
        "weights": default_weights_tensor(weights),
    }


def run_model(model_path: Path, inputs: dict[str, np.ndarray]) -> np.ndarray:
    import onnxruntime as ort

    session = ort.InferenceSession(str(model_path), providers=["CPUExecutionProvider"])
    outputs = session.run(["score"], inputs)
    return outputs[0]


def export(model_path: Path = MODEL_PATH, manifest_path: Path = MANIFEST_PATH) -> None:
    torch.manual_seed(0)
    module = ZrimaScoringModule().eval()

    example = (
        torch.zeros((3, 4), dtype=torch.float32),
        torch.ones((3, 4), dtype=torch.float32),
        torch.zeros(3, dtype=torch.float32),
        torch.zeros(3, dtype=torch.float32),
        torch.zeros(3, dtype=torch.float32),
        torch.zeros(3, dtype=torch.float32),
        torch.zeros(3, dtype=torch.float32),
        torch.tensor([0.35, 0.25, 0.10, 0.15, 0.15], dtype=torch.float32),
    )

    model_path.parent.mkdir(parents=True, exist_ok=True)

    torch.onnx.export(
        module,
        example,
        str(model_path),
        input_names=INPUT_NAMES,
        output_names=["score"],
        dynamic_axes={
            "tag_interest": {0: "batch", 1: "max_tags"},
            "tag_mask": {0: "batch", 1: "max_tags"},
            "views": {0: "batch"},
            "likes": {0: "batch"},
            "shares": {0: "batch"},
            "age_secs": {0: "batch"},
            "relationship": {0: "batch"},
            "score": {0: "batch"},
        },
        opset_version=17,
        do_constant_folding=True,
        dynamo=False,
    )

    digest = hashlib.sha256(model_path.read_bytes()).hexdigest()
    manifest = {
        "name": "zrima-scoring",
        "version": "0.1.0",
        "format": "onnx",
        "opset": 17,
        "file": model_path.name,
        "sha256": digest,
        "sizeBytes": model_path.stat().st_size,
        "inputs": [
            {"name": "tag_interest", "dtype": "float32", "shape": ["batch", "max_tags"]},
            {"name": "tag_mask", "dtype": "float32", "shape": ["batch", "max_tags"]},
            {"name": "views", "dtype": "float32", "shape": ["batch"]},
            {"name": "likes", "dtype": "float32", "shape": ["batch"]},
            {"name": "shares", "dtype": "float32", "shape": ["batch"]},
            {"name": "age_secs", "dtype": "float32", "shape": ["batch"]},
            {"name": "relationship", "dtype": "float32", "shape": ["batch"]},
            {"name": "weights", "dtype": "float32", "shape": [5]},
        ],
        "outputs": [{"name": "score", "dtype": "float32", "shape": ["batch"]}],
        "weightOrder": WEIGHT_ORDER,
        "defaultWeights": default_weights_tensor().tolist(),
        "semantics": (
            "score = (sum(tag_interest * tag_mask) / max(sum(tag_mask), 1)) * w0 "
            "+ clamp((likes + shares*2)/(views+10), 0, 1) * w1 "
            "+ clamp(ln(1+views)/20, 0, 1) * w2 "
            "+ exp(-(clamp(age_secs,0)/3600)/72) * w3 "
            "+ relationship * w4"
        ),
        "source": "zrima.ranking.Ranker.score (Python reference core, 1:1 port of legacy Rust @88a250c)",
    }
    manifest_path.write_text(json.dumps(manifest, indent=2) + "\n")

    print(f"Wrote {model_path.relative_to(ROOT)} ({manifest['sizeBytes']} bytes)")
    print(f"Wrote {manifest_path.relative_to(ROOT)}")
    print(f"sha256 {digest}")

    # Bundle the model into both SDK packages so consumers install a
    # self-contained artifact with no Python dependency.
    for target in (
        ROOT / "sdks" / "rust" / "models" / model_path.name,
        ROOT / "sdks" / "typescript" / "models" / model_path.name,
        ROOT / "docs" / "public" / model_path.name,
    ):
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(model_path.read_bytes())
        print(f"Synced {target.relative_to(ROOT)}")


def main() -> None:
    export()


if __name__ == "__main__":
    main()
