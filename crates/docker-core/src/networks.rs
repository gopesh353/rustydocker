//! Network listing/actions. OWNER: worker W4.
//!
//! `list_networks` returns `Network`, which (unlike `inspect_network`'s
//! `NetworkInspect`) does not carry the attached containers, so the count comes
//! from a best-effort pass over the container list.

use std::collections::HashMap;

use bollard::Docker;
use bollard::models::{Network, NetworkPruneResponse};
use bollard::query_parameters::{
    InspectNetworkOptions, ListContainersOptionsBuilder, ListNetworksOptions,
    PruneNetworksOptionsBuilder,
};

use crate::error::DockerError;
use crate::types::NetworkSummary;

pub(crate) async fn list(docker: &Docker) -> Result<Vec<NetworkSummary>, DockerError> {
    let items = docker
        .list_networks(None::<ListNetworksOptions>)
        .await
        .map_err(DockerError::api)?;
    let usage = container_usage(docker).await;
    let mut networks: Vec<NetworkSummary> = items
        .into_iter()
        .map(|item| map_network(item, &usage))
        .collect();
    networks.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(networks)
}

pub(crate) async fn remove(docker: &Docker, id: &str) -> Result<String, DockerError> {
    docker.remove_network(id).await.map_err(|err| {
        let text = err.to_string();
        if text.contains("active endpoints") || text.contains("has active") {
            DockerError::Api(format!(
                "cannot remove network {id}: it still has attached containers ({text})"
            ))
        } else {
            DockerError::api(err)
        }
    })?;
    Ok(format!("removed network {id}"))
}

pub(crate) async fn prune(docker: &Docker) -> Result<String, DockerError> {
    let options = PruneNetworksOptionsBuilder::new().build();
    let response = docker
        .prune_networks(Some(options))
        .await
        .map_err(DockerError::api)?;
    Ok(prune_message(&response))
}

pub(crate) async fn inspect(docker: &Docker, id: &str) -> Result<String, DockerError> {
    let detail = docker
        .inspect_network(id, None::<InspectNetworkOptions>)
        .await
        .map_err(DockerError::api)?;
    to_pretty_json(&detail)
}

/// `network name -> attached container names`. Failures degrade to empty lists
/// instead of hiding the network list.
async fn container_usage(docker: &Docker) -> HashMap<String, Vec<String>> {
    let options = ListContainersOptionsBuilder::new().all(true).build();
    let Ok(items) = docker.list_containers(Some(options)).await else {
        return HashMap::new();
    };

    let mut usage: HashMap<String, Vec<String>> = HashMap::new();
    for item in items {
        let name = item
            .names
            .as_ref()
            .and_then(|names| names.first())
            .map(|name| name.trim_start_matches('/').to_owned())
            .unwrap_or_else(|| item.id.unwrap_or_default());
        let Some(settings) = item.network_settings else {
            continue;
        };
        for network in settings.networks.unwrap_or_default().into_keys() {
            usage.entry(network).or_default().push(name.clone());
        }
    }
    for names in usage.values_mut() {
        names.sort();
    }
    usage
}

fn map_network(item: Network, usage: &HashMap<String, Vec<String>>) -> NetworkSummary {
    let name = item.name.unwrap_or_default();
    let ipam = item.ipam.unwrap_or_default();
    let ipam_driver = ipam.driver.filter(|driver| !driver.is_empty());
    let mut subnets = Vec::new();
    let mut gateways = Vec::new();
    let mut ip_ranges = Vec::new();
    for config in ipam.config.unwrap_or_default() {
        if let Some(subnet) = config.subnet.filter(|subnet| !subnet.is_empty()) {
            subnets.push(subnet);
        }
        if let Some(gateway) = config.gateway.filter(|gateway| !gateway.is_empty()) {
            gateways.push(gateway);
        }
        if let Some(range) = config.ip_range.filter(|range| !range.is_empty()) {
            ip_ranges.push(range);
        }
    }
    let connected = usage.get(&name).cloned().unwrap_or_default();

    NetworkSummary {
        containers: connected.len(),
        id: item.id.unwrap_or_default(),
        name,
        driver: item.driver.unwrap_or_else(|| "unknown".to_owned()),
        scope: item.scope.unwrap_or_else(|| "local".to_owned()),
        internal: item.internal.unwrap_or(false),
        subnets,
        gateways,
        ipam_driver,
        ip_ranges,
        connected,
    }
}

fn prune_message(response: &NetworkPruneResponse) -> String {
    match response
        .networks_deleted
        .as_ref()
        .map(Vec::len)
        .unwrap_or(0)
    {
        0 => "no unused networks to prune".to_owned(),
        count => format!("pruned {count} unused network(s)"),
    }
}

fn to_pretty_json<T: serde::Serialize>(value: &T) -> Result<String, DockerError> {
    serde_json::to_string_pretty(value)
        .map_err(|err| DockerError::Other(format!("cannot render JSON: {err}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use bollard::models::{Ipam, IpamConfig};

    fn api_network(name: &str, driver: &str) -> Network {
        Network {
            name: Some(name.to_owned()),
            id: Some(format!("{name}-id")),
            driver: Some(driver.to_owned()),
            scope: Some("local".to_owned()),
            ..Default::default()
        }
    }

    #[test]
    fn maps_core_fields_and_counts_containers() {
        let mut usage = HashMap::new();
        usage.insert(
            "my-net".to_owned(),
            vec!["api".to_owned(), "db".to_owned(), "web".to_owned()],
        );

        let network = map_network(api_network("my-net", "bridge"), &usage);
        assert_eq!(network.id, "my-net-id");
        assert_eq!(network.name, "my-net");
        assert_eq!(network.driver, "bridge");
        assert_eq!(network.scope, "local");
        assert!(!network.internal);
        assert!(network.subnets.is_empty());
        assert_eq!(network.containers, 3);
        assert_eq!(network.connected, vec!["api", "db", "web"]);
        assert_eq!(network.short_id(), "my-net-id");
    }

    #[test]
    fn maps_ipam_subnets_and_internal_flag() {
        let mut api = api_network("isolated", "bridge");
        api.internal = Some(true);
        api.ipam = Some(Ipam {
            config: Some(vec![
                IpamConfig {
                    subnet: Some("172.20.0.0/16".to_owned()),
                    gateway: Some("172.20.0.1".to_owned()),
                    ip_range: Some("172.20.10.0/24".to_owned()),
                    ..Default::default()
                },
                IpamConfig {
                    subnet: None,
                    ..Default::default()
                },
                IpamConfig {
                    subnet: Some("fd00::/64".to_owned()),
                    ..Default::default()
                },
            ]),
            driver: Some("default".to_owned()),
            ..Default::default()
        });

        let network = map_network(api, &HashMap::new());
        assert!(network.internal);
        assert_eq!(network.subnets, vec!["172.20.0.0/16", "fd00::/64"]);
        assert_eq!(network.gateways, vec!["172.20.0.1"]);
        assert_eq!(network.ip_ranges, vec!["172.20.10.0/24"]);
        assert_eq!(network.ipam_driver.as_deref(), Some("default"));
        assert_eq!(network.containers, 0);
    }

    #[test]
    fn falls_back_for_missing_optional_fields() {
        let network = map_network(Network::default(), &HashMap::new());
        assert_eq!(network.name, "");
        assert_eq!(network.driver, "unknown");
        assert_eq!(network.scope, "local");
        assert!(!network.internal);
    }

    #[test]
    fn prune_message_counts_deleted_networks() {
        assert_eq!(
            prune_message(&NetworkPruneResponse::default()),
            "no unused networks to prune"
        );
        assert_eq!(
            prune_message(&NetworkPruneResponse {
                networks_deleted: Some(vec!["a".to_owned(), "b".to_owned()]),
            }),
            "pruned 2 unused network(s)"
        );
    }
}
