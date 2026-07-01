use serde::{Deserialize, Serialize};
use std::env;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunCommand {
    pub label: String,
    pub program: String,
    pub args: Vec<String>,
    pub working_dir: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunnerResolution {
    pub language: Option<String>,
    pub command: Option<RunCommand>,
    pub missing_tools: Vec<String>,
    pub notes: Vec<String>,
}

pub fn resolve_run_command(file: &Path, project_root: &Path) -> RunnerResolution {
    let Some(language) = detect_language(file) else {
        return RunnerResolution {
            language: None,
            command: None,
            missing_tools: Vec::new(),
            notes: vec!["No run recipe is registered for this file type.".to_string()],
        };
    };

    let candidates = candidates_for(language, file, project_root);
    let mut missing_tools = Vec::new();

    for candidate in candidates {
        if command_exists(&candidate.probe_program) {
            return RunnerResolution {
                language: Some(language.to_string()),
                command: Some(candidate.command),
                missing_tools,
                notes: candidate.notes,
            };
        }
        missing_tools.push(candidate.probe_program);
    }

    RunnerResolution {
        language: Some(language.to_string()),
        command: None,
        missing_tools,
        notes: vec!["Install one of the listed local tools, then run again.".to_string()],
    }
}

pub fn detect_language(file: &Path) -> Option<&'static str> {
    let file_name = file.file_name().and_then(OsStr::to_str).unwrap_or_default();
    let ext = file
        .extension()
        .and_then(OsStr::to_str)
        .unwrap_or_default()
        .to_ascii_lowercase();

    match file_name {
        "Cargo.toml" => return Some("Rust"),
        "Makefile" => return Some("Make"),
        _ => {}
    }

    match ext.as_str() {
        "py" => Some("Python"),
        "rs" => Some("Rust"),
        "js" | "mjs" | "cjs" => Some("JavaScript"),
        "ts" | "tsx" => Some("TypeScript"),
        "go" => Some("Go"),
        "c" => Some("C"),
        "cc" | "cpp" | "cxx" => Some("C++"),
        "java" => Some("Java"),
        "cs" => Some("C#"),
        "php" => Some("PHP"),
        "rb" => Some("Ruby"),
        "lua" => Some("Lua"),
        "sh" | "bash" | "zsh" => Some("Shell"),
        "ps1" => Some("PowerShell"),
        "r" => Some("R"),
        "jl" => Some("Julia"),
        "ipynb" => Some("Jupyter Notebook"),
        _ => None,
    }
}

pub fn command_exists(program: &str) -> bool {
    let program_path = Path::new(program);
    if program_path.components().count() > 1 {
        return program_path.is_file();
    }

    let Some(paths) = env::var_os("PATH") else {
        return false;
    };

    let executable_names = executable_names(program);
    env::split_paths(&paths).any(|dir| {
        executable_names
            .iter()
            .map(|name| dir.join(name))
            .any(|candidate| candidate.is_file())
    })
}

struct Candidate {
    probe_program: String,
    command: RunCommand,
    notes: Vec<String>,
}

fn candidates_for(language: &str, file: &Path, project_root: &Path) -> Vec<Candidate> {
    let working_dir = project_root.to_path_buf();
    let file_arg = file.display().to_string();
    let mut candidates = Vec::new();

    match language {
        "Python" => {
            if cfg!(windows) {
                direct(
                    &mut candidates,
                    "py",
                    "Python",
                    ["-3", &file_arg],
                    &working_dir,
                );
            }
            direct(
                &mut candidates,
                "python3",
                "Python",
                [&file_arg],
                &working_dir,
            );
            direct(
                &mut candidates,
                "python",
                "Python",
                [&file_arg],
                &working_dir,
            );
        }
        "Rust" => {
            if let Some(manifest) = find_upwards(
                file.parent().unwrap_or(project_root),
                project_root,
                "Cargo.toml",
            ) {
                direct(
                    &mut candidates,
                    "cargo",
                    "Cargo run",
                    ["run", "--manifest-path", &manifest.display().to_string()],
                    &working_dir,
                );
            }
            let output = run_output_path(project_root, file);
            let command_line = compile_then_run("rustc", file, &output);
            shell(
                &mut candidates,
                "rustc",
                "Rust single file",
                command_line,
                &working_dir,
            );
        }
        "JavaScript" => {
            direct(
                &mut candidates,
                "node",
                "Node.js",
                [&file_arg],
                &working_dir,
            );
            direct(&mut candidates, "bun", "Bun", [&file_arg], &working_dir);
        }
        "TypeScript" => {
            direct(&mut candidates, "tsx", "TSX", [&file_arg], &working_dir);
            direct(
                &mut candidates,
                "deno",
                "Deno",
                ["run", "--allow-read", &file_arg],
                &working_dir,
            );
            direct(&mut candidates, "bun", "Bun", [&file_arg], &working_dir);
        }
        "Go" => direct(
            &mut candidates,
            "go",
            "Go run",
            ["run", &file_arg],
            &working_dir,
        ),
        "C" => {
            let output = run_output_path(project_root, file);
            for compiler in ["cc", "gcc", "clang"] {
                let command_line = compile_then_run(compiler, file, &output);
                shell(
                    &mut candidates,
                    compiler,
                    "C run",
                    command_line,
                    &working_dir,
                );
            }
        }
        "C++" => {
            let output = run_output_path(project_root, file);
            for compiler in ["c++", "g++", "clang++"] {
                let command_line = compile_then_run(compiler, file, &output);
                shell(
                    &mut candidates,
                    compiler,
                    "C++ run",
                    command_line,
                    &working_dir,
                );
            }
        }
        "Java" => direct(
            &mut candidates,
            "java",
            "Java source",
            [&file_arg],
            &working_dir,
        ),
        "C#" => {
            if let Some(project) = find_upwards(
                file.parent().unwrap_or(project_root),
                project_root,
                "*.csproj",
            ) {
                direct(
                    &mut candidates,
                    "dotnet",
                    ".NET project",
                    ["run", "--project", &project.display().to_string()],
                    &working_dir,
                );
            }
            direct(
                &mut candidates,
                "dotnet-script",
                "dotnet script",
                [&file_arg],
                &working_dir,
            );
        }
        "PHP" => direct(&mut candidates, "php", "PHP", [&file_arg], &working_dir),
        "Ruby" => direct(&mut candidates, "ruby", "Ruby", [&file_arg], &working_dir),
        "Lua" => direct(&mut candidates, "lua", "Lua", [&file_arg], &working_dir),
        "Shell" => direct(&mut candidates, "bash", "Bash", [&file_arg], &working_dir),
        "PowerShell" => {
            direct(
                &mut candidates,
                "pwsh",
                "PowerShell",
                ["-File", &file_arg],
                &working_dir,
            );
            direct(
                &mut candidates,
                "powershell",
                "Windows PowerShell",
                ["-File", &file_arg],
                &working_dir,
            );
        }
        "R" => direct(
            &mut candidates,
            "Rscript",
            "Rscript",
            [&file_arg],
            &working_dir,
        ),
        "Julia" => direct(&mut candidates, "julia", "Julia", [&file_arg], &working_dir),
        "Jupyter Notebook" => direct(
            &mut candidates,
            "jupyter",
            "Jupyter notebook",
            ["nbconvert", "--to", "notebook", "--execute", &file_arg],
            &working_dir,
        ),
        "Make" => direct(&mut candidates, "make", "Make", [], &working_dir),
        _ => {}
    }

    candidates
}

fn direct<const N: usize>(
    candidates: &mut Vec<Candidate>,
    program: &str,
    label: &str,
    args: [&str; N],
    working_dir: &Path,
) {
    candidates.push(Candidate {
        probe_program: program.to_string(),
        command: RunCommand {
            label: label.to_string(),
            program: program.to_string(),
            args: args.into_iter().map(str::to_string).collect(),
            working_dir: working_dir.to_path_buf(),
        },
        notes: Vec::new(),
    });
}

fn shell(
    candidates: &mut Vec<Candidate>,
    probe_program: &str,
    label: &str,
    command_line: String,
    working_dir: &Path,
) {
    let (program, args) = platform_shell(command_line);
    candidates.push(Candidate {
        probe_program: probe_program.to_string(),
        command: RunCommand {
            label: label.to_string(),
            program,
            args,
            working_dir: working_dir.to_path_buf(),
        },
        notes: Vec::new(),
    });
}

fn platform_shell(command_line: String) -> (String, Vec<String>) {
    if cfg!(windows) {
        ("cmd".to_string(), vec!["/C".to_string(), command_line])
    } else {
        ("sh".to_string(), vec!["-lc".to_string(), command_line])
    }
}

fn compile_then_run(compiler: &str, file: &Path, output: &Path) -> String {
    if cfg!(windows) {
        format!(
            "if not exist {} mkdir {} && {} {} -o {} && {}",
            shell_quote(output.parent().unwrap_or(Path::new("."))),
            shell_quote(output.parent().unwrap_or(Path::new("."))),
            compiler,
            shell_quote(file),
            shell_quote(output),
            shell_quote(output)
        )
    } else {
        format!(
            "mkdir -p {} && {} {} -o {} && {}",
            shell_quote(output.parent().unwrap_or(Path::new("."))),
            compiler,
            shell_quote(file),
            shell_quote(output),
            shell_quote(output)
        )
    }
}

fn shell_quote(path: &Path) -> String {
    let value = path.display().to_string();
    if cfg!(windows) {
        format!("\"{}\"", value.replace('"', "\\\""))
    } else {
        format!("'{}'", value.replace('\'', "'\\''"))
    }
}

fn run_output_path(project_root: &Path, file: &Path) -> PathBuf {
    let stem = file
        .file_stem()
        .and_then(OsStr::to_str)
        .map(sanitize_file_stem)
        .filter(|stem| !stem.is_empty())
        .unwrap_or_else(|| "run".to_string());
    let mut output = project_root.join(".mmidecy-runs").join(stem);
    if cfg!(windows) {
        output.set_extension("exe");
    }
    output
}

fn sanitize_file_stem(value: &str) -> String {
    value
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_'))
        .collect()
}

fn find_upwards(start: &Path, stop_at: &Path, file_name: &str) -> Option<PathBuf> {
    let mut current = start.to_path_buf();
    loop {
        if file_name == "*.csproj" {
            if let Ok(entries) = std::fs::read_dir(&current) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.extension().and_then(OsStr::to_str) == Some("csproj") {
                        return Some(path);
                    }
                }
            }
        } else {
            let candidate = current.join(file_name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }

        if current == stop_at || !current.pop() {
            break;
        }
    }

    None
}

fn executable_names(program: &str) -> Vec<String> {
    if !cfg!(windows) || Path::new(program).extension().is_some() {
        return vec![program.to_string()];
    }

    let pathext = env::var("PATHEXT").unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".to_string());
    let mut names = vec![program.to_string()];
    names.extend(
        pathext
            .split(';')
            .filter(|ext| !ext.is_empty())
            .map(|ext| format!("{program}{ext}")),
    );
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_common_languages() {
        assert_eq!(detect_language(Path::new("main.py")), Some("Python"));
        assert_eq!(detect_language(Path::new("lib.rs")), Some("Rust"));
        assert_eq!(detect_language(Path::new("query.sql")), None);
    }

    #[test]
    fn unknown_files_explain_no_recipe() {
        let resolution = resolve_run_command(Path::new("README.md"), Path::new("."));
        assert!(resolution.command.is_none());
        assert!(resolution.notes[0].contains("No run recipe"));
    }
}
