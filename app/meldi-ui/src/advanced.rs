// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Advanced mode. A workflow graph and a diff that shows only the visible rows.

use meldi_core::{visible_diff, DiffRow, WorkflowGraph};

pub struct AdvancedScreen {
    pub graph_label: &'static str,
    pub graph_help: &'static str,
    pub current_step: String,
    pub node_ids: Vec<String>,
    pub diff_label: &'static str,
    pub diff_help: &'static str,
    pub diff_total: usize,
    pub diff_lines: Vec<String>,
}

pub fn advanced_screen(
    graph: &WorkflowGraph,
    rows: &[DiffRow],
    start: usize,
    window: usize,
) -> AdvancedScreen {
    let view = visible_diff(rows, start, window);
    AdvancedScreen {
        graph_label: "Workflow",
        graph_help: "This is the graph of steps for the profile.",
        current_step: match graph.current_step() {
            Some(id) => id.to_string(),
            None if graph.is_stopped() => "stopped".to_string(),
            None => String::new(),
        },
        node_ids: graph.node_ids().into_iter().map(str::to_string).collect(),
        diff_label: "Changes",
        diff_help: "This list shows the visible lines of the change.",
        diff_total: view.total,
        diff_lines: view.rows.into_iter().map(|row| row.line).collect(),
    }
}

pub fn section_ids(advanced: bool) -> &'static [&'static str] {
    if advanced {
        &[
            "workflow",
            "diff",
            "profile-list",
            "profile-editor",
            "loop-depth",
        ]
    } else {
        &["profile-list", "profile-editor"]
    }
}

struct PageAudit;

impl meldi_core::AuditPort for PageAudit {
    fn append(&mut self, _row: meldi_core::AuditRow) -> Result<(), meldi_core::AuditError> {
        Ok(())
    }
}

pub fn page_graph() -> meldi_core::WorkflowGraph {
    let owner = "0123456789abcdef0123456789abcdef";
    let mut gate = meldi_core::WorkflowGate::new(owner, Box::new(PageAudit)).expect("owner");
    gate.add_step(owner, "read").expect("step");
    gate.graph().clone()
}

pub fn large_diff_fixture() -> Vec<DiffRow> {
    (0..2001)
        .map(|index| DiffRow {
            line: format!("row-{index}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{advanced_screen, large_diff_fixture, section_ids, PageAudit};
    use meldi_core::{WorkflowGate, WorkflowGraph};

    #[test]
    fn advanced_mode_renders_a_graph_and_only_the_visible_diff_rows() {
        let owner = "0123456789abcdef0123456789abcdef";
        let mut gate = WorkflowGate::new(owner, Box::new(PageAudit)).expect("owner");
        gate.add_step(owner, "read").expect("step");
        gate.add_agent_loop(owner, "loop", &["search"], 2)
            .expect("loop");
        gate.start(owner, "read").expect("start");
        let rows = large_diff_fixture();
        let screen = advanced_screen(gate.graph(), &rows, 0, 24);
        assert_eq!(screen.graph_label, "Workflow");
        assert!(screen.graph_help.ends_with('.'));
        assert_eq!(screen.current_step, "read");
        assert_eq!(
            screen.node_ids,
            vec!["read".to_string(), "loop".to_string()]
        );
        assert_eq!(screen.diff_total, 2001);
        assert_eq!(screen.diff_lines.len(), 24);
        assert!(screen.diff_lines.len() < screen.diff_total);
        assert_eq!(screen.diff_lines[0], "row-0");
        assert_eq!(screen.diff_lines[23], "row-23");
        let idle = WorkflowGraph::new();
        let idle_screen = advanced_screen(&idle, &rows, 0, 24);
        assert!(idle_screen.current_step.is_empty());
        assert_ne!(idle_screen.current_step, "stopped");
        assert!(!section_ids(false).contains(&"workflow"));
        assert!(!section_ids(false).contains(&"diff"));
        assert!(section_ids(true).contains(&"workflow"));
        assert!(section_ids(true).contains(&"diff"));
        assert!(section_ids(true).contains(&"loop-depth"));
        assert!(!section_ids(false).contains(&"loop-depth"));
    }
}
