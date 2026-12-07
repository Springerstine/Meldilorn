# SPDX-License-Identifier: Apache-2.0 OR MIT
"""Unit tests for the parity gate. These tests do not load the checkpoint."""

import json
import unittest
from pathlib import Path

import compare


ROOT = Path(__file__).resolve().parent


def rust_answer(**overrides):
    body = {
        "item_id": "item",
        "question_id": "q",
        "kind": "noul",
        "keys": ["false", "true"],
        "probabilities": [0.2, 0.8],
        "noul": 0.8,
        "choice_index": None,
        "confidence": 0.5,
        "act_probability": 0.4,
        "input_tokens": 10,
        "elapsed_ms": 1,
        "vm_hwm_kib": 1,
    }
    body.update(overrides)
    return body


def python_answer(**overrides):
    body = {
        "item_id": "item",
        "question_id": "q",
        "kind": "noul",
        "keys": ["false", "true"],
        "probabilities": None,
        "choice": None,
        "score": None,
        "noul": 0.8,
        "confidence": 0.5,
        "act_probability": 0.4,
        "answer_confidence": 0.8,
    }
    body.update(overrides)
    return body


TOLERANCE = {"abs_tol": 0.001, "compare": "<="}
RECORDED = {
    "item_id": "s1-demo",
    "question_id": "billing",
    "probabilities": [0.2, 0.8],
    "noul": 0.8,
    "confidence": 0.5,
    "act_probability": 0.4,
    "input_tokens": 10,
    "abs_tol": 1e-6,
}


class CompareTests(unittest.TestCase):
    def test_equal_values_pass(self):
        report = compare.judge(
            {"answers": [rust_answer()]},
            {"answers": [python_answer()]},
            TOLERANCE,
            RECORDED,
        )
        self.assertEqual(report["python_parity"], "pass")

    def test_difference_at_the_limit_passes(self):
        self.assertTrue(compare.check("noul", 0.001, 0.001)["pass"])
        self.assertFalse(compare.check("noul", 0.0011, 0.001)["pass"])

    def test_difference_above_the_limit_fails(self):
        report = compare.judge(
            {"answers": [rust_answer(probabilities=[0.2, 0.8011], noul=0.8011)]},
            {"answers": [python_answer()]},
            TOLERANCE,
            RECORDED,
        )
        self.assertEqual(report["python_parity"], "fail")

    def test_choice_key_mismatch_fails(self):
        rust = rust_answer(
            kind="choice",
            keys=["a", "b"],
            probabilities=[0.4, 0.6],
            noul=None,
        )
        python = python_answer(
            kind="choice",
            keys=["a", "b"],
            probabilities=[0.4, 0.6],
            choice="a",
            noul=None,
        )
        report = compare.judge(
            {"answers": [rust]},
            {"answers": [python]},
            TOLERANCE,
            RECORDED,
        )
        self.assertEqual(report["python_parity"], "fail")

    def test_choice_pairs_probabilities_by_key(self):
        rust = rust_answer(
            kind="choice",
            keys=["billing", "other", "technical"],
            probabilities=[
                0.9878514409065247,
                0.0044507416896522045,
                0.0076978267170488834,
            ],
            noul=None,
            confidence=0.9329720735549927,
            act_probability=1.0,
        )
        python = python_answer(
            kind="choice",
            keys=["billing", "technical", "other"],
            probabilities=[0.9865, 0.008, 0.0055],
            choice="billing",
            noul=None,
            confidence=0.9267,
            act_probability=1.0,
        )
        report = compare.judge(
            {"answers": [rust]},
            {"answers": [python]},
            TOLERANCE,
            RECORDED,
        )
        checks = {item["name"]: item for item in report["questions"][0]["checks"]}
        billing = abs(0.9878514409065247 - 0.9865)
        other = abs(0.0044507416896522045 - 0.0055)
        technical = abs(0.0076978267170488834 - 0.008)
        self.assertAlmostEqual(checks["probability:billing"]["abs_diff"], billing)
        self.assertAlmostEqual(checks["probability:other"]["abs_diff"], other)
        self.assertAlmostEqual(checks["probability:technical"]["abs_diff"], technical)
        self.assertFalse(checks["probability:billing"]["pass"])
        self.assertFalse(checks["probability:other"]["pass"])
        self.assertTrue(checks["probability:technical"]["pass"])
        self.assertTrue(checks["keys"]["pass"])
        self.assertTrue(checks["choice"]["pass"])
        self.assertFalse(checks["key_order"]["same"])
        self.assertFalse(checks["key_order"]["gated"])
        self.assertEqual(report["questions"][0]["pass"], False)

    def test_score_difference_fails(self):
        rust = rust_answer(
            kind="score",
            keys=["0", "1"],
            probabilities=[0.25, 0.75],
            noul=None,
        )
        python = python_answer(
            kind="score",
            keys=["0", "1"],
            probabilities=[0.25, 0.75],
            score=0.9,
            noul=None,
        )
        report = compare.judge(
            {"answers": [rust]},
            {"answers": [python]},
            TOLERANCE,
            RECORDED,
        )
        self.assertEqual(report["python_parity"], "fail")

    def test_confidence_difference_is_not_a_gate(self):
        report = compare.judge(
            {"answers": [rust_answer(confidence=0.2)]},
            {"answers": [python_answer()]},
            TOLERANCE,
            RECORDED,
        )
        checks = {item["name"]: item for item in report["questions"][0]["checks"]}
        column = checks["confidence_entropy_v1"]
        self.assertFalse(column["gated"])
        self.assertEqual(column["note"], "intentional difference, owner decision B")
        self.assertEqual(report["python_parity"], "pass")

    def test_act_difference_fails(self):
        report = compare.judge(
            {"answers": [rust_answer(act_probability=0.9)]},
            {"answers": [python_answer()]},
            TOLERANCE,
            RECORDED,
        )
        self.assertEqual(report["python_parity"], "fail")

    def test_recorded_token_mismatch_fails(self):
        report = compare.judge_recorded(
            [rust_answer(item_id="s1-demo", question_id="billing", input_tokens=40)],
            RECORDED,
        )
        self.assertFalse(report["pass"])

    def test_locked_files_keep_the_protocol(self):
        questions = json.loads((ROOT / "questions.json").read_text(encoding="utf-8"))
        tolerance = json.loads((ROOT / "tolerance.json").read_text(encoding="utf-8"))
        recorded = json.loads((ROOT / "s1-recorded.json").read_text(encoding="utf-8"))
        ids = [item["id"] for item in questions["items"]]
        self.assertEqual(ids, ["s1-demo", "readme-quickstart", "login-error"])
        self.assertEqual(questions["items"][0]["state"], "I was charged twice. Please refund me.")
        self.assertEqual(tolerance["abs_tol"], 0.001)
        self.assertEqual(tolerance["compare"], "<=")
        self.assertEqual(tolerance["status"], "PROPOSED")
        self.assertEqual(recorded["input_tokens"], 41)
        self.assertEqual(recorded["abs_tol"], 1e-6)
        self.assertEqual(
            recorded["probabilities"],
            [0.10124552994966507, 0.8987545371055603],
        )


if __name__ == "__main__":
    unittest.main()
