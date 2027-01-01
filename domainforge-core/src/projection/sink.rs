//! Shared artifact sink for every projection family.
//!
//! Where emitted artifacts go: a directory (CLI) or an in-memory map keyed by
//! relative path (language bindings, wasm-safe — no filesystem access). Every
//! renderer writes through this one type so the CLI and the binding surfaces
//! stay byte-for-byte identical.

use std::collections::BTreeMap;
use std::path::Path;

/// Write one artifact under the output root, path-traversal-safe.
pub enum ArtifactSink<'a> {
    Dir(&'a Path),
    Memory {
        prefix: String,
        map: &'a mut BTreeMap<String, String>,
    },
}

impl ArtifactSink<'_> {
    pub fn write(&mut self, rel: &str, content: &str) -> Result<(), String> {
        match self {
            ArtifactSink::Dir(root) => write_artifact(root, rel, content),
            ArtifactSink::Memory { prefix, map } => {
                map.insert(format!("{prefix}{rel}"), content.to_string());
                Ok(())
            }
        }
    }
}

impl ArtifactSink<'_> {
    /// Whether something is already at `rel`. A dangling link counts, so it is never written through.
    pub fn exists(&self, rel: &str) -> bool {
        match self {
            ArtifactSink::Dir(root) => root.join(rel).symlink_metadata().is_ok(),
            ArtifactSink::Memory { prefix, map } => map.contains_key(&format!("{prefix}{rel}")),
        }
    }

    /// Write files that belong together. Nothing already there is touched until every file is ready beside its place.
    pub fn write_together(&mut self, files: &[(&str, String)]) -> Result<(), String> {
        let root = match self {
            ArtifactSink::Dir(root) => *root,
            ArtifactSink::Memory { .. } => {
                return files
                    .iter()
                    .try_for_each(|(rel, text)| self.write(rel, text));
            }
        };
        // Two runs into one folder never share a waiting file.
        static CALLS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let call = CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let partial = |rel: &str| format!("{rel}.{}-{call}.partial", std::process::id());
        let waiting = |rel: &str| root.join(partial(rel));
        let done = files
            .iter()
            .try_for_each(|(rel, text)| {
                if root.join(rel).is_dir() {
                    return Err(format!("{rel} is a folder"));
                }
                write_artifact(root, &partial(rel), text)
            })
            .and_then(|()| {
                files.iter().try_for_each(|(rel, _)| {
                    std::fs::rename(waiting(rel), root.join(rel))
                        .map_err(|e| format!("failed to place {rel}: {e}"))
                })
            });
        if done.is_err() {
            for (rel, _) in files {
                let _ = std::fs::remove_file(waiting(rel));
            }
        }
        done
    }
}

pub(crate) fn write_artifact(root: &Path, rel: &str, content: &str) -> Result<(), String> {
    let abs = root.join(rel);
    crate::projection::protobuf::validate_output_path(root, &abs)?;
    if let Some(parent) = abs.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("failed to create {}: {e}", parent.display()))?;
    }
    std::fs::write(&abs, content).map_err(|e| format!("failed to write {}: {e}", abs.display()))
}
