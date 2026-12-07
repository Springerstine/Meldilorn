# SPDX-License-Identifier: Apache-2.0 OR MIT
"""Compare rust candle answers with the Python package answers.

The tolerance comes from tolerance.json. This file does not choose a second limit.
"""

import json
import sys
from pathlib import Path


def load_json(path):
    with open(path, encoding="utf-8") as handle:
        return json.load(handle)


def abs_diff(left, right):
    return abs(float(left) - float(right))


def first_max_index(values):
    best_index = None
    best = float("-inf")
    for index, value in enumerate(values):
        if value > best:
            best = value
            best_index = index
    return best_index


def expected_score(values):
    return sum(index * float(value) for index, value in enumerate(values))


def check(name, diff, limit):
    passed = diff <= limit
    return {
        "name": name,
        "abs_diff": diff,
        "limit": limit,
        "pass": passed,
    }


def index_answers(payload):
    found = {}
    for answer in payload["answers"]:
        key = (answer["item_id"], answer["question_id"])
        if key in found:
            raise ValueError("duplicate answer %s %s" % key)
        found[key] = answer
    return found


def probability_map(answer):
    keys = answer.get("keys") or []
    values = answer.get("probabilities")
    if values is None or len(keys) != len(values):
        return None
    return {key: float(value) for key, value in zip(keys, values)}


def ungated(name, **fields):
    fields["name"] = name
    fields["gated"] = False
    return fields


def judge_pair(rust, python, limit):
    checks = []
    if rust["kind"] != python["kind"]:
        checks.append(
            {
                "name": "kind",
                "abs_diff": None,
                "limit": limit,
                "pass": False,
                "rust": rust["kind"],
                "python": python["kind"],
            }
        )
        return checks
    kind = rust["kind"]
    if kind in ("choice", "score"):
        rust_map = probability_map(rust)
        python_map = probability_map(python)
        same_keys = (
            rust_map is not None
            and python_map is not None
            and set(rust_map) == set(python_map)
        )
        checks.append(
            {
                "name": "keys",
                "abs_diff": 0.0 if same_keys else 1.0,
                "limit": 0.0,
                "pass": same_keys,
            }
        )
        checks.append(
            ungated(
                "key_order",
                rust=rust.get("keys"),
                python=python.get("keys"),
                same=rust.get("keys") == python.get("keys"),
            )
        )
        if same_keys:
            for key in rust["keys"]:
                checks.append(
                    check(
                        "probability:" + key,
                        abs_diff(rust_map[key], python_map[key]),
                        limit,
                    )
                )
        else:
            checks.append(
                {
                    "name": "probability-count",
                    "abs_diff": None,
                    "limit": limit,
                    "pass": False,
                }
            )
    if kind == "choice" and probability_map(rust) is not None:
        index = first_max_index(rust["probabilities"])
        rust_choice = None if index is None else rust["keys"][index]
        checks.append(
            {
                "name": "choice",
                "abs_diff": 0.0 if rust_choice == python["choice"] else 1.0,
                "limit": 0.0,
                "pass": rust_choice == python["choice"],
                "rust": rust_choice,
                "python": python["choice"],
            }
        )
    if kind == "score" and probability_map(rust) is not None:
        checks.append(
            check(
                "score",
                abs_diff(expected_score(rust["probabilities"]), python["score"]),
                limit,
            )
        )
    if kind == "noul":
        checks.append(check("noul", abs_diff(rust["probabilities"][1], python["noul"]), limit))
    checks.append(
        check("act_probability", abs_diff(rust["act_probability"], python["act_probability"]), limit)
    )
    checks.append(
        ungated(
            "confidence_entropy_v1",
            note="intentional difference, owner decision B",
            abs_diff=abs_diff(rust["confidence"], python["confidence"]),
            rust=rust["confidence"],
            python=python["confidence"],
            rust_measure=rust.get("confidence_measure", "confidence_entropy_v1"),
        )
    )
    return checks


def judge_recorded(rust_answers, recorded):
    limit = float(recorded["abs_tol"])
    key = (recorded["item_id"], recorded["question_id"])
    answer = index_answers({"answers": rust_answers}).get(key)
    checks = []
    if answer is None:
        return {"pass": False, "checks": [{"name": "present", "pass": False}]}
    pairs = [
        ("probability:false", answer["probabilities"][0], recorded["probabilities"][0]),
        ("probability:true", answer["probabilities"][1], recorded["probabilities"][1]),
        ("noul", answer["noul"], recorded["noul"]),
        ("confidence", answer["confidence"], recorded["confidence"]),
        ("act_probability", answer["act_probability"], recorded["act_probability"]),
    ]
    for name, left, right in pairs:
        checks.append(check(name, abs_diff(left, right), limit))
    tokens_ok = answer["input_tokens"] == recorded["input_tokens"]
    checks.append(
        {
            "name": "input_tokens",
            "abs_diff": 0.0 if tokens_ok else 1.0,
            "limit": 0.0,
            "pass": tokens_ok,
            "rust": answer["input_tokens"],
            "recorded": recorded["input_tokens"],
        }
    )
    return {"pass": all(item["pass"] for item in checks), "checks": checks}


def judge(rust_payload, python_payload, tolerance, recorded):
    limit = float(tolerance["abs_tol"])
    if tolerance.get("compare") != "<=":
        raise ValueError("tolerance compare must be <=")
    rust_map = index_answers(rust_payload)
    python_map = index_answers(python_payload)
    questions = []
    keys = list(rust_map)
    for key in python_map:
        if key not in rust_map:
            keys.append(key)
    for item_id, question_id in keys:
        rust = rust_map.get((item_id, question_id))
        python = python_map.get((item_id, question_id))
        if rust is None or python is None:
            checks = [{"name": "present", "pass": False, "abs_diff": None, "limit": limit}]
        else:
            checks = judge_pair(rust, python, limit)
        questions.append(
            {
                "item_id": item_id,
                "question_id": question_id,
                "pass": all(item["pass"] for item in checks if item.get("gated", True)),
                "checks": checks,
            }
        )
    recorded_report = judge_recorded(rust_payload["answers"], recorded)
    python_pass = all(item["pass"] for item in questions) and len(questions) > 0
    return {
        "python_parity": "pass" if python_pass else "fail",
        "s1_recorded": "pass" if recorded_report["pass"] else "fail",
        "overall": "pass" if python_pass and recorded_report["pass"] else "fail",
        "abs_tol": limit,
        "questions": questions,
        "s1_recorded_checks": recorded_report["checks"],
    }


def main(argv):
    if len(argv) != 5:
        print("usage: compare.py RUST.json PYTHON.json TOLERANCE.json RECORDED.json", file=sys.stderr)
        return 2
    report = judge(
        load_json(argv[1]),
        load_json(argv[2]),
        load_json(argv[3]),
        load_json(argv[4]),
    )
    print(json.dumps(report, indent=2, sort_keys=True))
    return 0 if report["overall"] == "pass" else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv))
