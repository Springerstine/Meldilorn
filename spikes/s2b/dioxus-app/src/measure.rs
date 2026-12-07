// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::cell::Cell;
use std::cell::RefCell;
use std::rc::Rc;

use spike_s2b_fixtures::{Clock, ClockCmd};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use wasm_bindgen::JsValue;

static STARTED: std::sync::OnceLock<f64> = std::sync::OnceLock::new();

pub struct Actions {
    pub pan: Rc<dyn Fn()>,
    pub show_diff: Rc<dyn Fn()>,
}

pub fn now_ms() -> f64 {
    web_sys::window()
        .and_then(|window| window.performance())
        .map(|perf| perf.now())
        .unwrap_or(0.0)
}

pub fn mark_start() {
    let _ = STARTED.set(now_ms());
}

pub fn started_ms() -> f64 {
    STARTED.get().copied().unwrap_or_else(now_ms)
}

pub fn measure_mode() -> bool {
    web_sys::window()
        .and_then(|window| window.location().search().ok())
        .is_some_and(|query| query.contains("measure=1"))
}

pub fn publish(json: &str) {
    if let Some(el) = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|doc| doc.get_element_by_id("spike-measure"))
    {
        el.set_text_content(Some(json));
    }
    web_sys::console::log_1(&JsValue::from_str(json));
}

pub fn scroll_into(id: &str) {
    if let Some(el) = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|doc| doc.get_element_by_id(id))
    {
        el.scroll_into_view();
    }
}

pub fn start(actions: Actions) {
    thread_local! {
        static STARTED_LOOP: Cell<bool> = const { Cell::new(false) };
    }
    if STARTED_LOOP.with(|flag| flag.replace(true)) {
        return;
    }
    let clock = Rc::new(RefCell::new(Clock::new(started_ms())));
    request_frame(clock, actions);
}

fn request_frame(clock: Rc<RefCell<Clock>>, actions: Actions) {
    let clock_for_tick = Rc::clone(&clock);
    let actions_for_tick = Actions {
        pan: Rc::clone(&actions.pan),
        show_diff: Rc::clone(&actions.show_diff),
    };
    let closure = Closure::once(move |t: f64| {
        let cmd = clock_for_tick.borrow_mut().on_frame(t);
        match cmd {
            ClockCmd::Wait | ClockCmd::Pan | ClockCmd::ShowDiff => {
                if cmd == ClockCmd::Pan {
                    (actions_for_tick.pan)();
                }
                if cmd == ClockCmd::ShowDiff {
                    (actions_for_tick.show_diff)();
                }
                request_frame(clock_for_tick, actions_for_tick);
            }
            ClockCmd::Finish => {
                let json = clock_for_tick.borrow().json();
                publish(&json);
            }
        }
    });
    if let Some(window) = web_sys::window() {
        let _ = window.request_animation_frame(closure.as_ref().unchecked_ref());
        closure.forget();
    }
}

pub fn shell_mode() -> bool {
    web_sys::window()
        .and_then(|window| window.location().search().ok())
        .is_some_and(|query| query.contains("shell=1"))
}

pub struct ShellJob {
    pub page: &'static str,
    pub pan: Rc<dyn Fn()>,
    pub show_diff: Rc<dyn Fn()>,
    pub show_graph: Rc<dyn Fn()>,
    pub peer_href: &'static str,
}

struct RunSample {
    pan_ms: f64,
    diff_ms: f64,
    camera_before: String,
    camera_changed: bool,
    diff_rows: u32,
}

struct Meta {
    job: ShellJob,
    resolution_ms: f64,
    circles: u32,
}

pub fn run_shell(job: ShellJob) {
    thread_local! {
        static STARTED_SHELL: Cell<bool> = const { Cell::new(false) };
    }
    if STARTED_SHELL.with(|flag| flag.replace(true)) {
        return;
    }
    let meta = Rc::new(Meta {
        job,
        resolution_ms: timer_resolution_ms(),
        circles: count_selector("circle"),
    });
    run_loops(0, Vec::new(), meta);
}

fn run_loops(index: u32, runs: Vec<RunSample>, meta: Rc<Meta>) {
    if index == 11 {
        finish_shell(runs, meta);
        return;
    }
    let before = attr("camera", "transform");
    let meta_for_pan = Rc::clone(&meta);
    time_layout(
        "camera",
        move || (meta_for_pan.job.pan)(),
        move |pan_ms| {
            let after = attr("camera", "transform");
            let camera_before = before.clone();
            let camera_changed = !camera_before.is_empty() && after != camera_before;
            let meta_for_diff = Rc::clone(&meta);
            time_layout(
                "diff-view",
                move || (meta_for_diff.job.show_diff)(),
                move |diff_ms| {
                    let diff_rows = count_selector(".diff-row");
                    (meta.job.show_graph)();
                    let record = index > 0;
                    after_microtask(move || {
                        let mut runs = runs;
                        if record {
                            runs.push(RunSample {
                                pan_ms,
                                diff_ms,
                                camera_before,
                                camera_changed,
                                diff_rows,
                            });
                        }
                        run_loops(index + 1, runs, meta);
                    });
                },
            );
        },
    );
}

fn finish_shell(runs: Vec<RunSample>, meta: Rc<Meta>) {
    let load = query_load();
    let line = format!(
        "{{\"page\":\"{}\",\"load\":{load},\"warmup_dropped\":true,\"paint_timed\":false,\"timer_resolution_ms\":{:.3},\"order\":\"A,C,A,C,A,C\",\"graph_circles\":{},\"runs\":[{}]}}",
        meta.job.page,
        meta.resolution_ms,
        meta.circles,
        runs_json(&runs),
    );
    publish(&line);
    let next = if load >= 6 {
        None
    } else {
        Some(format!("{}?shell=1&load={}", meta.job.peer_href, load + 1))
    };
    post_record_then(&line, next);
}

fn time_layout(
    element_id: &'static str,
    apply: impl FnOnce() + 'static,
    done: impl FnOnce(f64) + 'static,
) {
    let started = now_ms();
    apply();
    after_microtask(move || {
        if let Some(element) = web_sys::window()
            .and_then(|window| window.document())
            .and_then(|doc| doc.get_element_by_id(element_id))
        {
            let _rect = element.get_bounding_client_rect();
        }
        done(now_ms() - started);
    });
}

fn after_microtask(done: impl FnOnce() + 'static) {
    let closure = Closure::once(move |_| done());
    let _ = js_sys::Promise::resolve(&JsValue::UNDEFINED).then(&closure);
    closure.forget();
}

fn timer_resolution_ms() -> f64 {
    let mut best = f64::MAX;
    let mut previous = now_ms();
    for _ in 0..2000 {
        let now = now_ms();
        let delta = now - previous;
        if delta > 0.0 && delta < best {
            best = delta;
        }
        previous = now;
    }
    if best == f64::MAX {
        0.0
    } else {
        best
    }
}

fn query_load() -> u32 {
    let Some(search) = web_sys::window().and_then(|window| window.location().search().ok()) else {
        return 1;
    };
    for pair in search.trim_start_matches('?').split('&') {
        let mut parts = pair.splitn(2, '=');
        if parts.next() == Some("load") {
            return parts.next().unwrap_or("1").parse().unwrap_or(1);
        }
    }
    1
}

fn attr(id: &str, name: &str) -> String {
    web_sys::window()
        .and_then(|window| window.document())
        .and_then(|doc| doc.get_element_by_id(id))
        .and_then(|element| element.get_attribute(name))
        .unwrap_or_default()
}

fn count_selector(selector: &str) -> u32 {
    web_sys::window()
        .and_then(|window| window.document())
        .and_then(|doc| doc.query_selector_all(selector).ok())
        .map(|list| list.length())
        .unwrap_or(0)
}

fn json_escape(text: &str) -> String {
    text.replace('\\', "\\\\").replace('"', "\\\"")
}

fn runs_json(runs: &[RunSample]) -> String {
    runs.iter()
        .map(|run| {
            format!(
                "{{\"pan_ms\":{:.3},\"diff_render_ms\":{:.3},\"camera_before\":\"{}\",\"camera_changed\":{},\"diff_rows\":{}}}",
                run.pan_ms,
                run.diff_ms,
                json_escape(&run.camera_before),
                if run.camera_changed { "true" } else { "false" },
                run.diff_rows,
            )
        })
        .collect::<Vec<_>>()
        .join(",")
}

fn post_record_then(line: &str, next: Option<String>) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let Ok(internals) = js_sys::Reflect::get(&window, &JsValue::from_str("__TAURI_INTERNALS__"))
    else {
        return;
    };
    let Ok(invoke) = js_sys::Reflect::get(&internals, &JsValue::from_str("invoke")) else {
        return;
    };
    let Ok(func) = invoke.dyn_into::<js_sys::Function>() else {
        return;
    };
    let payload = js_sys::Object::new();
    if js_sys::Reflect::set(
        &payload,
        &JsValue::from_str("line"),
        &JsValue::from_str(line),
    )
    .is_err()
    {
        return;
    }
    let Ok(result) = func.call2(&internals, &JsValue::from_str("spike_record"), &payload) else {
        return;
    };
    if let Ok(promise) = result.dyn_into::<js_sys::Promise>() {
        let closure = Closure::once(move |_| navigate(next));
        let _ = promise.then(&closure);
        closure.forget();
    } else {
        navigate(next);
    }
}

fn navigate(next: Option<String>) {
    let Some(href) = next else {
        return;
    };
    if let Some(window) = web_sys::window() {
        let _ = window.location().set_href(&href);
    }
}
