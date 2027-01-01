#![allow(dead_code)]

use std::path::{Path, PathBuf};

pub struct TempFile {
    path: PathBuf,
}

impl TempFile {
    pub fn new(filename: &str, content: &str) -> Self {
        let path = std::env::temp_dir().join(format!("causon-{}-{filename}", std::process::id()));
        std::fs::write(&path, content).expect("write temp file");
        Self { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

pub fn run(args: &[&str]) -> std::process::Output {
    std::process::Command::new(env!("CARGO_BIN_EXE_causon"))
        .args(args)
        .output()
        .expect("run causon")
}

pub fn continuous_data(length: usize) -> (Vec<f64>, Vec<f64>) {
    let source: Vec<f64> = (0..length)
        .map(|i| (((i * 37 + 11) % 101) as f64) / 10.0 - 5.0)
        .collect();
    let target: Vec<f64> = (0..length)
        .map(|i| 0.6 * source[i.saturating_sub(1)] + (((i * 29 + 5) % 17) as f64) * 0.05)
        .collect();
    (source, target)
}

pub fn continuous_csv(length: usize) -> String {
    let (source, target) = continuous_data(length);
    let rows: String = source
        .iter()
        .zip(&target)
        .map(|(left, right)| format!("{left},{right}\n"))
        .collect();
    format!("X,Y\n{rows}")
}
