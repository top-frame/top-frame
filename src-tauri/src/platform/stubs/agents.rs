//! Windows and Linux stand-in for `agents` (AI coding agent processes, read through macOS libproc).
//! Nothing is observed here yet, so the list is always empty.
#![allow(dead_code)]

use serde::Serialize;
use std::time::Duration;

/// One process in a scan. Never produced on this platform.
pub struct Proc;

pub fn scan() -> Vec<Proc> {
    Vec::new()
}

pub fn any_named(_table: &[Proc], _names: &[String]) -> bool {
    false
}

pub fn label(name: &str) -> String {
    name.to_string()
}

#[derive(Default)]
pub struct Agents(());

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct AgentView {
    pub name: String,
    pub pid: i32,
    pub working: bool,
    pub quiet_secs: Option<u64>,
    pub started_at: u64,
    pub duration_secs: u64,
    pub peak_cpu_pct: f64,
    pub peak_system_gpu_pct: Option<f32>,
    pub thermal_throttling_observed: bool,
}

impl Agents {
    pub fn update(&mut self, _table: &[Proc], _names: &[String], _idle: Duration) -> Vec<String> {
        Vec::new()
    }

    pub fn resources(&mut self, _thermal: u8, _gpu: Option<f32>) {}

    pub fn recent(&self) -> impl Iterator<Item = &AgentView> {
        std::iter::empty()
    }

    pub fn working(&self, _idle: Duration) -> bool {
        false
    }

    pub fn view(&self, _idle: Duration) -> Vec<AgentView> {
        Vec::new()
    }
}
