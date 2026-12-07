# SPDX-License-Identifier: Apache-2.0 OR MIT
"""Run laya 0.5.7 on a local checkpoint. This file does not download weights."""

import json
import os
import sys

os.environ.setdefault("USE_TF", "0")
os.environ["HF_HUB_OFFLINE"] = "1"
os.environ["TRANSFORMERS_OFFLINE"] = "1"
os.environ["HF_HUB_DISABLE_TELEMETRY"] = "1"


def option_texts(question):
    kind = question["type"]
    if kind == "choice":
        texts = []
        for key, text in question["criteria"].items():
            if text in (None, ""):
                texts.append(str(key))
            else:
                texts.append("%s: %s" % (key, text))
        return texts
    if kind == "score":
        return ["level %d: %s" % (index, text) for index, text in enumerate(question["criteria"])]
    false_text = "no, the statement does not hold"
    true_text = "yes, the statement holds"
    criteria = question.get("criteria") or {}
    if criteria.get("false") not in (None, ""):
        false_text = criteria["false"]
    if criteria.get("true") not in (None, ""):
        true_text = criteria["true"]
    return ["false: %s" % false_text, "true: %s" % true_text]


def normalize(item_id, question_id, question, answer):
    kind = answer["type"]
    record = {
        "item_id": item_id,
        "question_id": question_id,
        "kind": kind,
        "keys": None,
        "option_texts": option_texts(question),
        "probabilities": None,
        "choice": None,
        "score": None,
        "noul": None,
        "confidence": answer["confidence"],
        "act_probability": answer["action"]["act_probability"],
        "answer_confidence": answer.get("answer_confidence"),
    }
    if kind == "choice":
        keys = list(question["criteria"].keys())
        record["keys"] = keys
        record["probabilities"] = [answer["probabilities"][key] for key in keys]
        record["choice"] = answer["choice"]
    elif kind == "score":
        keys = [str(index) for index in range(len(question["criteria"]))]
        record["keys"] = keys
        record["probabilities"] = [answer["probabilities"][key] for key in keys]
        record["score"] = answer["score"]
    elif kind == "noul":
        record["keys"] = ["false", "true"]
        record["noul"] = answer["noul"]
    else:
        raise ValueError("question type %s" % kind)
    return record


def run(model_dir, question_path):
    import laya

    with open(question_path, encoding="utf-8") as handle:
        document = json.load(handle)
    weight = document["weight_sha256"]
    agent = laya.Agent(
        model_dir,
        device="cpu",
        vegaml=False,
        expected_sha256={"model.safetensors": weight},
    )
    answers = []
    raw = []
    for item in document["items"]:
        predicted = agent.predict(item["state"], item["questions"])
        raw.append({"item_id": item["id"], "answers": predicted["answers"]})
        for question_id, question in item["questions"].items():
            answers.append(
                normalize(item["id"], question_id, question, predicted["answers"][question_id])
            )
    version = laya.__version__
    return {
        "role": "python-laya",
        "package": "laya",
        "version": version,
        "vegaml": False,
        "device": "cpu",
        "revision": document["revision"],
        "weight_sha256": weight,
        "answers": answers,
        "raw": raw,
    }


def main(argv):
    if len(argv) != 4:
        print("usage: reference.py MODEL_DIR QUESTIONS.json OUT.json", file=sys.stderr)
        return 2
    payload = run(argv[1], argv[2])
    with open(argv[3], "w", encoding="utf-8") as handle:
        json.dump(payload, handle, indent=2)
        handle.write("\n")
    print("wrote %s version %s" % (argv[3], payload["version"]))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
