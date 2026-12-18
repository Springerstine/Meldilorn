# Design: looped-transformer benchmark harness

The harness is a function in `meldi-core`. It takes `LocalModelPort` and a `BenchInput`. The local crate re-exports that function. Tests use an in-process stub. The real `LocalClient` still fails closed before HTTP when a depth is set.

Peak RSS is an input. The helper `peak_rss_from_status` converts a `VmHWM` line from KiB to bytes. The gate is `16 * 1024 * 1024 * 1024` bytes. A larger value returns an error and does not call the port.

The tool suite is fixed. Each answer must be a JSON object with the expected tool name and required strings. The summary keeps pass, total, timings, bytes, the model id, and the loop status. It drops the prompt and the answer.

Loop status uses the existing audit labels: `runtime-default`, `applied`, `unsupported`, and `failed`. This slice does not add a runtime that applies depth.

Profile-list text uses the existing strict JSON parser in the core. The page no longer splits on `},{`.

`save_profile` still writes the allow row before the store write. When that write fails, it appends a deny row for the same action. The deny row has no prompt.
