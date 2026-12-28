// SPDX-License-Identifier: Apache-2.0 OR MIT
// `window.__TAURI__.core.invoke` is the public API when `withGlobalTauri` is true.
// https://v2.tauri.app/reference/config/#withglobaltauri
// https://v2.tauri.app/reference/javascript/api/namespacecore/
// This file does not read a listener token, a cert pin, or the local endpoint file.

use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = ["__TAURI__", "core"], js_name = invoke, catch)]
    async fn invoke(cmd: &str) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(js_namespace = ["__TAURI__", "core"], js_name = invoke, catch)]
    async fn invoke_args(cmd: &str, args: JsValue) -> Result<JsValue, JsValue>;
}

pub async fn app_version() -> Result<JsValue, JsValue> {
    invoke("app_version").await
}

pub async fn list_profiles() -> Result<JsValue, JsValue> {
    invoke("list_profiles").await
}

pub async fn list_templates() -> Result<JsValue, JsValue> {
    invoke("list_templates").await
}

pub async fn start_from_template(template_id: &str) -> Result<JsValue, JsValue> {
    invoke_args(
        "start_from_template",
        object(&[("templateId", template_id)])?,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn save_profile(
    id: &str,
    name: &str,
    kind: &str,
    model_name: &str,
    loop_depth: &str,
    tools: &str,
    save_choice: &str,
    copy_id: &str,
    offline_only: &str,
) -> Result<JsValue, JsValue> {
    invoke_args(
        "save_profile",
        object(&[
            ("id", id),
            ("name", name),
            ("kind", kind),
            ("modelName", model_name),
            ("loopDepth", loop_depth),
            ("tools", tools),
            ("saveChoice", save_choice),
            ("copyId", copy_id),
            ("offlineOnly", offline_only),
        ])?,
    )
    .await
}

pub async fn resume_profile(id: &str) -> Result<JsValue, JsValue> {
    invoke_args("resume_profile", object(&[("id", id)])?).await
}

pub async fn deny_profile(id: &str) -> Result<JsValue, JsValue> {
    invoke_args("deny_profile", object(&[("id", id)])?).await
}

pub async fn run_profile(id: &str, prompt: &str) -> Result<JsValue, JsValue> {
    invoke_args("run_profile", object(&[("id", id), ("prompt", prompt)])?).await
}

pub async fn export_profile(id: &str) -> Result<JsValue, JsValue> {
    invoke_args("export_profile", object(&[("id", id)])?).await
}

pub async fn import_profile(bundle: &str) -> Result<JsValue, JsValue> {
    invoke_args("import_profile", object(&[("bundle", bundle)])?).await
}

pub async fn pin_module(id: &str, module_id: &str, version: &str) -> Result<JsValue, JsValue> {
    invoke_args(
        "pin_module",
        object(&[("id", id), ("moduleId", module_id), ("version", version)])?,
    )
    .await
}

pub async fn list_versions(id: &str) -> Result<JsValue, JsValue> {
    invoke_args("list_versions", object(&[("id", id)])?).await
}

pub async fn diff_versions(
    id: &str,
    from_version: &str,
    to_version: &str,
) -> Result<JsValue, JsValue> {
    invoke_args(
        "diff_versions",
        object(&[
            ("id", id),
            ("fromVersion", from_version),
            ("toVersion", to_version),
        ])?,
    )
    .await
}

pub async fn rollback_profile(id: &str, version: &str) -> Result<JsValue, JsValue> {
    invoke_args(
        "rollback_profile",
        object(&[("id", id), ("version", version)])?,
    )
    .await
}

pub async fn copy_profile(from_id: &str, to_id: &str) -> Result<JsValue, JsValue> {
    invoke_args(
        "copy_profile",
        object(&[("fromId", from_id), ("toId", to_id)])?,
    )
    .await
}

pub async fn memory_mode(id: &str) -> Result<JsValue, JsValue> {
    invoke_args("memory_mode", object(&[("id", id)])?).await
}

pub async fn set_memory_mode(id: &str, mode: &str) -> Result<JsValue, JsValue> {
    invoke_args("set_memory_mode", object(&[("id", id), ("mode", mode)])?).await
}

pub async fn share_status(id: &str) -> Result<JsValue, JsValue> {
    invoke_args("share_status", object(&[("id", id)])?).await
}

pub async fn start_share(
    id: &str,
    receiver: &str,
    scope: &str,
    confirm: &str,
) -> Result<JsValue, JsValue> {
    invoke_args(
        "start_share",
        object(&[
            ("id", id),
            ("receiverId", receiver),
            ("scope", scope),
            ("confirm", confirm),
        ])?,
    )
    .await
}

pub async fn turn_off_share(id: &str) -> Result<JsValue, JsValue> {
    invoke_args("turn_off_share", object(&[("id", id)])?).await
}

pub async fn choose_share(id: &str, choice: &str) -> Result<JsValue, JsValue> {
    invoke_args("choose_share", object(&[("id", id), ("choice", choice)])?).await
}

pub async fn list_memory(id: &str) -> Result<JsValue, JsValue> {
    invoke_args("list_memory", object(&[("id", id)])?).await
}

pub async fn export_memory(id: &str) -> Result<JsValue, JsValue> {
    invoke_args("export_memory", object(&[("id", id)])?).await
}

pub async fn delete_memory(id: &str) -> Result<JsValue, JsValue> {
    invoke_args("delete_memory", object(&[("id", id)])?).await
}

pub async fn list_tool_catalog(id: &str) -> Result<JsValue, JsValue> {
    invoke_args("list_tool_catalog", object(&[("id", id)])?).await
}

pub async fn list_policy_rules(id: &str) -> Result<JsValue, JsValue> {
    invoke_args("list_policy_rules", object(&[("id", id)])?).await
}

pub async fn save_tool_enabled(id: &str, name: &str, enabled: &str) -> Result<JsValue, JsValue> {
    invoke_args(
        "save_tool_enabled",
        object(&[("id", id), ("name", name), ("enabled", enabled)])?,
    )
    .await
}

pub async fn save_policy_rule(id: &str, tool: &str, rule: &str) -> Result<JsValue, JsValue> {
    invoke_args(
        "save_policy_rule",
        object(&[("id", id), ("tool", tool), ("rule", rule)])?,
    )
    .await
}

pub async fn load_view(id: &str) -> Result<JsValue, JsValue> {
    invoke_args("load_view", object(&[("id", id)])?).await
}

pub async fn save_persona(id: &str, prompt: &str, persona: &str) -> Result<JsValue, JsValue> {
    invoke_args(
        "save_persona",
        object(&[("id", id), ("prompt", prompt), ("persona", persona)])?,
    )
    .await
}

pub async fn read_model_picker(id: &str) -> Result<JsValue, JsValue> {
    invoke_args("read_model_picker", object(&[("id", id)])?).await
}

#[allow(clippy::too_many_arguments)]
pub async fn save_model_picker(
    id: &str,
    kind: &str,
    name: &str,
    loop_depth: &str,
    endpoint_url: &str,
) -> Result<JsValue, JsValue> {
    invoke_args(
        "save_model_picker",
        object(&[
            ("id", id),
            ("kind", kind),
            ("name", name),
            ("loopDepth", loop_depth),
            ("endpointUrl", endpoint_url),
        ])?,
    )
    .await
}

pub async fn read_hosted_picker(id: &str) -> Result<JsValue, JsValue> {
    invoke_args("read_hosted_picker", object(&[("id", id)])?).await
}

pub async fn save_hosted_picker(
    id: &str,
    kind: &str,
    name: &str,
    key_name: &str,
) -> Result<JsValue, JsValue> {
    invoke_args(
        "save_hosted_picker",
        object(&[
            ("id", id),
            ("kind", kind),
            ("name", name),
            ("keyName", key_name),
        ])?,
    )
    .await
}

fn object(pairs: &[(&str, &str)]) -> Result<JsValue, JsValue> {
    let object = js_sys::Object::new();
    for (key, value) in pairs {
        js_sys::Reflect::set(&object, &JsValue::from_str(key), &JsValue::from_str(value))?;
    }
    Ok(object.into())
}
