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
- `XHToken/Spark-X2.6-4B`. Card: https://huggingface.co/XHToken/Spark-X2.6-4B. The card license is Apache-2.0. The card lists 4,112,079,360 BF16 parameters. Official GGUF: https://huggingface.co/XHToken/Spark-X2.6-4B-GGUF. That repo lists `Spark-X2.6-4B-Q4_K_M.gguf` and `Spark-X2.6-4B-Q8_0.gguf`. `Q4_K_M` and `Q8_0` are test guidance only. No weight is pinned. The llama.cpp loader name is `spark2_5`. The file is https://github.com/ggml-org/llama.cpp/blob/master/src/models/spark2-5.cpp. That file defines `llama_model_spark2_5`. The layer switch in that copy names 28 layers as 1.7B. This note does not claim that file loads the 4B weight.

The llama.cpp loader for the Nanbeige models is https://github.com/ggml-org/llama.cpp/blob/master/src/models/nanbeige.cpp.

The harness does not download a file. You supply a GGUF file that you already have on the host.

## Start the local server

Use llama.cpp `llama-server`. The server README is https://github.com/ggml-org/llama.cpp/blob/master/tools/server/README.md.

1. Pass `--model` with the local GGUF path.
2. Pass `--host 127.0.0.1`. The README default host is `127.0.0.1`.
3. Pass `--port` with the port you choose. Point the harness at that loopback URL.
4. Pass `--n-gpu-layers 0`. The run stays on the CPU. The README default for that flag is `auto`.
5. Pass `--ctx-size 8192` and `--parallel 1` on a 16 GiB CPU-only host. `--ctx-size` defaults to 0. Zero loads the model context. The flag is documented at https://github.com/ggml-org/llama.cpp/blob/master/tools/server/README.md. `--parallel` sets the server slot count. The same README documents that flag.
6. Leave `--model-url` unset. Leave `--hf-repo` unset. Those options download a weight.

On Dec 19 the owner saw an unbounded model context default, from 262K to 1M tokens, OOM-kill `llama-server` on a 15 to 16 GiB host. The owner observed about 12.15 GiB anon-rss. That number is one live observation. It is not a product target.

`Nanbeige4.3-3B` and `Spark-X2.6-4B` enable thinking by default. The Spark chat template sets `enable_thinking` to true when that field is absent. The Nanbeige4.3-3B chat template starts a thinking block when `enable_thinking` is not false. Thinking can fill `choices[0].message.content` with reasoning text. Thinking can also leave that field empty. Start `llama-server` with `--reasoning off` for every candidate. That flag turns thinking off. The server README documents `--reasoning` as `on`, `off`, or `auto`: https://github.com/ggml-org/llama.cpp/blob/master/tools/server/README.md. `--chat-template-kwargs` with `{"enable_thinking": false}` is deprecated. The llama.cpp argument parser warns the operator to use `--reasoning off` instead. Source: https://github.com/ggml-org/llama.cpp/blob/master/common/arg.cpp. `--reasoning-format` does not turn thinking off. It chooses how thought tags are returned. `none` leaves thoughts in `message.content`. `deepseek` puts thoughts in `message.reasoning_content`. Record `--reasoning off` with the results.

On Linux, `--pid` reads `VmHWM` from `/proc/<pid>/status`. `VmHWM` is the peak resident set size ("high water mark"). The manual page is https://man7.org/linux/man-pages/man5/proc_pid_status.5.html. That page says the value is inaccurate. The file shows the value in KiB. The harness multiplies that value by 1024 to get bytes. This path is Linux only.

On Windows, `--pid` reads `PeakWorkingSet64`. That value is already in bytes. The harness starts `%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe` with a fixed argument list. The process id in that command is the validated number. The field is documented at https://learn.microsoft.com/en-us/dotnet/api/system.diagnostics.process.peakworkingset64 [UNVERIFIED: this note did not re-open the page in this change]. `Get-Process` is documented at https://learn.microsoft.com/en-us/powershell/module/microsoft.powershell.management/get-process [UNVERIFIED: this note did not re-open the page in this change].

On any other operating system, `--pid` fails closed. Use `--rss-status-path` there. `--rss-status-path` reads a status file on every platform. The file uses the Linux `VmHWM` line.

The harness reads the peak before any model call. It reads the same source again after the timed repeats. The summary stores the second peak. A missing file, a symlink, a file that is not regular, a PowerShell failure, or a read above 64 KiB fails closed before a model call. A non-zero PowerShell exit fails closed. The command reads the process output while it waits. The wait is 5 seconds. A timeout or a read above 64 KiB kills the process and fails closed. A peak of 0 bytes fails closed. A peak above `16 * 1024 * 1024 * 1024` bytes fails closed. A pass needs a peak from 1 byte through 16 GiB. The harness does not open a model socket to read this value.

## Run the command

Run `meldi-bench` from the `app` workspace. The kind is `llama_cpp`.

```
meldi-bench --model Nanbeige/Nanbeige4.3-3B --base-url http://127.0.0.1:<port> --pid <pid> --warmup 1 --repeats 1 --timeout-secs 60
```

Use the same command with `Nanbeige/Nanbeige4.2-3B` or `XHToken/Spark-X2.6-4B` for the other candidates.

- `--model` is one candidate id above.
- `--base-url` is `http://127.0.0.1:<port>`. Any other host fails closed before a model call.
- `--pid` names the llama-server process. On Linux the command reads `/proc/<pid>/status`. On Windows the command reads `PeakWorkingSet64`. The pid must be the server process. The command rejects its own pid.
- `--rss-status-path` reads one status file instead of `--pid`. Pass one of these two flags.
- `--loop-depth` is optional. A value is a whole number from 1 to 8. Leave it unset for the runtime default. The local client fails closed before HTTP when a depth is set and the runtime does not support per-request depth. This client does not apply a depth. The record then shows `unsupported`.
- `--warmup` is the number of suite passes before the clock starts. The default is 1. The allowed range is 0 to 8. Warm-up answers are not scored.
- `--repeats` is the number of scored suite passes. The default is 1. The allowed range is 1 to 8. The clock is the wall time of these passes.
- `--timeout-secs` is the benchmark request budget in whole seconds. The default is 60. The allowed range is 1 to 300. Normal local calls stay at a 2 second default and a 60 second cap.

The command prints one summary line. The line has the model id, byte counts, timings, tool counts, and the fixed status labels. It does not have prompt text. It does not have answer text. It does not have a secret.

## The suite and the clock

The suite has five tool calls. Each prompt tells the model to return one JSON object and no other text. Each prompt names the tool, the field types, and one concrete value. A string field must be a non-empty string. A number field must be a JSON number. A boolean field must be `true` or `false`. A string in a number field does not pass. A string in a boolean field does not pass. A fenced answer does not pass. A `<think>` tag does not pass. The harness does not strip either wrapper.

The bench sends `stream` true to `/v1/chat/completions`. It also sends `stream_options.include_usage` true, `response_format` `json_object`, and `temperature` 0. The server README documents `response_format` with `{"type": "json_object"}`: https://github.com/ggml-org/llama.cpp/blob/master/tools/server/README.md. The normal local client does not send those two bench fields.

`elapsed_ms` is the wall-clock time of the timed repeats. The clock starts after warm-up. The clock stops before the second peak read.

`ttft_ms` is the integer mean of the scored requests. For one request, the clock starts when the client sends the request. The clock stops at the first non-empty assistant content delta. Add those millisecond values. Divide by the number of scored requests. The division drops the remainder. Warm-up requests are not in the sum and not in the count. A missing first token fails closed.

`tokens_per_second` uses completion tokens from the server. The bench reads `timings.predicted_n` when that field is a positive integer. Otherwise it reads `usage.completion_tokens` when that field is a positive integer. A missing count fails closed. The bench does not count characters. Add the completion tokens from each scored request. Multiply that sum by 1000. Divide by `elapsed_ms`. That divisor is the full wall time of the scored repeats. The time includes prompt processing. Warm-up tokens are not in the sum. This note states no target rate.

## The record

A passing record has all of these:

- `peak_rss_bytes` is from 1 byte through `16 * 1024 * 1024 * 1024`.
- `tokens_per_second` is present.
- `ttft_ms` is present.
- `tool_pass` equals `tool_total`.
- `loop_depth_status` is `runtime-default` or `applied`.

`loop_depth` is the requested depth. An empty depth means the runtime default. `loop_depth_status` is one of `runtime-default`, `applied`, `unsupported`, and `failed`.

When the caller already has a peak RSS, a value of 0 or a value above the gate returns an error before a model call. The command checks the status file before a model call. It records the peak from the read after the timed repeats. A peak outside the gate is not a pin.

The summary stores the model id, byte counts, timings, tool counts, and the fixed status labels. It does not store prompt text, answer text, or a secret.
