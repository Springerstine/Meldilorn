// SPDX-License-Identifier: Apache-2.0 OR MIT
// `window.__TAURI__.core.invoke` is the public API when `withGlobalTauri` is true.
// https://v2.tauri.app/reference/config/#withglobaltauri
// https://v2.tauri.app/reference/javascript/api/namespacecore/

use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = ["__TAURI__", "core"], js_name = invoke, catch)]
    async fn invoke(cmd: &str) -> Result<JsValue, JsValue>;
}

pub async fn app_version() -> Result<JsValue, JsValue> {
    invoke("app_version").await
}
