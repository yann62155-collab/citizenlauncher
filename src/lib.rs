//! Code commun au launcher et à l'installateur Citizen.

pub mod config;
pub mod net;
pub mod java;
pub mod minecraft;
pub mod updater;
pub mod servers;
pub mod auth;
pub mod citizen_api;
pub mod targets;
pub mod theme;
pub mod status;
pub mod install_ui;

use std::sync::{Arc, Mutex};

/// État d'avancement partagé entre le fil de travail et l'interface.
#[derive(Default, Clone)]
pub struct ProgressState {
    pub step: String,
    pub done: u64,
    pub total: u64,
    pub log: Vec<String>,
    pub finished: bool,
    pub error: Option<String>,
}

#[derive(Clone, Default)]
pub struct Progress(pub Arc<Mutex<ProgressState>>);

impl Progress {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn step(&self, s: impl Into<String>) {
        let s = s.into();
        let mut p = self.0.lock().unwrap();
        p.log.push(s.clone());
        p.step = s;
        p.done = 0;
        p.total = 0;
    }
    pub fn log(&self, s: impl Into<String>) {
        let mut p = self.0.lock().unwrap();
        p.log.push(s.into());
        if p.log.len() > 400 {
            p.log.drain(0..100);
        }
    }
    pub fn set_total(&self, t: u64) {
        let mut p = self.0.lock().unwrap();
        p.total = t;
        p.done = 0;
    }
    pub fn inc(&self, n: u64) {
        self.0.lock().unwrap().done += n;
    }
    pub fn finish(&self, err: Option<String>) {
        let mut p = self.0.lock().unwrap();
        p.finished = true;
        if let Some(e) = &err {
            p.log.push(format!("ERREUR : {e}"));
        }
        p.error = err;
    }
    pub fn snapshot(&self) -> ProgressState {
        self.0.lock().unwrap().clone()
    }
    pub fn reset(&self) {
        *self.0.lock().unwrap() = ProgressState::default();
    }
}
