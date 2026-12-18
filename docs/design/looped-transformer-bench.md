# 16 GB CPU-only looped-transformer benchmark

- Status: Draft. This note is a runbook. It does not pin a weight.
- Language: ASD-STE100. Short sentences. Active voice.
- Decision: ADR-0022.

This note tells you how to run the benchmark harness on a 16 GB CPU-only host.

The hardware floor is 16 GiB of RAM. The gate is `16 * 1024 * 1024 * 1024` bytes of peak resident set size. A peak above that gate fails closed. This gate is the existing floor. It is not a new product target.

No weight is pinned. A pin waits until a recorded run passes the gate. This note has no measured tokens per second. This note has no measured peak RSS.

## Candidates

The harness accepts only these model ids:

- `Nanbeige/Nanbeige4.3-3B`. Card: https://huggingface.co/Nanbeige/Nanbeige4.3-3B
- `Nanbeige/Nanbeige4.2-3B`. Card: https://huggingface.co/Nanbeige/Nanbeige4.2-3B

The llama.cpp loader for these models is https://github.com/ggml-org/llama.cpp/blob/master/src/models/nanbeige.cpp.

The harness does not download a file. You supply a GGUF file that you already have on the host.

## Start the local server

Use llama.cpp `llama-server`. The server README is https://github.com/ggml-org/llama.cpp/blob/master/tools/server/README.md.

1. Pass `--model` with the local GGUF path.
2. Pass `--host 127.0.0.1`. The README default host is `127.0.0.1`.
3. Pass `--port` with the port you choose. Point the harness at that loopback URL.
4. Pass `--n-gpu-layers 0`. The run stays on the CPU. The README default for that flag is `auto`.
5. Leave `--model-url` unset. Leave `--hf-repo` unset. Those options download a weight.

Read `VmHWM` from `/proc/<pid>/status` for the server process. `VmHWM` is the peak resident set size ("high water mark"). The manual page is https://man7.org/linux/man-pages/man5/proc_pid_status.5.html. That page says the value is inaccurate. The file shows the value in KiB. Multiply the KiB value by 1024 to get bytes. `peak_rss_from_status` does that conversion. Pass the byte count into the harness. The harness does not open a socket to read this file.

## Run the harness

Call `meldi_core::run_bench`. `meldi_local::run_bench` is the same function on the local client.

Set these fields:

- `base` is `http://127.0.0.1:<port>`. Any other host fails closed before a model call.
- `model_id` is one candidate id above.
- `kind` is `llama_cpp`.
- `loop_depth` is empty. The local client fails closed before HTTP when a depth is set and the runtime does not support per-request depth. This client does not apply a depth. Leave the field empty. The run then records `runtime-default`.
- `peak_rss_bytes` is the byte count from `VmHWM`.
- `elapsed_ms` is the wall time of the run in milliseconds.
- `ttft_ms` is the time to first token in milliseconds when you measured it. Leave it empty when you did not measure it.

The harness sends a fixed tool-call suite. It checks that each answer is a JSON object. The object must name the expected tool. Each required field must be a non-empty string. The summary stores pass and total. It does not store the prompt. It does not store the answer.

## The record

A passing record has all of these:

- `peak_rss_bytes` is at most `16 * 1024 * 1024 * 1024`.
- `tokens_per_second` is present.
- `tool_pass` equals `tool_total`.
- `loop_depth_status` is `runtime-default` or `applied`.

`loop_depth` is the requested depth. An empty depth means the runtime default. `loop_depth_status` is one of `runtime-default`, `applied`, `unsupported`, and `failed`.

The token unit is PROPOSED. The harness counts Unicode scalar values in each accepted answer. It multiplies that count by 1000. It divides by `elapsed_ms`. This unit is not a tokenizer count. This note states no target rate.

A peak above the gate returns an error. The harness does not call the model. That run is not a pin.

The summary stores the model id, byte counts, timings, tool counts, and the fixed status labels. It does not store prompt text, answer text, or a secret.
