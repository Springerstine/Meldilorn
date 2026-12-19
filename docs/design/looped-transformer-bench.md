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

`VmHWM` is the peak resident set size ("high water mark"). The manual page is https://man7.org/linux/man-pages/man5/proc_pid_status.5.html. That page says the value is inaccurate. The file shows the value in KiB. The harness multiplies that value by 1024 to get bytes. `/proc/<pid>/status` is a Linux file. The harness reads it before any model call. A missing file, a symlink, a file that is not regular, or a read above 64 KiB fails closed before a model call. A peak of 0 bytes fails closed before a model call. A peak above `16 * 1024 * 1024 * 1024` bytes fails closed before a model call. The harness reads the same file again after the timed repeats. The summary stores that second peak. A second peak outside the gate fails closed. A pass needs a peak from 1 byte through 16 GiB. The harness does not open a socket to read this file.

## Run the command

Run `meldi-bench` from the `app` workspace. The kind is `llama_cpp`.

```
meldi-bench --model Nanbeige/Nanbeige4.3-3B --base-url http://127.0.0.1:<port> --pid <pid> --warmup 1 --repeats 1
```

Use the same command with `Nanbeige/Nanbeige4.2-3B` for the other candidate.

- `--model` is one candidate id above.
- `--base-url` is `http://127.0.0.1:<port>`. Any other host fails closed before a model call.
- `--pid` names the llama-server process. The path is `/proc/<pid>/status`. That path is Linux only. The pid must be the server process. The command rejects its own pid.
- `--rss-status-path` reads one status file instead of `--pid`. Pass one of these two flags.
- `--loop-depth` is optional. A value is a whole number from 1 to 8. Leave it unset for the runtime default. The local client fails closed before HTTP when a depth is set and the runtime does not support per-request depth. This client does not apply a depth. The record then shows `unsupported`.
- `--warmup` is the number of suite passes before the clock starts. The default is 1. The allowed range is 0 to 8. Warm-up answers are not scored.
- `--repeats` is the number of scored suite passes. The default is 1. The allowed range is 1 to 8. The clock is the wall time of these passes.

The command prints one summary line. The line has the model id, byte counts, timings, tool counts, and the fixed status labels. It does not have prompt text. It does not have answer text. It does not have a secret.

## The suite and the clock

The suite has five tool calls. Each prompt tells the model to return one JSON object and no other text. Each prompt names the tool and the field types. A string field must be a non-empty string. A number field must be a JSON number. A boolean field must be `true` or `false`. A string in a number field does not pass. A string in a boolean field does not pass.

`elapsed_ms` is the wall-clock time of the timed repeats. The clock starts after warm-up. The clock stops before the second status read. `ttft_ms` stays empty. This command does not split time to first token.

The token unit is PROPOSED. The harness counts Unicode scalar values in each accepted answer from the timed repeats. It multiplies that count by 1000. It divides by `elapsed_ms`. Warm-up answers are not in that count. This unit is not a tokenizer count. This note states no target rate.

## The record

A passing record has all of these:

- `peak_rss_bytes` is from 1 byte through `16 * 1024 * 1024 * 1024`.
- `tokens_per_second` is present.
- `tool_pass` equals `tool_total`.
- `loop_depth_status` is `runtime-default` or `applied`.

`loop_depth` is the requested depth. An empty depth means the runtime default. `loop_depth_status` is one of `runtime-default`, `applied`, `unsupported`, and `failed`.

When the caller already has a peak RSS, a value of 0 or a value above the gate returns an error before a model call. The command checks the status file before a model call. It records the peak from the read after the timed repeats. A peak outside the gate is not a pin.

The summary stores the model id, byte counts, timings, tool counts, and the fixed status labels. It does not store prompt text, answer text, or a secret.
