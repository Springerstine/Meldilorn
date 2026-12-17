// SPDX-License-Identifier: Apache-2.0 OR MIT

#![forbid(unsafe_code)]

//! Shared graph, diff, keyboard, and frame-clock data for spike S2b.
//! Both UI crates render this model. The product UI is not this crate.

pub const NODE_COUNT: usize = 500;
pub const EDGE_COUNT: usize = 1000;
pub const FILE_LINES: usize = 2000;
pub const PAN_STEP: f32 = 48.0;
pub const ZOOM_MIN: f32 = 0.25;
pub const ZOOM_MAX: f32 = 4.0;
const ZOOM_STEP: f32 = 1.25;
const PAN_SAMPLES: usize = 30;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeKind {
    Agent,
    Memory,
}

impl NodeKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Agent => "agent",
            Self::Memory => "memory",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct GraphNode {
    pub id: u32,
    pub kind: NodeKind,
    pub label: String,
    pub x: f32,
    pub y: f32,
}

impl GraphNode {
    pub fn name(&self) -> String {
        format!("{} {}", self.kind.as_str(), self.label)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GraphEdge {
    pub from: u32,
    pub to: u32,
    pub x1: f32,
    pub y1: f32,
    pub x2: f32,
    pub y2: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GraphModel {
    pub nodes: Vec<GraphNode>,
    pub edges: Vec<GraphEdge>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffRow {
    pub index: u32,
    pub left_no: u32,
    pub left_text: String,
    pub right_no: u32,
    pub right_text: String,
    pub changed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffModel {
    pub left_name: &'static str,
    pub right_name: &'static str,
    pub rows: Vec<DiffRow>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GraphCam {
    pub pan_x: f32,
    pub pan_y: f32,
    pub zoom: f32,
    pub selected: u32,
}

impl GraphCam {
    pub fn new() -> Self {
        Self {
            pan_x: 0.0,
            pan_y: 0.0,
            zoom: 1.0,
            selected: 0,
        }
    }
}

impl Default for GraphCam {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GraphCommand {
    PanLeft,
    PanRight,
    PanUp,
    PanDown,
    ZoomIn,
    ZoomOut,
    SelectPrev,
    SelectNext,
    SelectFirst,
    SelectLast,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DiffCam {
    pub row: u32,
}

impl DiffCam {
    pub fn new() -> Self {
        Self { row: 0 }
    }
}

impl Default for DiffCam {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiffCommand {
    Prev,
    Next,
    First,
    Last,
    PageUp,
    PageDown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ClockPhase {
    Pan,
    Diff,
    Done,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Clock {
    started: f64,
    boot: u8,
    prev: f64,
    phase: ClockPhase,
    pub first_render_ms: f64,
    pub pan_frame_ms: Vec<f64>,
    pub diff_render_ms: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClockCmd {
    Wait,
    Pan,
    ShowDiff,
    Finish,
}

pub fn heading() -> &'static str {
    "Meldilorn"
}

pub fn graph_keys_help() -> &'static str {
    "Arrows select a node. Shift plus an arrow pans. Plus and minus zoom."
}

pub fn diff_keys_help() -> &'static str {
    "Arrows move one row. Page up and page down move twenty rows. Home and End jump."
}

pub fn graph_summary() -> String {
    format!("{NODE_COUNT} nodes. {EDGE_COUNT} edges.")
}

pub fn diff_summary() -> String {
    format!("{FILE_LINES} lines in each file.")
}

pub fn graph_status(node: &GraphNode) -> String {
    format!("Selected {}", node.name())
}

pub fn diff_status(row: &DiffRow, len: u32) -> String {
    let mark = if row.changed { "changed" } else { "same" };
    format!("Row {} of {len}. {mark}.", row.index + 1)
}

pub fn graph_model() -> GraphModel {
    let cols = 25u32;
    let mut state = 0x5eed_u32;
    let mut nodes = Vec::with_capacity(NODE_COUNT);
    for id in 0..NODE_COUNT as u32 {
        let col = id % cols;
        let row = id / cols;
        let jx = ((lcg(&mut state) % 17) as f32) - 8.0;
        let jy = ((lcg(&mut state) % 17) as f32) - 8.0;
        let kind = if id % 2 == 0 {
            NodeKind::Agent
        } else {
            NodeKind::Memory
        };
        nodes.push(GraphNode {
            id,
            kind,
            label: format!("{}-{:03}", kind.as_str(), id),
            x: 80.0 + (col as f32) * 80.0 + jx,
            y: 80.0 + (row as f32) * 80.0 + jy,
        });
    }
    let mut edges = Vec::with_capacity(EDGE_COUNT);
    for id in 0..NODE_COUNT as u32 {
        for step in [1u32, 17u32] {
            let to = (id + step) % (NODE_COUNT as u32);
            let a = &nodes[id as usize];
            let b = &nodes[to as usize];
            edges.push(GraphEdge {
                from: id,
                to,
                x1: a.x,
                y1: a.y,
                x2: b.x,
                y2: b.y,
            });
        }
    }
    GraphModel { nodes, edges }
}

pub fn diff_model() -> DiffModel {
    let mut rows = Vec::with_capacity(FILE_LINES);
    for i in 0..FILE_LINES as u32 {
        let left_text = left_line(i);
        let right_text = right_line(i);
        let changed = left_text != right_text;
        rows.push(DiffRow {
            index: i,
            left_no: i + 1,
            left_text,
            right_no: i + 1,
            right_text,
            changed,
        });
    }
    DiffModel {
        left_name: "file-a.txt",
        right_name: "file-b.txt",
        rows,
    }
}

pub fn apply_graph_command(cam: &mut GraphCam, cmd: GraphCommand, node_count: u32) {
    match cmd {
        GraphCommand::PanLeft => cam.pan_x -= PAN_STEP,
        GraphCommand::PanRight => cam.pan_x += PAN_STEP,
        GraphCommand::PanUp => cam.pan_y -= PAN_STEP,
        GraphCommand::PanDown => cam.pan_y += PAN_STEP,
        GraphCommand::ZoomIn => cam.zoom = (cam.zoom * ZOOM_STEP).min(ZOOM_MAX),
        GraphCommand::ZoomOut => cam.zoom = (cam.zoom / ZOOM_STEP).max(ZOOM_MIN),
        GraphCommand::SelectPrev => {
            cam.selected = if cam.selected == 0 {
                node_count.saturating_sub(1)
            } else {
                cam.selected - 1
            };
        }
        GraphCommand::SelectNext => {
            if node_count == 0 {
                cam.selected = 0;
            } else {
                cam.selected = (cam.selected + 1) % node_count;
            }
        }
        GraphCommand::SelectFirst => cam.selected = 0,
        GraphCommand::SelectLast => cam.selected = node_count.saturating_sub(1),
    }
}

pub fn graph_command_from_key(key: &str, shift: bool) -> Option<GraphCommand> {
    if shift {
        return match key {
            "ArrowLeft" => Some(GraphCommand::PanLeft),
            "ArrowRight" => Some(GraphCommand::PanRight),
            "ArrowUp" => Some(GraphCommand::PanUp),
            "ArrowDown" => Some(GraphCommand::PanDown),
            _ => None,
        };
    }
    match key {
        "ArrowLeft" | "ArrowUp" => Some(GraphCommand::SelectPrev),
        "ArrowRight" | "ArrowDown" => Some(GraphCommand::SelectNext),
        "+" | "=" => Some(GraphCommand::ZoomIn),
        "-" | "_" => Some(GraphCommand::ZoomOut),
        "Home" => Some(GraphCommand::SelectFirst),
        "End" => Some(GraphCommand::SelectLast),
        _ => None,
    }
}

pub fn apply_diff_command(cam: &mut DiffCam, cmd: DiffCommand, len: u32) {
    if len == 0 {
        cam.row = 0;
        return;
    }
    let last = len - 1;
    match cmd {
        DiffCommand::Prev => cam.row = cam.row.saturating_sub(1),
        DiffCommand::Next => cam.row = (cam.row + 1).min(last),
        DiffCommand::First => cam.row = 0,
        DiffCommand::Last => cam.row = last,
        DiffCommand::PageUp => cam.row = cam.row.saturating_sub(20),
        DiffCommand::PageDown => cam.row = (cam.row + 20).min(last),
    }
}

pub fn diff_command_from_key(key: &str) -> Option<DiffCommand> {
    match key {
        "ArrowUp" | "ArrowLeft" => Some(DiffCommand::Prev),
        "ArrowDown" | "ArrowRight" => Some(DiffCommand::Next),
        "Home" => Some(DiffCommand::First),
        "End" => Some(DiffCommand::Last),
        "PageUp" => Some(DiffCommand::PageUp),
        "PageDown" => Some(DiffCommand::PageDown),
        _ => None,
    }
}

impl Clock {
    pub fn new(started: f64) -> Self {
        Self {
            started,
            boot: 0,
            prev: 0.0,
            phase: ClockPhase::Pan,
            first_render_ms: 0.0,
            pan_frame_ms: Vec::with_capacity(PAN_SAMPLES),
            diff_render_ms: 0.0,
        }
    }

    pub fn on_frame(&mut self, t: f64) -> ClockCmd {
        if self.boot < 2 {
            self.boot += 1;
            if self.boot == 2 {
                self.first_render_ms = t - self.started;
                self.prev = t;
                self.phase = ClockPhase::Pan;
                return ClockCmd::Pan;
            }
            self.prev = t;
            return ClockCmd::Wait;
        }
        match self.phase {
            ClockPhase::Pan => {
                self.pan_frame_ms.push(t - self.prev);
                self.prev = t;
                if self.pan_frame_ms.len() == PAN_SAMPLES {
                    self.phase = ClockPhase::Diff;
                    ClockCmd::ShowDiff
                } else {
                    ClockCmd::Pan
                }
            }
            ClockPhase::Diff => {
                self.diff_render_ms = t - self.prev;
                self.phase = ClockPhase::Done;
                ClockCmd::Finish
            }
            ClockPhase::Done => ClockCmd::Finish,
        }
    }

    pub fn json(&self) -> String {
        let mut pans = String::from("[");
        for (i, value) in self.pan_frame_ms.iter().enumerate() {
            if i > 0 {
                pans.push(',');
            }
            pans.push_str(&format!("{value:.3}"));
        }
        pans.push(']');
        format!(
            "{{\"first_render_ms\":{:.3},\"pan_frame_ms\":{pans},\"diff_render_ms\":{:.3}}}",
            self.first_render_ms, self.diff_render_ms
        )
    }
}

fn left_line(i: u32) -> String {
    format!("L {i:04} alpha beta gamma shared row for the diff view")
}

fn right_line(i: u32) -> String {
    if i.is_multiple_of(25) {
        format!("R {i:04} ALPHA changed gamma shared row for the diff view")
    } else {
        left_line(i)
    }
}

fn lcg(state: &mut u32) -> u32 {
    *state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    *state
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SampleSummary {
    pub min: f64,
    pub max: f64,
    pub median: f64,
    pub p90: f64,
}

/// Nearest-rank p90. Rank is `ceil(0.9 * n)`, 1-based.
pub fn summarize_samples(values: &[f64]) -> Option<SampleSummary> {
    if values.is_empty() || values.iter().any(|value| !value.is_finite()) {
        return None;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(|left, right| left.partial_cmp(right).unwrap_or(std::cmp::Ordering::Equal));
    let count = sorted.len();
    let median = if count % 2 == 1 {
        sorted[count / 2]
    } else {
        (sorted[count / 2 - 1] + sorted[count / 2]) / 2.0
    };
    let rank = ((0.9 * count as f64).ceil() as usize).clamp(1, count);
    Some(SampleSummary {
        min: sorted[0],
        max: sorted[count - 1],
        median,
        p90: sorted[rank - 1],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn graph_has_500_nodes_and_1000_edges() {
        let model = graph_model();
        assert_eq!(model.nodes.len(), NODE_COUNT);
        assert_eq!(model.edges.len(), EDGE_COUNT);
        let mut pairs = std::collections::BTreeSet::new();
        for edge in &model.edges {
            assert_ne!(edge.from, edge.to);
            assert!(pairs.insert((edge.from, edge.to)));
            assert!(edge.x1.is_finite() && edge.y2.is_finite());
        }
        assert_eq!(model.nodes[0].kind, NodeKind::Agent);
        assert_eq!(model.nodes[1].kind, NodeKind::Memory);
        assert_eq!(model.nodes[0].name(), "agent agent-000");
    }

    #[test]
    fn diff_has_two_files_of_2000_lines() {
        let model = diff_model();
        assert_eq!(model.rows.len(), FILE_LINES);
        assert_eq!(model.left_name, "file-a.txt");
        assert_eq!(model.right_name, "file-b.txt");
        let changed = model.rows.iter().filter(|row| row.changed).count();
        assert_eq!(changed, FILE_LINES / 25);
        assert_eq!(model.rows[0].left_no, 1);
        assert_eq!(model.rows[FILE_LINES - 1].left_no, FILE_LINES as u32);
        for row in &model.rows {
            assert!(!row.left_text.contains("http://"));
            assert!(!row.right_text.contains("https://"));
        }
    }

    #[test]
    fn keyboard_selects_pans_and_zooms() {
        let mut cam = GraphCam::new();
        let n = NODE_COUNT as u32;
        apply_graph_command(
            &mut cam,
            graph_command_from_key("ArrowRight", false).unwrap(),
            n,
        );
        assert_eq!(cam.selected, 1);
        apply_graph_command(
            &mut cam,
            graph_command_from_key("ArrowLeft", true).unwrap(),
            n,
        );
        assert_eq!(cam.pan_x, -PAN_STEP);
        apply_graph_command(&mut cam, graph_command_from_key("+", false).unwrap(), n);
        assert_eq!(cam.zoom, 1.25);
        apply_graph_command(&mut cam, graph_command_from_key("Home", false).unwrap(), n);
        assert_eq!(cam.selected, 0);
        apply_graph_command(
            &mut cam,
            graph_command_from_key("ArrowLeft", false).unwrap(),
            n,
        );
        assert_eq!(cam.selected, n - 1);
    }

    #[test]
    fn diff_keyboard_clamps() {
        let mut cam = DiffCam::new();
        let len = FILE_LINES as u32;
        apply_diff_command(&mut cam, diff_command_from_key("End").unwrap(), len);
        assert_eq!(cam.row, len - 1);
        apply_diff_command(&mut cam, diff_command_from_key("PageUp").unwrap(), len);
        assert_eq!(cam.row, len - 1 - 20);
        apply_diff_command(&mut cam, diff_command_from_key("Home").unwrap(), len);
        apply_diff_command(&mut cam, diff_command_from_key("ArrowUp").unwrap(), len);
        assert_eq!(cam.row, 0);
    }

    #[test]
    fn clock_records_thirty_pan_frames_then_the_diff() {
        let mut clock = Clock::new(10.0);
        let mut pans = 0;
        let mut showed = false;
        let mut finished = false;
        for step in 0..40 {
            let t = 10.0 + f64::from(step);
            match clock.on_frame(t) {
                ClockCmd::Pan => pans += 1,
                ClockCmd::ShowDiff => showed = true,
                ClockCmd::Finish => {
                    finished = true;
                    break;
                }
                ClockCmd::Wait => {}
            }
        }
        assert!(showed);
        assert!(finished);
        assert_eq!(pans, 30);
        assert_eq!(clock.pan_frame_ms.len(), 30);
        assert_eq!(clock.first_render_ms, 1.0);
        assert_eq!(clock.diff_render_ms, 1.0);
        let json = clock.json();
        assert!(json.contains("\"first_render_ms\":1.000"));
        assert!(json.contains("\"diff_render_ms\":1.000"));
    }

    #[test]
    fn sample_summary_uses_nearest_rank_p90() {
        let values: Vec<f64> = (1..=10).map(|value| value as f64).collect();
        let summary = summarize_samples(&values).unwrap();
        assert_eq!(summary.min, 1.0);
        assert_eq!(summary.max, 10.0);
        assert_eq!(summary.median, 5.5);
        assert_eq!(summary.p90, 9.0);
    }

    #[test]
    fn labels_stay_local() {
        let blob = format!(
            "{} {} {} {} {}",
            heading(),
            graph_summary(),
            diff_summary(),
            graph_keys_help(),
            diff_keys_help()
        );
        assert!(!blob.contains("http://"));
        assert!(!blob.contains("https://"));
    }
}
