use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceFile {
    pub path: PathBuf,
    pub display_path: String,
}

pub fn collect_workspace_files(root: &Path, max_files: usize) -> Vec<WorkspaceFile> {
    let mut files = Vec::new();
    collect(root, root, max_files, &mut files);
    files.sort_by(|left, right| left.display_path.cmp(&right.display_path));
    files
}

fn collect(root: &Path, dir: &Path, max_files: usize, files: &mut Vec<WorkspaceFile>) {
    if files.len() >= max_files {
        return;
    }

    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };

    for entry in entries.flatten() {
        if files.len() >= max_files {
            break;
        }

        let path = entry.path();
        if should_skip(&path) {
            continue;
        }

        if path.is_dir() {
            collect(root, &path, max_files, files);
        } else if path.is_file() {
            let display_path = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .display()
                .to_string();
            files.push(WorkspaceFile { path, display_path });
        }
    }
}

fn should_skip(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
        return false;
    };

    matches!(
        name,
        ".git"
            | ".mmidecy-runs"
            | "target"
            | "node_modules"
            | ".venv"
            | "venv"
            | "__pycache__"
            | ".pytest_cache"
            | ".mypy_cache"
            | ".ruff_cache"
            | ".DS_Store"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skip_list_contains_private_runtime_dirs() {
        assert!(should_skip(Path::new(".git")));
        assert!(should_skip(Path::new(".mmidecy-runs")));
        assert!(!should_skip(Path::new("src")));
    }
}
