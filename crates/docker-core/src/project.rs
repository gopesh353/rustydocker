//! Saved project folders and the Dockerfile build-and-run workflow.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

use bollard::Docker;
use bollard::errors::Error::DockerResponseServerError;
use bollard::models::{ContainerCreateBody, HostConfig, Mount, MountType, PortBinding};
use bollard::query_parameters::{
    CreateContainerOptionsBuilder, InspectContainerOptions, RemoveContainerOptions,
    StartContainerOptions,
};
use serde::{Deserialize, Serialize};
use tokio::io::AsyncReadExt as _;

use crate::client::EventSink;
use crate::{DockerError, Event, compose};

pub const PROJECT_LABEL: &str = "io.rustydocker.project";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectFolder {
    pub directory: PathBuf,
    pub kind: ProjectKind,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ProjectKind {
    Compose { name: String },
    Dockerfile,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RunSettings {
    pub ports: Vec<RunPort>,
    pub mounts: Vec<BindMount>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunPort {
    pub container: u16,
    pub host: Option<u16>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BindMount {
    pub source: PathBuf,
    pub destination: String,
    pub writable: bool,
}

#[derive(Clone)]
pub struct RunEnvironment(pub Vec<(String, String)>);

impl std::fmt::Debug for RunEnvironment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RunEnvironment")
            .field("entries", &self.0.len())
            .finish()
    }
}

pub(crate) fn canonical_folder(directory: &Path) -> Result<PathBuf, DockerError> {
    let path = std::fs::canonicalize(directory).map_err(|error| {
        DockerError::Other(format!(
            "Cannot open folder {}. {error}",
            directory.display()
        ))
    })?;
    if !path.is_dir() {
        return Err(DockerError::Other("Choose a project folder.".into()));
    }
    if path.to_str().is_none() {
        return Err(DockerError::Other(
            "The project folder path must be valid UTF-8.".into(),
        ));
    }
    Ok(path)
}

pub(crate) async fn validate_folder(
    docker: &Docker,
    host: &str,
    directory: &Path,
) -> Result<ProjectFolder, DockerError> {
    let directory = canonical_folder(directory)?;
    let kind = if compose::COMPOSE_FILES
        .iter()
        .any(|file| directory.join(file).is_file())
    {
        let name = compose::folder_name(host, &directory).await?;
        compose::ensure_folder_owner(docker, &directory, &name).await?;
        ProjectKind::Compose { name }
    } else if directory.join("Dockerfile").is_file() {
        ProjectKind::Dockerfile
    } else {
        return Err(DockerError::Other("Choose a folder containing compose.yaml, compose.yml, docker-compose.yaml, docker-compose.yml, or Dockerfile.".into()));
    };
    Ok(ProjectFolder { directory, kind })
}

pub(crate) async fn build_and_run(
    docker: &Docker,
    host: &str,
    id: &str,
    directory: &Path,
    settings: RunSettings,
    environment: RunEnvironment,
    sink: &EventSink,
) -> Result<String, DockerError> {
    if id.len() != 32
        || !id
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err(DockerError::Other(
            "The saved project ID is invalid.".into(),
        ));
    }
    let current = canonical_folder(directory)?;
    if current != directory || !directory.join("Dockerfile").is_file() {
        return Err(DockerError::Other(
            "The saved Dockerfile folder changed. Forget it and add it again.".into(),
        ));
    }
    let name = format!("rustydocker-{id}");
    match docker.inspect_container(&name, None::<InspectContainerOptions>).await {
        Ok(_) => return Err(DockerError::Other("A container already uses this project’s reserved name. Refresh Projects before trying again.".into())),
        Err(DockerResponseServerError { status_code: 404, .. }) => {}
        Err(error) => return Err(DockerError::api(error)),
    }
    let mut body = container_options(settings, environment)?;
    body.labels = Some(HashMap::from([(PROJECT_LABEL.into(), id.into())]));

    let progress = |message: String| {
        sink.send(Event::ProjectBuildProgress {
            id: id.into(),
            message,
        });
    };
    progress("Building image…".into());
    let image = build_image(host, directory, id, &progress).await?;
    let image = docker
        .inspect_image(&image)
        .await
        .map_err(DockerError::api)?;
    body.image =
        Some(image.id.ok_or_else(|| {
            DockerError::Other("Docker did not return the built image ID.".into())
        })?);

    progress("Creating container…".into());
    let options = CreateContainerOptionsBuilder::new().name(&name).build();
    let created = docker
        .create_container(Some(options), body)
        .await
        .map_err(DockerError::api)?;
    progress("Starting container…".into());
    if let Err(start_error) = docker
        .start_container(&created.id, None::<StartContainerOptions>)
        .await
    {
        // The only rollback target is the container created by this operation.
        let rollback = docker
            .remove_container(
                &created.id,
                Some(RemoveContainerOptions {
                    v: true,
                    ..Default::default()
                }),
            )
            .await;
        let message = match rollback {
            Ok(()) => start_error.to_string(),
            Err(rollback_error) => format!(
                "{start_error}. Docker could not remove the new container after startup failed. {rollback_error}"
            ),
        };
        return Err(DockerError::Other(message));
    }
    Ok(created.id)
}

fn container_options(
    settings: RunSettings,
    environment: RunEnvironment,
) -> Result<ContainerCreateBody, DockerError> {
    let mut ports = HashMap::new();
    let mut host_ports = HashSet::new();
    for port in settings.ports {
        let key = format!("{}/tcp", port.container);
        if port.container == 0
            || ports.contains_key(&key)
            || port
                .host
                .is_some_and(|host| host == 0 || !host_ports.insert(host))
        {
            return Err(DockerError::Other("Enter a unique container port and host port for each mapping. Leave the host port blank to assign it automatically.".into()));
        }
        ports.insert(
            key,
            Some(vec![PortBinding {
                host_ip: Some("127.0.0.1".into()),
                host_port: Some(port.host.unwrap_or(0).to_string()),
            }]),
        );
    }
    let mut destinations = HashSet::new();
    let mut mounts = Vec::new();
    for mount in settings.mounts {
        let destination = mount.destination.trim_end_matches('/');
        if !destination.starts_with('/')
            || destination
                .split('/')
                .skip(1)
                .any(|part| matches!(part, "" | "." | ".."))
            || !destinations.insert(destination.to_owned())
        {
            return Err(DockerError::Other(
                "Enter a unique absolute container path for each mount, such as /data.".into(),
            ));
        }
        if !mount.source.is_absolute() || !mount.source.exists() {
            return Err(DockerError::Other(format!(
                "Mount source does not exist. {}",
                mount.source.display()
            )));
        }
        let source =
            mount.source.into_os_string().into_string().map_err(|_| {
                DockerError::Other("Mount source paths must be valid UTF-8.".into())
            })?;
        mounts.push(Mount {
            typ: Some(MountType::BIND),
            source: Some(source),
            target: Some(destination.into()),
            read_only: Some(!mount.writable),
            ..Default::default()
        });
    }
    let mut names = HashSet::new();
    let mut env = Vec::new();
    for (key, value) in environment.0 {
        let mut bytes = key.bytes();
        if !bytes
            .next()
            .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
            || !bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_')
            || value.contains('\0')
            || !names.insert(key.clone())
        {
            return Err(DockerError::Other(
                "Enter a unique environment variable name, such as APP_MODE.".into(),
            ));
        }
        env.push(format!("{key}={value}"));
    }
    Ok(ContainerCreateBody {
        exposed_ports: (!ports.is_empty()).then(|| ports.keys().cloned().collect()),
        env: (!env.is_empty()).then_some(env),
        host_config: Some(HostConfig {
            port_bindings: (!ports.is_empty()).then_some(ports),
            mounts: (!mounts.is_empty()).then_some(mounts),
            ..Default::default()
        }),
        ..Default::default()
    })
}

async fn build_image(
    host: &str,
    directory: &Path,
    id: &str,
    progress: &impl Fn(String),
) -> Result<String, DockerError> {
    let metadata = tempfile::tempdir()
        .map_err(|error| DockerError::Other(format!("Cannot prepare Docker build. {error}")))?;
    let iid = metadata.path().join("image-id");
    let tag = format!("rustydocker-project:{id}");
    let mut child = tokio::process::Command::new("docker")
        .args([
            "--host",
            host,
            "build",
            "--builder",
            "default",
            "--load",
            "--progress",
            "plain",
            "--tag",
            &tag,
            "--iidfile",
        ])
        .arg(&iid)
        .args(["--file", "Dockerfile", "."])
        .current_dir(directory)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|error| DockerError::Other(format!("Cannot start Docker build. {error}")))?;
    let mut stdout = child.stdout.take().expect("piped Docker build stdout");
    let mut stderr = child.stderr.take().expect("piped Docker build stderr");
    let (mut output, mut errors) = ([0; 2048], [0; 2048]);
    let mut tail = Vec::new();
    let mut last_status = Instant::now();
    let build = async {
        let (mut stdout_open, mut stderr_open) = (true, true);
        while stdout_open || stderr_open {
            let chunk = tokio::select! {
                count = stdout.read(&mut output), if stdout_open => {
                    let count = count?;
                    stdout_open = count != 0;
                    &output[..count]
                }
                count = stderr.read(&mut errors), if stderr_open => {
                    let count = count?;
                    stderr_open = count != 0;
                    &errors[..count]
                }
            };
            tail.extend_from_slice(chunk);
            if tail.len() > 8192 {
                tail.drain(..tail.len() - 8192);
            }
            if last_status.elapsed() >= Duration::from_millis(250) {
                let text = String::from_utf8_lossy(&tail);
                if let Some(line) = text.lines().rev().find(|line| !line.trim().is_empty()) {
                    progress(format!(
                        "Building image…\n{}",
                        line.chars().take(240).collect::<String>()
                    ));
                }
                last_status = Instant::now();
            }
        }
        child.wait().await
    };
    let status = tokio::time::timeout(Duration::from_secs(20 * 60), build)
        .await
        .map_err(|_| DockerError::Other("Docker build timed out after 20 minutes.".into()))?
        .map_err(|error| DockerError::Other(format!("Cannot read Docker build output. {error}")))?;
    if !status.success() {
        let text = String::from_utf8_lossy(&tail);
        let lines: Vec<_> = text.lines().rev().take(14).collect();
        return Err(DockerError::Other(format!(
            "Docker build failed.\n{}",
            lines.into_iter().rev().collect::<Vec<_>>().join("\n")
        )));
    }
    let id = std::fs::read_to_string(iid).map_err(|error| {
        DockerError::Other(format!("Docker did not report the built image ID. {error}"))
    })?;
    Ok(id.trim().into())
}
