//! Compose project discovery/actions and custom commands.
//!
//! OWNER: worker W5.
//!
//! Discovery only reads Docker labels; compose itself is driven by invoking the
//! `docker compose` CLI with argv arrays (never a shell string) so project and
//! service names cannot be interpreted by a shell. Every command runs on the
//! service runtime, never on the UI thread.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use bollard::Docker;
use bollard::query_parameters::ListContainersOptionsBuilder;

use crate::command::ComposeAction;
use crate::error::DockerError;
use crate::types::{ComposeProject, ComposeService, ContainerState};

/// Compose actions are allowed to pull images; give them a generous budget.
const COMPOSE_TIMEOUT: Duration = Duration::from_secs(120);
/// `config --format json` just resolves the model locally.
const INSPECT_TIMEOUT: Duration = Duration::from_secs(60);
/// Custom commands are for quick diagnostics, not long-running jobs.
const CUSTOM_TIMEOUT: Duration = Duration::from_secs(30);
/// Keep at most this much captured output in memory / messages.
const CUSTOM_OUTPUT_LIMIT: usize = 8 * 1024;
/// How much stderr we surface when a compose command fails.
const ERROR_TAIL_LINES: usize = 20;

/// Filenames `docker compose` itself looks for, in its own order.
pub(crate) const COMPOSE_FILES: [&str; 4] = [
    "compose.yaml",
    "compose.yml",
    "docker-compose.yaml",
    "docker-compose.yml",
];

const LABEL_PROJECT: &str = "com.docker.compose.project";
const LABEL_SERVICE: &str = "com.docker.compose.service";
const LABEL_WORKING_DIR: &str = "com.docker.compose.project.working_dir";
const LABEL_CONFIG_FILES: &str = "com.docker.compose.project.config_files";

pub(crate) async fn list(docker: &Docker) -> Result<Vec<ComposeProject>, DockerError> {
    // Own the query: W1 owns `containers::list`, and discovery here must keep
    // working even if that mapping evolves.
    let options = ListContainersOptionsBuilder::new().all(true).build();
    let items = docker
        .list_containers(Some(options))
        .await
        .map_err(DockerError::api)?;

    let mut projects: BTreeMap<(String, String), ComposeProject> = BTreeMap::new();
    for item in items {
        let labels = item.labels.unwrap_or_default();
        let Some(name) = labels
            .get(LABEL_PROJECT)
            .map(|value| value.trim())
            .filter(|value| !value.is_empty())
        else {
            continue;
        };

        let working_dir = labels.get(LABEL_WORKING_DIR).cloned().unwrap_or_default();
        let working_dir = if Path::new(&working_dir).is_absolute() {
            std::fs::canonicalize(&working_dir)
                .map(|path| path.to_string_lossy().into_owned())
                .unwrap_or(working_dir)
        } else {
            working_dir
        };
        let config_files = labels
            .get(LABEL_CONFIG_FILES)
            .map(|value| parse_config_files(value))
            .unwrap_or_default();

        let container_name = item
            .names
            .unwrap_or_default()
            .first()
            .map(|name| name.trim_start_matches('/').to_owned())
            .filter(|name| !name.is_empty());
        let container_id = item.id.filter(|id| !id.is_empty());
        let service_name = labels
            .get(LABEL_SERVICE)
            .map(|value| value.trim())
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
            .or_else(|| container_name.clone())
            .or_else(|| container_id.as_deref().map(short_id).map(str::to_owned))
            .unwrap_or_else(|| "unnamed".to_owned());

        let state = item
            .state
            .map(|state| ContainerState::from_api(&format!("{state:?}")))
            .unwrap_or(ContainerState::Unknown);

        let image = item.image.filter(|image| !image.is_empty());

        let project = projects
            .entry((name.to_owned(), working_dir.clone()))
            .or_insert_with(|| ComposeProject {
                name: name.to_owned(),
                working_dir: String::new(),
                config_files: Vec::new(),
                services: Vec::new(),
            });
        if project.working_dir.is_empty() && !working_dir.is_empty() {
            project.working_dir = working_dir;
        }
        if project.config_files.is_empty() && !config_files.is_empty() {
            project.config_files = config_files;
        }
        project.services.push(ComposeService {
            name: service_name,
            container_id,
            state,
            image,
        });
    }

    let mut projects: Vec<ComposeProject> = projects.into_values().collect();
    for project in &mut projects {
        project.services.sort_by(|a, b| {
            a.name.cmp(&b.name).then_with(|| {
                a.container_id
                    .as_deref()
                    .unwrap_or("")
                    .cmp(b.container_id.as_deref().unwrap_or(""))
            })
        });
    }
    projects.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(projects)
}

/// Run one compose action for a discovered project. The body resolves the
/// project's working directory, then shells out to `docker compose` with argv
/// arrays only (never string interpolation).
pub(crate) async fn action(
    docker: &Docker,
    host: &str,
    project: &str,
    action: ComposeAction,
) -> Result<String, DockerError> {
    if project.trim().is_empty() {
        return Err(DockerError::Other(
            "compose project name is empty".to_owned(),
        ));
    }
    let compose = resolve_project(docker, project).await?;
    let args = action_args(&action)?;
    let argv: Vec<&str> = args.iter().map(String::as_str).collect();

    run_discovered_compose(host, &compose, &argv, COMPOSE_TIMEOUT).await?;
    Ok(action_message(project, &action))
}

pub(crate) async fn folder_name(host: &str, directory: &Path) -> Result<String, DockerError> {
    let output = run_compose(
        host,
        directory,
        None,
        &[],
        &["config", "--format", "json"],
        INSPECT_TIMEOUT,
    )
    .await?;
    let model: serde_json::Value = serde_json::from_slice(&output.stdout).map_err(|_| {
        DockerError::Other("Compose did not return a valid project configuration.".into())
    })?;
    model
        .get("name")
        .and_then(|name| name.as_str())
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| DockerError::Other("Compose did not return a project name.".into()))
}

pub(crate) async fn ensure_folder_owner(
    docker: &Docker,
    directory: &Path,
    name: &str,
) -> Result<(), DockerError> {
    if list(docker)
        .await?
        .iter()
        .any(|p| p.name == name && Path::new(&p.working_dir) != directory)
    {
        return Err(DockerError::Other(format!(
            "Compose project \"{name}\" already belongs to a different folder."
        )));
    }
    Ok(())
}

pub(crate) async fn folder_action(
    docker: &Docker,
    host: &str,
    directory: &Path,
    name: &str,
    action: ComposeAction,
) -> Result<String, DockerError> {
    let current = crate::project::canonical_folder(directory)?;
    if current != directory
        || !COMPOSE_FILES
            .iter()
            .any(|file| current.join(file).is_file())
    {
        return Err(DockerError::Other(
            "The saved Compose folder changed. Forget it and add it again.".into(),
        ));
    }
    if folder_name(host, directory).await? != name {
        return Err(DockerError::Other(
            "The Compose project name changed. Forget the folder and add it again.".into(),
        ));
    }
    ensure_folder_owner(docker, directory, name).await?;
    let args = action_args(&action)?;
    let argv: Vec<_> = args.iter().map(String::as_str).collect();
    run_compose(host, directory, Some(name), &[], &argv, COMPOSE_TIMEOUT).await?;
    Ok(action_message(name, &action))
}

pub(crate) async fn inspect(
    docker: &Docker,
    host: &str,
    project: &str,
) -> Result<String, DockerError> {
    if project.trim().is_empty() {
        return Err(DockerError::Other(
            "compose project name is empty".to_owned(),
        ));
    }
    let compose = resolve_project(docker, project).await?;

    let output = run_discovered_compose(
        host,
        &compose,
        &["config", "--format", "json"],
        INSPECT_TIMEOUT,
    )
    .await?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    if stdout.trim().is_empty() {
        let detail = tail_lines(&stderr, ERROR_TAIL_LINES);
        return Err(DockerError::Other(if detail.is_empty() {
            format!("docker compose config returned no output for project {project}")
        } else {
            format!("docker compose config for project {project} returned no output: {detail}")
        }));
    }

    match serde_json::from_str::<serde_json::Value>(&stdout) {
        Ok(value) => {
            Ok(serde_json::to_string_pretty(&value).unwrap_or_else(|_| stdout.trim().to_owned()))
        }
        // Keep the raw model visible rather than failing the whole inspect.
        Err(_) => Ok(stdout.trim().to_owned()),
    }
}

/// Validate a compose project directory and return the file we would use.
///
/// The projects list itself is rebuilt from container labels on the next
/// refresh, so this only has to reject a path that is not a compose project.
pub(crate) fn open(path: &std::path::Path) -> Result<String, DockerError> {
    if !path.is_dir() {
        return Err(DockerError::Other(format!(
            "{} is not a directory",
            path.display()
        )));
    }
    for name in COMPOSE_FILES {
        let candidate = path.join(name);
        if candidate.is_file() {
            return Ok(format!("opened {}", candidate.display()));
        }
    }
    Err(DockerError::Other(format!(
        "no compose file in {} (looked for {})",
        path.display(),
        COMPOSE_FILES.join(", ")
    )))
}

/// `docker exec <container> sh -lc <command>` for user-defined custom commands.
///
/// `command` comes from the user's own config file only. It is passed as a
/// single argv element, so it is interpreted by the container shell but never
/// by the host shell.
pub(crate) async fn run_custom(
    host: &str,
    container: &str,
    command: &str,
) -> Result<String, DockerError> {
    if container.trim().is_empty() {
        return Err(DockerError::Other(
            "custom command has no container".to_owned(),
        ));
    }
    if command.trim().is_empty() {
        return Err(DockerError::Other("custom command is empty".to_owned()));
    }

    let mut cmd = tokio::process::Command::new("docker");
    cmd.args(["--host", host, "exec"])
        .arg(container)
        .arg("sh")
        .arg("-lc")
        .arg(command)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    let output = tokio::time::timeout(CUSTOM_TIMEOUT, cmd.output())
        .await
        .map_err(|_| {
            DockerError::Other(format!(
                "custom command timed out after {}s",
                CUSTOM_TIMEOUT.as_secs()
            ))
        })?
        .map_err(|err| DockerError::Other(format!("cannot run docker exec: {err}")))?;

    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();

    if !output.status.success() {
        let detail = if stderr.trim().is_empty() {
            &stdout
        } else {
            &stderr
        };
        let detail = tail_lines(detail, ERROR_TAIL_LINES);
        let detail = truncate_bytes(&detail, CUSTOM_OUTPUT_LIMIT);
        let code = output
            .status
            .code()
            .map(|code| code.to_string())
            .unwrap_or_else(|| "signal".to_owned());
        return Err(DockerError::Other(format!(
            "custom command failed in {} (exit {code}): {detail}",
            short_id(container)
        )));
    }

    let combined = if stdout.trim().is_empty() {
        stderr
    } else {
        stdout
    };
    let combined = truncate_bytes(&combined, CUSTOM_OUTPUT_LIMIT);

    let first = combined
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("");
    let mut message = format!("ran custom command in {}", short_id(container));
    if !first.is_empty() {
        message.push_str(": ");
        message.push_str(&brief(first, 80));
        if combined
            .lines()
            .filter(|line| !line.trim().is_empty())
            .count()
            > 1
        {
            message.push_str(" …");
        }
    }
    Ok(message)
}

/// Find the working directory recorded in compose labels and verify it still
/// exists. Never guesses: an unknown project or missing directory is an error.
async fn resolve_project(docker: &Docker, project: &str) -> Result<ComposeProject, DockerError> {
    let projects = list(docker).await?;
    let mut matching = projects
        .into_iter()
        .filter(|candidate| candidate.name == project);
    let Some(found) = matching.next() else {
        return Err(DockerError::Other(format!(
            "unknown compose project: {project}"
        )));
    };
    if matching.next().is_some() {
        return Err(DockerError::Other(format!(
            "Multiple folders use Compose project name \"{project}\"."
        )));
    }

    let raw = found.working_dir.trim();
    if raw.is_empty() {
        return Err(DockerError::Other(format!(
            "compose project {project} has no recorded working directory; refusing to guess"
        )));
    }
    let dir = PathBuf::from(raw);
    if !dir.is_absolute() {
        return Err(DockerError::Other(format!(
            "compose project {project} has a relative working directory ({raw}); refusing to guess"
        )));
    }
    if !dir.is_dir() {
        return Err(DockerError::Other(format!(
            "project directory no longer exists: {}",
            dir.display()
        )));
    }
    Ok(found)
}

fn action_args(action: &ComposeAction) -> Result<Vec<String>, DockerError> {
    let service = |name: &str| -> Result<String, DockerError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(DockerError::Other(
                "compose service name is empty".to_owned(),
            ));
        }
        Ok(name.to_owned())
    };
    Ok(match action {
        ComposeAction::UpProject => vec!["up".into(), "-d".into()],
        ComposeAction::StopProject => vec!["stop".into()],
        ComposeAction::DownProject => vec!["down".into()],
        ComposeAction::RestartProject => vec!["restart".into()],
        ComposeAction::UpService { service: name } => {
            vec!["up".into(), "-d".into(), service(name)?]
        }
        ComposeAction::DownService { service: name } => {
            vec!["stop".into(), service(name)?]
        }
        ComposeAction::RestartService { service: name } => {
            vec!["restart".into(), service(name)?]
        }
    })
}

fn action_message(project: &str, action: &ComposeAction) -> String {
    match action {
        ComposeAction::UpProject => format!("brought up project {project}"),
        ComposeAction::DownProject => format!("took down project {project}"),
        ComposeAction::StopProject => format!("stopped project {project}"),
        ComposeAction::RestartProject => format!("restarted project {project}"),
        ComposeAction::UpService { service } => {
            format!("brought up service {service} in {project}")
        }
        ComposeAction::DownService { service } => {
            format!("stopped service {service} in {project}")
        }
        ComposeAction::RestartService { service } => {
            format!("restarted service {service} in {project}")
        }
    }
}

/// `docker compose -p <project> --project-directory <dir> <args>`.
async fn run_discovered_compose(
    host: &str,
    compose: &ComposeProject,
    args: &[&str],
    timeout: Duration,
) -> Result<std::process::Output, DockerError> {
    run_compose(
        host,
        Path::new(&compose.working_dir),
        Some(&compose.name),
        &compose.config_files,
        args,
        timeout,
    )
    .await
}

async fn run_compose(
    host: &str,
    directory: &Path,
    project: Option<&str>,
    files: &[String],
    args: &[&str],
    timeout: Duration,
) -> Result<std::process::Output, DockerError> {
    let mut cmd = tokio::process::Command::new("docker");
    cmd.args(["--host", host, "compose"])
        .arg("--project-directory")
        .arg(directory)
        .current_dir(directory);
    if let Some(project) = project {
        cmd.args(["-p", project]);
    }
    for file in files {
        cmd.arg("-f").arg(file);
    }
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    let output = tokio::time::timeout(timeout, cmd.output())
        .await
        .map_err(|_| {
            DockerError::Other(format!(
                "docker compose {} timed out after {}s",
                args.join(" "),
                timeout.as_secs()
            ))
        })?
        .map_err(|err| DockerError::Other(format!("cannot run docker compose: {err}")))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let detail = tail_lines(
            if stderr.trim().is_empty() {
                &stdout
            } else {
                &stderr
            },
            ERROR_TAIL_LINES,
        );
        let code = output
            .status
            .code()
            .map(|code| code.to_string())
            .unwrap_or_else(|| "signal".to_owned());
        let detail = if detail.is_empty() {
            "no error output".to_owned()
        } else {
            detail
        };
        return Err(DockerError::Other(format!(
            "docker compose {} failed in {} (exit {code}): {detail}",
            args.join(" "),
            directory.display()
        )));
    }

    Ok(output)
}

fn parse_config_files(value: &str) -> Vec<String> {
    value
        .split(',')
        .map(str::trim)
        .filter(|file| !file.is_empty())
        .map(str::to_owned)
        .collect()
}

fn tail_lines(text: &str, max_lines: usize) -> String {
    let mut lines: Vec<&str> = text.lines().collect();
    while lines.last().is_some_and(|line| line.trim().is_empty()) {
        lines.pop();
    }
    let start = lines.len().saturating_sub(max_lines);
    lines[start..].join("\n")
}

/// Char-safe truncation to a byte budget, with a marker when cut.
fn truncate_bytes(text: &str, max_bytes: usize) -> String {
    if text.len() <= max_bytes {
        return text.to_owned();
    }
    let mut end = max_bytes;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}\n… (truncated)", &text[..end])
}

fn brief(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_owned();
    }
    let mut out: String = text.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}

fn short_id(id: &str) -> &str {
    let mut end = id.len().min(12);
    while end > 0 && !id.is_char_boundary(end) {
        end -= 1;
    }
    &id[..end]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_files_split_and_trim() {
        assert_eq!(
            parse_config_files(" /a/compose.yaml , /b/override.yml,,"),
            vec!["/a/compose.yaml".to_owned(), "/b/override.yml".to_owned()]
        );
        assert!(parse_config_files("  ").is_empty());
    }

    #[test]
    fn tail_lines_keeps_the_end() {
        let text = (1..=30)
            .map(|n| n.to_string())
            .collect::<Vec<_>>()
            .join("\n");
        let tail = tail_lines(&text, 20);
        let lines: Vec<&str> = tail.lines().collect();
        assert_eq!(lines.len(), 20);
        assert_eq!(lines[0], "11");
        assert_eq!(lines[19], "30");
    }

    #[test]
    fn truncate_is_char_safe() {
        let text = "ééééé"; // 2 bytes per char
        let cut = truncate_bytes(text, 5);
        assert!(cut.starts_with("éé"));
        assert!(cut.ends_with("(truncated)"));
        assert_eq!(truncate_bytes("short", 32), "short");
    }

    #[test]
    fn action_argv_matches_compose() {
        assert_eq!(
            action_args(&ComposeAction::UpProject).unwrap(),
            vec!["up", "-d"]
        );
        assert_eq!(
            action_args(&ComposeAction::UpService {
                service: "web".into()
            })
            .unwrap(),
            vec!["up", "-d", "web"]
        );
        assert_eq!(
            action_args(&ComposeAction::DownService {
                service: "web".into()
            })
            .unwrap(),
            vec!["stop", "web"]
        );
        assert!(
            action_args(&ComposeAction::UpService {
                service: " ".into()
            })
            .is_err()
        );
    }

    #[test]
    fn messages_are_human() {
        assert_eq!(
            action_message("demo", &ComposeAction::UpProject),
            "brought up project demo"
        );
        assert_eq!(
            action_message(
                "demo",
                &ComposeAction::DownService {
                    service: "web".into()
                }
            ),
            "stopped service web in demo"
        );
    }
}
