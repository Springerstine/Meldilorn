// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Workflow graph and a visible diff window.
//! This module does not listen and it does not open a socket.

/// One step in a workflow graph.
#[derive(Clone, PartialEq, Eq)]
pub struct WorkflowNode {
    id: String,
    kind: NodeKind,
    tools: Vec<String>,
    budget: u32,
    used: u32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum NodeKind {
    Step,
    AgentLoop,
}

impl WorkflowNode {
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn is_agent_loop(&self) -> bool {
        self.kind == NodeKind::AgentLoop
    }
}

/// A graph of steps. One node can be an agent loop.
#[derive(Clone, PartialEq, Eq)]
pub struct WorkflowGraph {
    nodes: Vec<WorkflowNode>,
    edges: Vec<(String, String)>,
    current: Option<String>,
    paused: bool,
    stopped: bool,
    pause_key: u64,
}

/// Why a workflow call failed. The text is fixed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkflowDeny {
    UnknownNode,
    DuplicateNode,
    BadName,
    Capped,
    NotOwner,
    NotRunning,
    Paused,
    Stopped,
    ToolDenied,
    BudgetSpent,
    AuditFailed,
}

impl std::fmt::Display for WorkflowDeny {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let text = match self {
            Self::UnknownNode => "the workflow step is missing",
            Self::DuplicateNode => "the workflow step already exists",
            Self::BadName => "the workflow name is not allowed",
            Self::Capped => "the workflow limit is reached",
            Self::NotOwner => "the caller is not the owner",
            Self::NotRunning => "the workflow is not running",
            Self::AuditFailed => "the workflow audit row was not written",
            Self::Paused => "the workflow is paused",
            Self::Stopped => "the workflow is stopped",
            Self::ToolDenied => "the tool is not in the step list",
            Self::BudgetSpent => "the step budget is spent",
        };
        f.write_str(text)
    }
}

impl WorkflowGraph {
    pub fn new() -> Self {
        Self {
            nodes: Vec::new(),
            edges: Vec::new(),
            current: None,
            paused: false,
            stopped: false,
            pause_key: 0,
        }
    }

    pub(crate) fn set_pause_key(&mut self, key: u64) {
        self.pause_key = key;
    }

    pub(crate) fn pause_key(&self) -> u64 {
        self.pause_key
    }

    pub(crate) fn add_step(&mut self, id: &str) -> Result<(), WorkflowDeny> {
        self.add(id, NodeKind::Step, Vec::new(), 0)
    }

    pub(crate) fn add_agent_loop(
        &mut self,
        id: &str,
        tools: &[&str],
        budget: u32,
    ) -> Result<(), WorkflowDeny> {
        self.add(
            id,
            NodeKind::AgentLoop,
            tools.iter().map(|tool| (*tool).to_string()).collect(),
            budget,
        )
    }

    pub(crate) fn connect(&mut self, from: &str, to: &str) -> Result<(), WorkflowDeny> {
        if self.node(from).is_none() || self.node(to).is_none() {
            return Err(WorkflowDeny::UnknownNode);
        }
        self.edges.push((from.to_string(), to.to_string()));
        Ok(())
    }

    pub(crate) fn start(&mut self, id: &str) -> Result<(), WorkflowDeny> {
        if self.stopped {
            return Err(WorkflowDeny::Stopped);
        }
        if self.node(id).is_none() {
            return Err(WorkflowDeny::UnknownNode);
        }
        self.current = Some(id.to_string());
        self.paused = false;
        Ok(())
    }

    pub fn current_step(&self) -> Option<&str> {
        self.current.as_deref()
    }

    pub(crate) fn pause(&mut self) -> Result<(), WorkflowDeny> {
        if self.current.is_none() {
            return Err(WorkflowDeny::NotRunning);
        }
        self.paused = true;
        Ok(())
    }

    pub(crate) fn stop(&mut self) {
        self.stopped = true;
        self.paused = false;
        self.current = None;
    }

    pub fn is_paused(&self) -> bool {
        self.paused
    }

    pub fn is_stopped(&self) -> bool {
        self.stopped
    }

    pub fn node_ids(&self) -> Vec<&str> {
        self.nodes.iter().map(|node| node.id.as_str()).collect()
    }

    pub(crate) fn call_tool(&mut self, tool: &str) -> Result<(), WorkflowDeny> {
        self.running()?;
        let id = self.current.clone().ok_or(WorkflowDeny::NotRunning)?;
        let node = self
            .nodes
            .iter_mut()
            .find(|node| node.id == id)
            .ok_or(WorkflowDeny::UnknownNode)?;
        if node.kind != NodeKind::AgentLoop || !node.tools.iter().any(|name| name == tool) {
            return Err(WorkflowDeny::ToolDenied);
        }
        if node.used >= node.budget {
            return Err(WorkflowDeny::BudgetSpent);
        }
        node.used += 1;
        Ok(())
    }

    fn add(
        &mut self,
        id: &str,
        kind: NodeKind,
        tools: Vec<String>,
        budget: u32,
    ) -> Result<(), WorkflowDeny> {
        if crate::share::parse_scope_name(id).is_err() {
            return Err(WorkflowDeny::BadName);
        }
        if self.nodes.len() >= NODE_CAP {
            return Err(WorkflowDeny::Capped);
        }
        if kind == NodeKind::AgentLoop && budget > BUDGET_CAP {
            return Err(WorkflowDeny::Capped);
        }
        for tool in &tools {
            if crate::share::parse_scope_name(tool).is_err()
                || crate::share::sharing_text_ok(tool).is_err()
            {
                return Err(WorkflowDeny::BadName);
            }
        }
        if self.node(id).is_some() {
            return Err(WorkflowDeny::DuplicateNode);
        }
        self.nodes.push(WorkflowNode {
            id: id.to_string(),
            kind,
            tools,
            budget,
            used: 0,
        });
        Ok(())
    }

    fn node(&self, id: &str) -> Option<&WorkflowNode> {
        self.nodes.iter().find(|node| node.id == id)
    }

    fn running(&self) -> Result<(), WorkflowDeny> {
        if self.stopped {
            return Err(WorkflowDeny::Stopped);
        }
        if self.paused {
            return Err(WorkflowDeny::Paused);
        }
        if self.current.is_none() {
            return Err(WorkflowDeny::NotRunning);
        }
        Ok(())
    }
}

impl Default for WorkflowGraph {
    fn default() -> Self {
        Self::new()
    }
}

/// One pre-aligned diff row. The view does not compute a diff.
#[derive(Clone, PartialEq, Eq)]
pub struct DiffRow {
    pub line: String,
}

/// The rows a window can show. `total` is the fixture size.
#[derive(Clone, PartialEq, Eq)]
pub struct VisibleDiff {
    pub total: usize,
    pub start: usize,
    pub rows: Vec<DiffRow>,
}

const NODE_CAP: usize = 32;
const BUDGET_CAP: u32 = 64;
const DIFF_WINDOW_CAP: usize = 64;

/// The owner path for a workflow. A caller who is not the owner is refused.
/// Tool deny, stop, and a spent budget each write one audit row.
pub struct WorkflowGate {
    owner_id: String,
    graph: WorkflowGraph,
    audit: Box<dyn crate::safety::AuditPort>,
}

impl WorkflowGate {
    pub fn new(
        owner_id: &str,
        audit: Box<dyn crate::safety::AuditPort>,
    ) -> Result<Self, WorkflowDeny> {
        crate::share::valid_owner_id(owner_id).map_err(|_| WorkflowDeny::NotOwner)?;
        Ok(Self {
            owner_id: owner_id.to_string(),
            graph: WorkflowGraph::new(),
            audit,
        })
    }

    pub fn graph(&self) -> &WorkflowGraph {
        &self.graph
    }

    pub fn add_step(&mut self, caller: &str, id: &str) -> Result<(), WorkflowDeny> {
        self.owner(caller)?;
        self.graph.add_step(id)
    }

    pub fn add_agent_loop(
        &mut self,
        caller: &str,
        id: &str,
        tools: &[&str],
        budget: u32,
    ) -> Result<(), WorkflowDeny> {
        self.owner(caller)?;
        self.graph.add_agent_loop(id, tools, budget)
    }

    pub fn start(&mut self, caller: &str, id: &str) -> Result<(), WorkflowDeny> {
        self.owner(caller)?;
        self.graph.start(id)
    }

    pub fn pause(&mut self, caller: &str) -> Result<(), WorkflowDeny> {
        self.owner(caller)?;
        self.graph.pause()
    }

    pub fn connect(&mut self, caller: &str, from: &str, to: &str) -> Result<(), WorkflowDeny> {
        self.owner(caller)?;
        self.graph.connect(from, to)
    }

    pub fn stop(&mut self, caller: &str) -> Result<(), WorkflowDeny> {
        self.owner(caller)?;
        if self.graph.is_stopped() {
            return Ok(());
        }
        self.graph.stop();
        self.audit_one(crate::safety::Outcome::Allow, "workflow-stop")?;
        Ok(())
    }

    pub fn call_tool(&mut self, caller: &str, tool: &str) -> Result<(), WorkflowDeny> {
        self.owner(caller)?;
        match self.graph.call_tool(tool) {
            Err(WorkflowDeny::ToolDenied) => {
                self.audit_one(crate::safety::Outcome::Deny, "workflow-tool-deny")?;
                Err(WorkflowDeny::ToolDenied)
            }
            Err(WorkflowDeny::BudgetSpent) => {
                self.audit_one(crate::safety::Outcome::Deny, "workflow-budget-spent")?;
                Err(WorkflowDeny::BudgetSpent)
            }
            other => other,
        }
    }

    fn owner(&self, caller: &str) -> Result<(), WorkflowDeny> {
        if caller == self.owner_id {
            Ok(())
        } else {
            Err(WorkflowDeny::NotOwner)
        }
    }

    fn audit_one(
        &mut self,
        outcome: crate::safety::Outcome,
        label: &'static str,
    ) -> Result<(), WorkflowDeny> {
        let row = crate::safety::AuditRow::workflow_event(&self.owner_id, outcome, label);
        self.audit
            .append(row)
            .map_err(|_| WorkflowDeny::AuditFailed)
    }
}

/// Return only the rows inside the window. Rows outside the window are not copied.
/// The window is capped at 64 rows. That cap is a slice limit.
pub fn visible_diff(rows: &[DiffRow], start: usize, window: usize) -> VisibleDiff {
    let window = window.min(DIFF_WINDOW_CAP);
    let total = rows.len();
    if window == 0 || start >= total {
        return VisibleDiff {
            total,
            start,
            rows: Vec::new(),
        };
    }
    let end = start.saturating_add(window).min(total);
    VisibleDiff {
        total,
        start,
        rows: rows[start..end].to_vec(),
    }
}

#[cfg(test)]
mod tests {
    use super::{visible_diff, DiffRow, WorkflowDeny, WorkflowGate, WorkflowGraph};
    use std::time::Instant;

    const OWNER: &str = "0123456789abcdef0123456789abcdef";

    fn row(index: usize) -> DiffRow {
        DiffRow {
            line: format!("row-{index}"),
        }
    }

    #[test]
    fn a_graph_holds_a_step_and_an_agent_loop() {
        let mut graph = WorkflowGraph::new();
        graph.add_step("read").expect("step");
        graph.add_agent_loop("loop", &["search"], 2).expect("loop");
        graph.connect("read", "loop").expect("edge");
        assert_eq!(graph.node_ids(), vec!["read", "loop"]);
        let loop_node = graph.nodes.iter().find(|node| node.id == "loop").unwrap();
        assert!(loop_node.is_agent_loop());
    }

    #[test]
    fn an_agent_loop_rejects_an_outside_tool_and_a_spent_budget() {
        let mut graph = WorkflowGraph::new();
        graph.add_agent_loop("loop", &["search"], 1).expect("loop");
        graph.start("loop").expect("start");
        assert_eq!(graph.current_step(), Some("loop"));
        assert_eq!(graph.call_tool("write"), Err(WorkflowDeny::ToolDenied));
        graph.call_tool("search").expect("once");
        assert_eq!(graph.call_tool("search"), Err(WorkflowDeny::BudgetSpent));
    }

    #[test]
    fn pause_and_stop_are_visible() {
        let mut graph = WorkflowGraph::new();
        graph.add_step("read").expect("step");
        graph.start("read").expect("start");
        graph.pause().expect("pause");
        assert!(graph.is_paused());
        assert_eq!(graph.current_step(), Some("read"));
        assert_eq!(graph.call_tool("search"), Err(WorkflowDeny::Paused));
        graph.stop();
        assert!(graph.is_stopped());
        assert_eq!(graph.current_step(), None);
    }

    #[test]
    fn the_diff_window_copies_only_visible_rows() {
        let rows: Vec<DiffRow> = (0..2001).map(row).collect();
        let started = Instant::now();
        let view = visible_diff(&rows, 10, 24);
        let elapsed_us = started.elapsed().as_micros();
        assert_eq!(view.total, 2001);
        assert_eq!(view.rows.len(), 24);
        assert_eq!(view.rows[0].line, "row-10");
        assert_eq!(view.rows[23].line, "row-33");
        assert!(view.rows.len() < view.total);
        let wide = visible_diff(&rows, 0, 1000);
        assert_eq!(wide.rows.len(), 64);
        eprintln!("measured_visible_diff_us={elapsed_us}");
    }

    #[test]
    fn stop_is_terminal_and_a_duplicate_name_is_its_own_error() {
        let mut graph = WorkflowGraph::new();
        graph.add_step("read").expect("step");
        assert_eq!(graph.add_step("read"), Err(WorkflowDeny::DuplicateNode));
        assert_eq!(graph.add_step("Read"), Err(WorkflowDeny::BadName));
        assert_eq!(
            graph.add_agent_loop("loop", &["Search"], 1),
            Err(WorkflowDeny::BadName)
        );
        assert_eq!(
            graph.add_agent_loop("loop", &["search"], 65),
            Err(WorkflowDeny::Capped)
        );
        graph.start("read").expect("start");
        graph.stop();
        assert_eq!(graph.start("read"), Err(WorkflowDeny::Stopped));
        assert!(graph.is_stopped());
    }

    #[test]
    fn the_owner_gate_writes_one_audit_row_for_deny_stop_and_budget() {
        use crate::safety::{AuditError, AuditPort, AuditRow};
        use std::sync::{Arc, Mutex};
        struct Rec(Arc<Mutex<Vec<String>>>);
        impl AuditPort for Rec {
            fn append(&mut self, row: AuditRow) -> Result<(), AuditError> {
                self.0.lock().expect("rows").push(row.action().to_string());
                Ok(())
            }
        }
        let rows = Arc::new(Mutex::new(Vec::new()));
        let mut gate = WorkflowGate::new(OWNER, Box::new(Rec(rows.clone()))).expect("owner");
        assert!(WorkflowGate::new("owner", Box::new(Rec(rows.clone()))).is_err());
        assert_eq!(gate.add_step("other", "read"), Err(WorkflowDeny::NotOwner));
        gate.add_agent_loop(OWNER, "loop", &["search"], 1)
            .expect("loop");
        gate.connect(OWNER, "loop", "loop").expect("edge");
        gate.start(OWNER, "loop").expect("start");
        gate.pause("other").expect_err("not owner");
        gate.pause(OWNER).expect("pause");
        gate.start(OWNER, "loop").expect("resume");
        assert_eq!(
            gate.call_tool(OWNER, "write"),
            Err(WorkflowDeny::ToolDenied)
        );
        gate.call_tool(OWNER, "search").expect("once");
        assert_eq!(
            gate.call_tool(OWNER, "search"),
            Err(WorkflowDeny::BudgetSpent)
        );
        gate.stop(OWNER).expect("stop");
        assert!(gate.graph().is_stopped());
        assert_eq!(gate.graph().current_step(), None);
        assert_eq!(
            rows.lock().expect("rows").clone(),
            vec![
                "workflow-tool-deny".to_string(),
                "workflow-budget-spent".to_string(),
                "workflow-stop".to_string(),
            ]
        );
    }

    #[test]
    fn a_failed_stop_audit_still_leaves_the_run_stopped() {
        use crate::safety::{AuditError, AuditPort, AuditRow};
        struct Boom;
        impl AuditPort for Boom {
            fn append(&mut self, _row: AuditRow) -> Result<(), AuditError> {
                Err(AuditError)
            }
        }
        let mut gate = WorkflowGate::new(OWNER, Box::new(Boom)).expect("owner");
        gate.add_step(OWNER, "read").expect("step");
        gate.start(OWNER, "read").expect("start");
        assert_eq!(gate.stop(OWNER), Err(WorkflowDeny::AuditFailed));
        assert!(gate.graph().is_stopped());
        assert_eq!(gate.graph().current_step(), None);
    }
}
