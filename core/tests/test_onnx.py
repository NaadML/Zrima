from __future__ import annotations

import hashlib
import json
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[2]
if str(ROOT / "core" / "scripts") not in sys.path:
    sys.path.insert(0, str(ROOT / "core" / "scripts"))

from export_onnx import build_inputs, run_model  # noqa: E402

MODEL_PATH = ROOT / "models" / "zrima-scoring.onnx"
MANIFEST_PATH = ROOT / "models" / "manifest.json"
FIXTURE_PATH = ROOT / "models" / "conformance.json"


@pytest.fixture(scope="module")
def runtime():
    ort = pytest.importorskip("onnxruntime")
    return ort


@pytest.fixture(scope="module")
def fixture():
    return json.loads(FIXTURE_PATH.read_text())


def video_from_json(data: dict):
    from zrima.domain import Video

    return Video(
        id=data["id"],
        creator_id=data["creatorId"],
        tags=set(data["tags"]),
        category=data["category"],
        views=data["views"],
        likes=data["likes"],
        shares=data["shares"],
        duration_secs=data["durationSecs"],
        created_at=data["createdAt"],
    )


def user_from_json(data: dict):
    from zrima.domain import UserProfile

    return UserProfile(
        id=data["id"],
        interests=dict(data["interests"]),
        followed_creators=set(data["followedCreators"]),
        watched_videos=set(data["watchedVideos"]),
        liked_videos=set(data["likedVideos"]),
        skipped_videos=set(data["skippedVideos"]),
    )


def test_model_manifest_matches_file():
    manifest = json.loads(MANIFEST_PATH.read_text())
    payload = MODEL_PATH.read_bytes()

    assert manifest["format"] == "onnx"
    assert manifest["sizeBytes"] == len(payload)
    assert manifest["sha256"] == hashlib.sha256(payload).hexdigest()
    assert manifest["outputs"] == [
        {"name": "score", "dtype": "float32", "shape": ["batch"]}
    ]


def test_model_inputs_and_outputs(runtime):
    session = runtime.InferenceSession(str(MODEL_PATH), providers=["CPUExecutionProvider"])

    assert [i.name for i in session.get_inputs()] == [
        "tag_interest",
        "tag_mask",
        "views",
        "likes",
        "shares",
        "age_secs",
        "relationship",
        "weights",
    ]
    assert [o.name for o in session.get_outputs()] == ["score"]


def test_onnx_scores_match_legacy_engine(fixture):
    from zrima.ranking import Ranker

    user = user_from_json(fixture["users"][0])
    videos = [video_from_json(v) for v in fixture["baseVideos"]]
    inputs = build_inputs(user, videos, fixture["now"])
    scores = run_model(MODEL_PATH, inputs)
    ranker = Ranker.new()

    assert scores.shape == (len(videos),)
    for i, video in enumerate(videos):
        legacy = next(
            item["score"]
            for item in fixture["baseScores"]
            if item["videoId"] == video.id
        )
        assert abs(float(scores[i]) - legacy) < 1e-5

        python_score = ranker.score(user, video, fixture["now"])
        assert abs(float(scores[i]) - python_score) < 1e-6


def test_onnx_order_matches_legacy_engine(fixture):
    user = user_from_json(fixture["users"][0])
    videos = [video_from_json(v) for v in fixture["baseVideos"]]
    scores = run_model(MODEL_PATH, build_inputs(user, videos, fixture["now"]))

    ordered = [
        video.id
        for _, video in sorted(zip(scores.tolist(), videos), key=lambda pair: pair[0], reverse=True)
    ]
    assert ordered == [item["videoId"] for item in fixture["ranked"]]


def test_onnx_bulk_scores_match_legacy_engine(fixture):
    user = user_from_json(fixture["users"][1])
    videos = [video_from_json(v) for v in fixture["bulkVideos"]]
    scores = run_model(MODEL_PATH, build_inputs(user, videos, fixture["bulkNow"]))

    expected = {item["videoId"]: item["score"] for item in fixture["bulkScores"]}
    for i, video in enumerate(videos):
        assert abs(float(scores[i]) - expected[video.id]) < 1e-5


def test_onnx_custom_weights_match_python_ranker(fixture):
    from zrima.ranking import Ranker, Weights

    user = user_from_json(fixture["users"][1])
    videos = [video_from_json(v) for v in fixture["bulkVideos"][:10]]
    weights = Weights(
        interest=0.1,
        engagement=0.4,
        popularity=0.2,
        freshness=0.05,
        relationship=0.25,
    )
    scores = run_model(
        MODEL_PATH, build_inputs(user, videos, fixture["bulkNow"], weights=weights)
    )
    ranker = Ranker(weights=weights)

    for i, video in enumerate(videos):
        assert abs(float(scores[i]) - ranker.score(user, video, fixture["bulkNow"])) < 1e-6


def test_onnx_handles_empty_tags_and_negative_age(fixture):
    from zrima.domain import Video

    user = user_from_json(fixture["users"][0])
    videos = [
        Video(
            id="empty",
            creator_id="creator1",
            tags=set(),
            category="misc",
            views=0,
            likes=0,
            shares=0,
            duration_secs=10,
            created_at=fixture["now"] + 5_000,
        )
    ]
    scores = run_model(MODEL_PATH, build_inputs(user, videos, fixture["now"]))

    assert scores.shape == (1,)
    # empty tags -> 0 interest, future created_at clamps age to 0 -> freshness 1,
    # followed creator -> relationship 1: 0.15 + 0.15 = 0.30
    assert abs(float(scores[0]) - 0.3) < 1e-6
