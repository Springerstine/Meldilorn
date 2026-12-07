// SPDX-License-Identifier: Apache-2.0 OR MIT

/// What the runner does after the candle attempt. Ort is the fallback.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AfterCandle {
    Done,
    TryOrt,
    StopNoOrtFile,
}

pub fn after_candle(candle_ok: bool, onnx_exists: bool) -> AfterCandle {
    if candle_ok {
        AfterCandle::Done
    } else if onnx_exists {
        AfterCandle::TryOrt
    } else {
        AfterCandle::StopNoOrtFile
    }
}
