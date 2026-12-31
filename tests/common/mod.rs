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
