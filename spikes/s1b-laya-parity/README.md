# Spike S1b

This folder compares `laya` 0.5.7 in Python with the Rust candle runner. The question set is `questions.json`. The tolerance is `tolerance.json`. Both files are the protocol for the run.

The measurement image installs the pinned wheels in `pins/requirements.txt`. The host script is `run-offline.sh`. It builds the image with the network off and runs the container with the network off. The model directory is a local copy of the S1 pin. The script does not download that copy.

The container is a measurement tool. It is not a product sidecar. The spike crate does not link Python.
