//! Every conformance recording, held to the one judge the core reads recordings with, the
//! contracts the adapter says it speaks, and what the manifest names: where Trackarr's
//! accounts are kept, the API it is searched over, and the image and version this crate
//! publishes.

use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn manifest() -> toml::Table {
    std::fs::read_to_string(root().join("plugin.toml"))
        .ok()
        .and_then(|text| text.parse().ok())
        .unwrap_or_default()
}

fn services() -> Vec<toml::Table> {
    manifest()
        .get("service")
        .and_then(toml::Value::as_array)
        .map(|services| {
            services
                .iter()
                .filter_map(|one| one.as_table().cloned())
                .collect()
        })
        .unwrap_or_default()
}

fn text(table: &toml::Table, field: &str) -> String {
    table
        .get(field)
        .and_then(toml::Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn adapter() -> toml::Table {
    services()
        .into_iter()
        .find(|one| one.contains_key("speaks"))
        .unwrap_or_default()
}

#[test]
fn every_case_the_manifest_declares_passes_the_judge_the_core_reads_recordings_with() {
    assert_eq!(
        lemonfiber_plugin::conformance::unpassed(&root()),
        Vec::<String>::new()
    );
}

#[test]
fn the_adapter_says_it_speaks_each_contract_exactly_as_the_manifest_names_it() {
    assert_eq!(
        lemonfiber_plugin::conformance::unsaid(
            &root(),
            "trackarr-adapter",
            &trackarr_adapter::adapter::about().speaks
        ),
        Vec::<String>::new()
    );
}

#[test]
fn trackarrs_accounts_are_declared_kept_in_its_database_which_has_a_mount() {
    let services = services();
    let named = |id: &str| services.iter().find(|one| text(one, "id") == id);
    let declared = named(&text(&adapter(), "fronts"))
        .and_then(|trackarr| trackarr.get("accounts_in"))
        .and_then(toml::Value::as_array)
        .cloned()
        .unwrap_or_default();
    assert_eq!(declared, [toml::Value::from("trackarr-postgres")]);
    assert!(named("trackarr-postgres").is_some_and(|database| database.contains_key("mount")));
}

#[test]
fn the_service_the_adapter_fronts_declares_the_torznab_api_an_indexer_reaches_it_over() {
    let fronted = text(&adapter(), "fronts");
    let native: Vec<String> = services()
        .iter()
        .filter(|one| text(one, "id") == fronted)
        .map(|one| text(one, "native"))
        .collect();
    assert_eq!(native, ["torznab"]);
}

#[test]
fn the_manifest_names_the_image_and_version_this_crate_publishes() {
    let adapter = adapter();
    let published = format!(
        "ghcr.io/{}",
        env!("CARGO_PKG_REPOSITORY").trim_start_matches("https://github.com/")
    );
    assert!(adapter.is_empty() || text(&adapter, "image") == published);
    let version = manifest()
        .get("plugin")
        .and_then(toml::Value::as_table)
        .map(|plugin| text(plugin, "version"))
        .unwrap_or_default();
    assert_eq!(version, env!("CARGO_PKG_VERSION"));
}

#[test]
fn the_folder_the_trackers_image_declares_and_it_does_not_use_is_scratch_in_memory() {
    let tracker = services()
        .into_iter()
        .find(|service| text(service, "id") == "trackarr-tracker")
        .unwrap_or_default();
    assert_eq!(tracker.get("tmpfs").cloned(), Some(vec!["/data"].into()));
    assert!(tracker
        .get("env")
        .and_then(|env| env.get("TRACKER_SNAPSHOT_PATH"))
        .and_then(toml::Value::as_str)
        .is_some_and(|kept| kept.starts_with("/config/")));
}
