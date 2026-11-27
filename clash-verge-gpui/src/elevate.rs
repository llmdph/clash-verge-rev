use std::collections::{BTreeMap, HashSet};
use std::path::{Component, Path, PathBuf, Prefix};

use anyhow::{Context as _, Result, bail};
use clash_verge_service_ipc::{
    OwnerCredentials, OwnerIdentity, OwnerSessionProof, RemoteProvider, RuntimeAsset, RuntimeBundle,
    ServiceErrorCode, StageRuntimeOutcome, StartClashRequest, get_version, mihomo_ipc_path, owner_key,
    stage_runtime, start_clash, stop_clash,
};
use serde_yaml_ng::{Mapping, Value};
use sha2::{Digest as _, Sha256};

pub const GEO_ASSETS: [&str; 6] = [
    "Country.mmdb",
    "ASN.mmdb",
    "geoip.dat",
    "geosite.dat",
    "geoip.metadb",
    "GeoSite.dat",
];

pub struct ServiceSession {
    pub generation: u64,
    pub token: String,
    pub supports_runtime_staging: bool,
}

pub enum StageOutcome {
    Staged(String),
    RestartRequired,
    RefusedBundle(String),
}

pub fn current_owner_identity() -> Result<OwnerIdentity> {
    #[cfg(windows)]
    {
        Ok(OwnerIdentity::Windows { sid: current_sid()? })
    }
    #[cfg(not(windows))]
    {
        anyhow::bail!("当前系统不能通过服务创建虚拟网卡")
    }
}

pub fn service_mihomo_pipe() -> Result<String> {
    Ok(mihomo_ipc_path(&current_owner_identity()?))
}

pub fn sidecar_mihomo_pipe() -> Result<String> {
    let identity = current_owner_identity()?;
    let flavor = if cfg!(debug_assertions) { "dev" } else { "release" };
    Ok(format!(
        r"\\.\pipe\verge-mihomo-sidecar-{flavor}-{}",
        owner_key(&identity)
    ))
}

#[cfg(windows)]
pub fn current_user_pipe_sddl() -> Result<String> {
    let sid = current_sid()?;
    Ok(format!("D:P(A;;GA;;;{sid})(A;;GA;;;SY)(A;;GA;;;BA)"))
}

#[cfg(not(windows))]
pub fn current_user_pipe_sddl() -> Result<String> {
    anyhow::bail!("当前系统不支持命名管道 SDDL")
}

/// Asks the installed service to start the core with a fully staged runtime bundle.
pub async fn start_privileged_core(
    home: &Path,
    config_path: &Path,
    core: &Path,
    enable_external_controller: bool,
    controller: &str,
    secret: &str,
    tun: bool,
) -> Result<ServiceSession> {
    let credentials = owner_credentials(home)?;
    let token = random_token()?;
    let runtime = build_runtime_bundle(
        home,
        config_path,
        core,
        enable_external_controller,
        controller,
        secret,
        tun,
    )?;
    let request = StartClashRequest {
        runtime,
        proposed_session_token: token.clone(),
        macos_proxy: None,
    };
    let response = start_clash(&credentials, &request)
        .await
        .context("无法连接已安装的服务")?;
    if response.code > 0 {
        if response.message.contains("still running") || response.message.contains("second core") {
            anyhow::bail!("已经有内核在运行");
        }
        let detail = response.message.trim();
        if detail.is_empty() {
            anyhow::bail!("服务没有启动内核");
        }
        anyhow::bail!("服务没有启动内核: {detail}");
    }
    let generation = response
        .data
        .map(|item| item.session.generation)
        .context("service did not return a session")?;
    let supports_runtime_staging = probe_runtime_staging().await;
    Ok(ServiceSession {
        generation,
        token,
        supports_runtime_staging,
    })
}

/// Stages an updated runtime bundle into the active service generation for in-place reload.
pub async fn stage_runtime_bundle(
    home: &Path,
    session: &ServiceSession,
    config_path: &Path,
    core: &Path,
    enable_external_controller: bool,
    controller: &str,
    secret: &str,
    tun: bool,
) -> Result<StageOutcome> {
    if !session.supports_runtime_staging {
        return Ok(StageOutcome::RestartRequired);
    }
    let credentials = owner_credentials(home)?;
    let proof = OwnerSessionProof {
        generation: session.generation,
        token: session.token.clone(),
    };
    let runtime = build_runtime_bundle(
        home,
        config_path,
        core,
        enable_external_controller,
        controller,
        secret,
        tun,
    )?;
    let response = stage_runtime(&credentials, &proof, &runtime)
        .await
        .context("无法连接已安装的服务")?;
    if response.code > 0 {
        if response.code == ServiceErrorCode::InvalidRuntimeAsset as u16
            || response.code == ServiceErrorCode::InvalidInstallLocation as u16
        {
            return Ok(StageOutcome::RefusedBundle(response.message));
        }
        return Ok(StageOutcome::RestartRequired);
    }
    match response.data {
        Some(StageRuntimeOutcome::Staged { config_path }) => Ok(StageOutcome::Staged(config_path)),
        Some(StageRuntimeOutcome::RestartRequired { .. }) | None => Ok(StageOutcome::RestartRequired),
    }
}

pub async fn stop_owned_core(home: &Path, session: &ServiceSession) -> Result<()> {
    let credentials = owner_credentials(home)?;
    let proof = OwnerSessionProof {
        generation: session.generation,
        token: session.token.clone(),
    };
    let response = stop_clash(&credentials, &proof).await.context("stop failed")?;
    if response.code > 0 {
        anyhow::bail!("{}", response.message);
    }
    Ok(())
}

pub fn install_service_cores(
    installer: &Path,
    cores: &[clash_verge_service_ipc::management::CoreSource],
) -> Result<()> {
    clash_verge_service_ipc::management::install(installer, cores, false, None, "安装 Clash Verge 服务")
}

async fn probe_runtime_staging() -> bool {
    match get_version().await {
        Ok(response) if response.code == 0 => response
            .data
            .as_ref()
            .is_some_and(clash_verge_service_ipc::ProtocolInfo::supports_runtime_staging),
        _ => false,
    }
}

pub(crate) fn build_runtime_bundle(
    home: &Path,
    config_path: &Path,
    core: &Path,
    enable_external_controller: bool,
    controller: &str,
    secret: &str,
    tun: bool,
) -> Result<RuntimeBundle> {
    let text = std::fs::read_to_string(config_path).context("没有可用的运行配置")?;
    let mut doc: Value = serde_yaml_ng::from_str(&text).context("运行配置无法解析")?;
    prepare_service_doc(&mut doc, enable_external_controller, controller, secret, tun)?;
    let config_root = std::fs::canonicalize(home).context("无法定位配置目录")?;
    if let Some(mapping) = doc.as_mapping_mut() {
        resolve_provider_path_conflicts(mapping, &config_root)?;
    }
    let mut assets = Vec::new();
    let mut destinations = HashSet::new();
    let mut remote_providers = Vec::new();

    collect_provider_assets(
        &mut doc,
        "proxy-providers",
        &config_root,
        &mut destinations,
        &mut assets,
        &mut remote_providers,
    )?;
    collect_provider_assets(
        &mut doc,
        "rule-providers",
        &config_root,
        &mut destinations,
        &mut assets,
        &mut remote_providers,
    )?;
    collect_ssh_private_keys(&mut doc, &config_root, &mut destinations, &mut assets);
    for filename in GEO_ASSETS {
        let source = config_root.join(filename);
        if source.is_file() && destinations.insert(filename.to_string()) {
            assets.push(RuntimeAsset {
                source: std::fs::canonicalize(&source)?.to_string_lossy().into_owned(),
                destination: filename.to_string(),
            });
        }
    }

    Ok(RuntimeBundle {
        yaml: serde_yaml_ng::to_string(&doc).context("无法生成服务配置")?,
        assets,
        remote_providers,
        core_path: core.to_string_lossy().into_owned(),
    })
}

fn prepare_service_doc(
    doc: &mut Value,
    enable_external_controller: bool,
    controller: &str,
    secret: &str,
    tun: bool,
) -> Result<()> {
    let root = doc.as_mapping_mut().context("运行配置无法解析")?;
    // Service passes `-ext-ctl-pipe` on the command line; remove any stale pipe entry from YAML.
    root.remove(&Value::String("external-controller-pipe".into()));
    let controller_value = if enable_external_controller {
        let trimmed = controller.trim();
        if trimmed.is_empty() { "127.0.0.1:9097" } else { trimmed }
    } else {
        ""
    };
    root.insert(
        Value::String("external-controller".into()),
        Value::String(controller_value.into()),
    );
    if secret.is_empty() {
        root.remove(&Value::String("secret".into()));
    } else {
        root.insert(Value::String("secret".into()), Value::String(secret.into()));
    }

    let tun_node = root
        .entry(Value::String("tun".into()))
        .or_insert_with(|| Value::Mapping(Mapping::new()));
    if tun_node.as_mapping().is_none() {
        *tun_node = Value::Mapping(Mapping::new());
    }
    if let Some(map) = tun_node.as_mapping_mut() {
        map.insert(Value::String("enable".into()), Value::Bool(tun));
        if tun {
            if map
                .get(Value::String("stack".into()))
                .and_then(Value::as_str)
                .map(str::trim)
                .is_none_or(str::is_empty)
            {
                map.insert(Value::String("stack".into()), Value::String("gvisor".into()));
            }
            map.entry(Value::String("auto-route".into()))
                .or_insert_with(|| Value::Bool(true));
            map.entry(Value::String("auto-detect-interface".into()))
                .or_insert_with(|| Value::Bool(true));
            let hijack_empty = match map.get(Value::String("dns-hijack".into())) {
                Some(Value::Sequence(items)) => items.is_empty(),
                _ => true,
            };
            if hijack_empty {
                map.insert(
                    Value::String("dns-hijack".into()),
                    Value::Sequence(vec![Value::String("any:53".into())]),
                );
            }
        }
    }

    if tun {
        let ipv6 = root
            .get(Value::String("ipv6".into()))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        ensure_dns_for_tun(root, ipv6);
    }
    Ok(())
}

fn ensure_dns_for_tun(root: &mut Mapping, ipv6: bool) {
    let mut dns = root
        .get(Value::String("dns".into()))
        .and_then(Value::as_mapping)
        .cloned()
        .unwrap_or_default();
    let mode = dns
        .get(Value::String("enhanced-mode".into()))
        .and_then(Value::as_str)
        .unwrap_or("fake-ip");
    let stated = dns.contains_key(&Value::String("enhanced-mode".into()));
    if mode == "fake-ip" || !stated {
        dns.insert(Value::String("enable".into()), Value::Bool(true));
        dns.insert(Value::String("ipv6".into()), Value::Bool(ipv6));
        if !stated {
            dns.insert(Value::String("enhanced-mode".into()), Value::String("fake-ip".into()));
        }
        if !dns.contains_key(&Value::String("fake-ip-range".into())) {
            dns.insert(
                Value::String("fake-ip-range".into()),
                Value::String("198.18.0.1/16".into()),
            );
        }
        if ipv6 && !dns.contains_key(&Value::String("fake-ip-range6".into())) {
            dns.insert(
                Value::String("fake-ip-range6".into()),
                Value::String("2001:2::0/64".into()),
            );
        }
    } else {
        dns.insert(Value::String("enable".into()), Value::Bool(true));
    }
    let nameserver_empty = match dns.get(Value::String("nameserver".into())) {
        Some(Value::Sequence(items)) => items.is_empty(),
        _ => true,
    };
    if nameserver_empty {
        dns.insert(
            Value::String("nameserver".into()),
            Value::Sequence(vec![
                Value::String("223.5.5.5".into()),
                Value::String("119.29.29.29".into()),
                Value::String("8.8.8.8".into()),
            ]),
        );
    }
    root.insert(Value::String("dns".into()), Value::Mapping(dns));
}

#[derive(Default)]
struct ProviderPathOwners {
    remote: BTreeMap<String, Vec<(&'static str, Value)>>,
    local: bool,
}

fn resolve_provider_path_conflicts(config: &mut Mapping, config_root: &Path) -> Result<()> {
    let mut paths = BTreeMap::<String, ProviderPathOwners>::new();
    let mut reserved: HashSet<String> = GEO_ASSETS.iter().map(|name| (*name).to_owned()).collect();
    for section in ["proxy-providers", "rule-providers"] {
        let Some(providers) = config.get(section).and_then(Value::as_mapping) else {
            continue;
        };
        for (name, provider) in providers {
            let Some(raw_path) = provider.get("path").and_then(Value::as_str) else {
                continue;
            };
            let is_remote = provider.get("type").and_then(Value::as_str) == Some("http");
            let destination = if is_remote {
                provider_destination(config_root, raw_path)
            } else {
                local_provider_source(config_root, raw_path)
                    .and_then(|source| destination_below_root(config_root, &source))
                    .or_else(|_| provider_destination(config_root, raw_path))
            };
            let Ok(destination) = destination else {
                continue;
            };
            reserved.insert(destination.clone());
            let owners = paths.entry(destination).or_default();
            match (is_remote, provider.get("url").and_then(Value::as_str)) {
                (true, Some(url)) => owners
                    .remote
                    .entry(url.to_owned())
                    .or_default()
                    .push((section, name.clone())),
                _ => owners.local = true,
            }
        }
    }

    for (destination, owners) in paths {
        if owners.local || owners.remote.len() < 2 {
            continue;
        }
        for (url, providers) in owners.remote {
            let replacement = allocate_provider_destination(&destination, &url, &mut reserved);
            for (section, name) in providers {
                if let Some(entry) = config
                    .get_mut(section)
                    .and_then(Value::as_mapping_mut)
                    .and_then(|sec| sec.get_mut(&name))
                    .and_then(Value::as_mapping_mut)
                {
                    entry.insert(Value::String("path".into()), Value::String(replacement.clone()));
                }
            }
        }
    }
    Ok(())
}

fn allocate_provider_destination(destination: &str, url: &str, reserved: &mut HashSet<String>) -> String {
    let mut digest = Sha256::new();
    digest.update(destination.as_bytes());
    digest.update([0]);
    digest.update(url.as_bytes());
    let digest: String = digest.finalize().iter().map(|b| format!("{b:02x}")).collect();
    let path = Path::new(destination);
    let extension = path
        .extension()
        .map_or_default(|ext| format!(".{}", ext.to_string_lossy()));
    let mut suffix = String::new();
    let mut sequence = 0;
    loop {
        let candidate = path
            .with_file_name(format!("cvr-{digest}{suffix}{extension}"))
            .to_string_lossy()
            .replace('\\', "/");
        if reserved.insert(candidate.clone()) {
            return candidate;
        }
        sequence += 1;
        suffix = format!("-{sequence}");
    }
}

fn collect_provider_assets(
    config: &mut Value,
    section: &'static str,
    config_root: &Path,
    destinations: &mut HashSet<String>,
    assets: &mut Vec<RuntimeAsset>,
    remote_providers: &mut Vec<RemoteProvider>,
) -> Result<()> {
    let Some(providers) = config
        .as_mapping_mut()
        .and_then(|mapping| mapping.get_mut(section))
        .and_then(Value::as_mapping_mut)
    else {
        return Ok(());
    };

    for (_, provider) in providers.iter_mut() {
        let Some(provider) = provider.as_mapping_mut() else {
            continue;
        };
        let Some(raw_path) = provider.get("path").and_then(Value::as_str) else {
            continue;
        };
        let is_remote = provider.get("type").and_then(Value::as_str) == Some("http");
        let url = provider.get("url").and_then(Value::as_str).map(str::to_owned);
        let destination = match (is_remote, url) {
            (true, Some(url)) => {
                let destination = provider_destination(config_root, raw_path)?;
                match remote_providers
                    .iter()
                    .find(|declared| declared.destination == destination)
                {
                    Some(declared) if declared.url == url => {}
                    Some(_) => {
                        bail!("runtime provider destination {destination:?} is declared for two different sources")
                    }
                    None => {
                        if !destinations.insert(destination.clone()) {
                            bail!("runtime provider destination {destination:?} is claimed more than once");
                        }
                        remote_providers.push(RemoteProvider {
                            destination: destination.clone(),
                            url,
                        });
                    }
                }
                destination
            }
            (true, None) => continue,
            (false, _) => {
                let Ok(source) = local_provider_source(config_root, raw_path) else {
                    continue;
                };
                let destination = destination_below_root(config_root, &source)?;
                if destinations.insert(destination.clone()) {
                    assets.push(RuntimeAsset {
                        source: source.to_string_lossy().into_owned(),
                        destination: destination.clone(),
                    });
                }
                destination
            }
        };
        provider.insert(Value::String("path".to_owned()), Value::String(destination));
    }
    Ok(())
}

fn collect_ssh_private_keys(
    config: &mut Value,
    config_root: &Path,
    destinations: &mut HashSet<String>,
    assets: &mut Vec<RuntimeAsset>,
) {
    let Some(config) = config.as_mapping_mut() else {
        return;
    };
    let mut proxy_lists = Vec::new();
    for (key, value) in config.iter_mut() {
        match key.as_str() {
            Some("proxies") => proxy_lists.extend(value.as_sequence_mut()),
            Some("proxy-providers") => proxy_lists.extend(
                value
                    .as_mapping_mut()
                    .into_iter()
                    .flat_map(Mapping::values_mut)
                    .filter_map(|provider| provider.get_mut("payload").and_then(Value::as_sequence_mut)),
            ),
            _ => {}
        }
    }

    for proxy in proxy_lists.into_iter().flatten().filter_map(Value::as_mapping_mut) {
        if proxy.get("type").and_then(Value::as_str) != Some("ssh") {
            continue;
        }
        let Some(raw_path) = proxy
            .get("private-key")
            .and_then(Value::as_str)
            .filter(|key| !key.is_empty() && !key.contains("PRIVATE KEY") && is_local_path(key))
        else {
            continue;
        };
        let Some(source) = local_provider_source(config_root, raw_path)
            .ok()
            .filter(|source| source.is_file())
        else {
            continue;
        };
        let source = source.to_string_lossy().into_owned();
        let destination = allocate_provider_destination("ssh-private-key", &source, destinations);
        assets.push(RuntimeAsset {
            source,
            destination: destination.clone(),
        });
        proxy.insert(Value::String("private-key".to_owned()), Value::String(destination));
    }
}

fn is_local_path(raw_path: &str) -> bool {
    match Path::new(raw_path).components().next() {
        Some(Component::Prefix(prefix)) => matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)),
        _ => true,
    }
}

fn local_provider_source(config_root: &Path, raw_path: &str) -> Result<PathBuf> {
    let path = Path::new(raw_path);
    let source = if path.is_absolute() {
        path.to_path_buf()
    } else {
        config_root.join(path)
    };
    let canonical_source =
        std::fs::canonicalize(&source).with_context(|| format!("local runtime provider is unavailable: {source:?}"))?;
    canonical_source
        .strip_prefix(config_root)
        .map_err(|_| anyhow::anyhow!("local runtime provider is outside the config root: {canonical_source:?}"))?;
    Ok(canonical_source)
}

fn provider_destination(config_root: &Path, raw_path: &str) -> Result<String> {
    let path = Path::new(raw_path);
    if path
        .components()
        .any(|component| matches!(component, Component::ParentDir))
    {
        bail!("runtime provider destination traverses outside the runtime");
    }
    if path.is_absolute() {
        let normalized = canonicalize_with_missing_tail(path)?;
        destination_below_root(config_root, &normalized)
    } else {
        normalized_destination(path)
    }
}

fn canonicalize_with_missing_tail(path: &Path) -> Result<PathBuf> {
    let mut ancestor = path;
    let mut tail = Vec::new();
    while !ancestor.exists() {
        let name = ancestor
            .file_name()
            .ok_or_else(|| anyhow::anyhow!("runtime provider path has no existing ancestor: {path:?}"))?;
        tail.push(name.to_owned());
        ancestor = ancestor
            .parent()
            .ok_or_else(|| anyhow::anyhow!("runtime provider path has no existing ancestor: {path:?}"))?;
    }
    let mut normalized = std::fs::canonicalize(ancestor)?;
    for component in tail.iter().rev() {
        normalized.push(component);
    }
    Ok(normalized)
}

fn destination_below_root(config_root: &Path, path: &Path) -> Result<String> {
    let relative = path
        .strip_prefix(config_root)
        .map_err(|_| anyhow::anyhow!("runtime provider path is outside the config root: {path:?}"))?;
    normalized_destination(relative)
}

fn normalized_destination(relative: &Path) -> Result<String> {
    let mut destination = PathBuf::new();
    for component in relative.components() {
        match component {
            Component::Normal(component) => destination.push(component),
            Component::CurDir => {}
            _ => bail!("local runtime provider destination traverses outside the runtime"),
        }
    }
    if destination.as_os_str().is_empty() {
        bail!("local runtime provider destination is empty");
    }
    Ok(destination.to_string_lossy().replace('\\', "/"))
}

fn owner_credentials(home: &Path) -> Result<OwnerCredentials> {
    // The service compares the root and token owners against the caller's SID, so a root left
    // owned by Administrators (created by an elevated process) must be taken back first.
    #[cfg(windows)]
    let _ = repair_app_data_root_owner(home, false);
    let app_data_root = std::fs::canonicalize(home).context("无法定位配置目录")?;
    #[cfg(windows)]
    let (identity, token) = {
        let sid = current_sid()?;
        let token = load_or_create_owner_token(&app_data_root, &sid)?;
        (OwnerIdentity::Windows { sid }, Some(token))
    };
    #[cfg(not(windows))]
    let (identity, token) = {
        let _ = &app_data_root;
        anyhow::bail!("当前系统不能通过服务创建虚拟网卡");
    };
    Ok(OwnerCredentials {
        identity,
        app_data_dir: app_data_root.to_string_lossy().into_owned(),
        token,
    })
}

#[cfg(windows)]
fn random_bytes() -> Result<[u8; 32]> {
    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn SystemFunction036(buf: *mut u8, len: u32) -> u8;
    }
    let mut bytes = [0_u8; 32];
    let ok = unsafe { SystemFunction036(bytes.as_mut_ptr(), bytes.len() as u32) };
    if ok == 0 {
        anyhow::bail!("无法生成安全会话令牌");
    }
    Ok(bytes)
}

#[cfg(not(windows))]
fn random_bytes() -> Result<[u8; 32]> {
    use std::io::Read as _;
    let mut bytes = [0_u8; 32];
    let mut file = std::fs::File::open("/dev/urandom").context("无法生成安全会话令牌")?;
    file.read_exact(&mut bytes).context("无法生成安全会话令牌")?;
    Ok(bytes)
}

fn random_token() -> Result<String> {
    let bytes = random_bytes()?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

#[cfg(windows)]
fn load_or_create_owner_token(home: &Path, sid: &str) -> Result<String> {
    use std::ffi::c_void;
    use std::io::{Read as _, Write as _};
    use std::os::windows::ffi::OsStrExt as _;
    use std::os::windows::io::{AsRawHandle as _, FromRawHandle as _};
    use windows_sys::Win32::Foundation::{
        ERROR_FILE_EXISTS, GENERIC_READ, GENERIC_WRITE, GetLastError, INVALID_HANDLE_VALUE, LocalFree,
    };
    use windows_sys::Win32::Security::Authorization::{
        ConvertStringSecurityDescriptorToSecurityDescriptorW, GetSecurityInfo, SDDL_REVISION_1, SE_FILE_OBJECT,
        SetSecurityInfo,
    };
    use windows_sys::Win32::Security::{
        DACL_SECURITY_INFORMATION, EqualSid, GetSecurityDescriptorDacl, GetSecurityDescriptorOwner,
        OWNER_SECURITY_INFORMATION, PROTECTED_DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES,
    };
    use windows_sys::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, CREATE_NEW, CreateFileW, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_HIDDEN,
        FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_DELETE, FILE_SHARE_READ,
        FILE_SHARE_WRITE, FILE_TYPE_DISK, GetFileInformationByHandle, GetFileType, OPEN_EXISTING, READ_CONTROL,
        WRITE_DAC,
    };

    struct LocalSd(PSECURITY_DESCRIPTOR);
    impl Drop for LocalSd {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe { LocalFree(self.0) };
            }
        }
    }

    let path = home.join(clash_verge_service_ipc::OWNER_TOKEN_FILE_NAME);
    let mut wide: Vec<u16> = path.as_os_str().encode_wide().collect();
    if wide.contains(&0) {
        bail!("服务身份路径无效");
    }
    wide.push(0);

    let sddl = format!("O:{sid}D:P(A;;FA;;;{sid})(A;;FA;;;SY)(A;;FA;;;BA)");
    let sddl_wide: Vec<u16> = sddl.encode_utf16().chain([0]).collect();
    let mut raw_sd = std::ptr::null_mut();
    if unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            sddl_wide.as_ptr(),
            SDDL_REVISION_1,
            &mut raw_sd,
            std::ptr::null_mut(),
        )
    } == 0
        || raw_sd.is_null()
    {
        return Err(std::io::Error::last_os_error()).context("无法初始化服务身份安全描述符");
    }
    let sd = LocalSd(raw_sd);
    let attributes = SECURITY_ATTRIBUTES {
        nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: sd.0,
        bInheritHandle: 0,
    };

    let created = unsafe {
        CreateFileW(
            wide.as_ptr(),
            GENERIC_READ | GENERIC_WRITE | READ_CONTROL | WRITE_DAC,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            &attributes,
            CREATE_NEW,
            FILE_ATTRIBUTE_HIDDEN | FILE_FLAG_OPEN_REPARSE_POINT,
            std::ptr::null_mut(),
        )
    };
    if created != INVALID_HANDLE_VALUE {
        let mut file = unsafe { std::fs::File::from_raw_handle(created) };
        let token = random_bytes()?;
        file.write_all(&token).context("写入服务身份失败")?;
        file.sync_all().context("刷新服务身份失败")?;
        return Ok(token.iter().map(|byte| format!("{byte:02x}")).collect());
    }
    if unsafe { GetLastError() } != ERROR_FILE_EXISTS {
        return Err(std::io::Error::last_os_error()).context("创建服务身份失败");
    }

    let mut writable_dacl = true;
    let handle = unsafe {
        let h = CreateFileW(
            wide.as_ptr(),
            GENERIC_READ | READ_CONTROL | WRITE_DAC,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            std::ptr::null(),
            OPEN_EXISTING,
            FILE_FLAG_OPEN_REPARSE_POINT,
            std::ptr::null_mut(),
        );
        if h != INVALID_HANDLE_VALUE {
            h
        } else {
            writable_dacl = false;
            CreateFileW(
                wide.as_ptr(),
                GENERIC_READ | READ_CONTROL,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                std::ptr::null(),
                OPEN_EXISTING,
                FILE_FLAG_OPEN_REPARSE_POINT,
                std::ptr::null_mut(),
            )
        }
    };
    if handle == INVALID_HANDLE_VALUE {
        anyhow::bail!("无法读取服务身份，请重新安装服务");
    }
    let mut file = unsafe { std::fs::File::from_raw_handle(handle) };

    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0
        || info.dwFileAttributes & (FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_REPARSE_POINT) != 0
        || unsafe { GetFileType(file.as_raw_handle()) } != FILE_TYPE_DISK
        || info.nFileSizeHigh != 0
        || info.nFileSizeLow != 32
    {
        anyhow::bail!("服务身份无效，请重新安装服务");
    }

    let mut expected_owner = std::ptr::null_mut();
    let mut defaulted = 0;
    if unsafe { GetSecurityDescriptorOwner(sd.0, &mut expected_owner, &mut defaulted) } != 0
        && !expected_owner.is_null()
    {
        let mut actual_owner = std::ptr::null_mut();
        let mut sec = std::ptr::null_mut();
        let status = unsafe {
            GetSecurityInfo(
                file.as_raw_handle(),
                SE_FILE_OBJECT,
                OWNER_SECURITY_INFORMATION,
                &mut actual_owner,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                &mut sec,
            )
        };
        if status == 0 && !sec.is_null() {
            let _guard = LocalSd(sec);
            if actual_owner.is_null() || unsafe { EqualSid(actual_owner, expected_owner) } == 0 {
                anyhow::bail!("服务身份属于其它 Windows 账户");
            }
        }
    }

    if writable_dacl {
        let mut present = 0;
        let mut dacl_defaulted = 0;
        let mut dacl = std::ptr::null_mut();
        if unsafe { GetSecurityDescriptorDacl(sd.0, &mut present, &mut dacl, &mut dacl_defaulted) } != 0
            && present != 0
            && !dacl.is_null()
        {
            let _ = unsafe {
                SetSecurityInfo(
                    file.as_raw_handle() as *mut c_void,
                    SE_FILE_OBJECT,
                    DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    dacl,
                    std::ptr::null(),
                )
            };
        }
    }

    let mut bytes = [0_u8; 32];
    file.read_exact(&mut bytes).context("无法读取服务身份")?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

#[cfg(windows)]
mod root_owner {
    use anyhow::{Context as _, Result, bail};
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt as _;
    use std::os::windows::io::{AsRawHandle as _, FromRawHandle as _};
    use std::path::Path;
    use windows_sys::Win32::Foundation::{
        ERROR_ACCESS_DENIED, ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND, INVALID_HANDLE_VALUE, LocalFree,
    };
    use windows_sys::Win32::Security::Authorization::{
        ConvertStringSidToSidW, GetSecurityInfo, SE_FILE_OBJECT, SetSecurityInfo,
    };
    use windows_sys::Win32::Security::{EqualSid, OWNER_SECURITY_INFORMATION, PSID};
    use windows_sys::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, CreateFileW, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_REPARSE_POINT,
        FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_DELETE, FILE_SHARE_READ,
        FILE_SHARE_WRITE, GetFileInformationByHandle, OPEN_EXISTING, READ_CONTROL, WRITE_OWNER,
    };

    struct LocalSid(PSID);

    impl LocalSid {
        fn from_string(sid: &str) -> Result<Self> {
            let wide: Vec<u16> = sid.encode_utf16().chain([0]).collect();
            let mut raw = std::ptr::null_mut();
            if unsafe { ConvertStringSidToSidW(wide.as_ptr(), &mut raw) } == 0 || raw.is_null() {
                return Err(std::io::Error::last_os_error()).context("无法解析当前用户 SID");
            }
            Ok(Self(raw))
        }
    }

    impl Drop for LocalSid {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe { LocalFree(self.0) };
            }
        }
    }

    fn open_no_reparse(path: &Path, directory: bool, access: u32) -> Result<std::fs::File> {
        let mut wide: Vec<u16> = path.as_os_str().encode_wide().collect();
        if wide.contains(&0) {
            bail!("路径包含无效字符");
        }
        wide.push(0);
        let handle = unsafe {
            CreateFileW(
                wide.as_ptr(),
                access,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                std::ptr::null(),
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
                std::ptr::null_mut(),
            )
        };
        if handle == INVALID_HANDLE_VALUE {
            return Err(std::io::Error::last_os_error()).with_context(|| format!("无法打开 {path:?}"));
        }
        let file = unsafe { std::fs::File::from_raw_handle(handle) };
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 {
            return Err(std::io::Error::last_os_error()).with_context(|| format!("无法检查 {path:?}"));
        }
        if info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0
            || (info.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY != 0) != directory
        {
            bail!("{path:?} 不是预期的普通文件或目录");
        }
        Ok(file)
    }

    fn owner_matches(file: &std::fs::File, expected: PSID) -> Result<bool> {
        let mut owner = std::ptr::null_mut();
        let mut descriptor = std::ptr::null_mut();
        let status = unsafe {
            GetSecurityInfo(
                file.as_raw_handle() as *mut c_void,
                SE_FILE_OBJECT,
                OWNER_SECURITY_INFORMATION,
                &mut owner,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                &mut descriptor,
            )
        };
        if status != 0 || descriptor.is_null() {
            bail!("无法读取所有者信息: Windows error {status}");
        }
        let matches = !owner.is_null() && unsafe { EqualSid(owner, expected) } != 0;
        unsafe { LocalFree(descriptor) };
        Ok(matches)
    }

    fn take_ownership(path: &Path, expected: PSID) -> Result<()> {
        let dir = open_no_reparse(path, true, WRITE_OWNER)?;
        let status = unsafe {
            SetSecurityInfo(
                dir.as_raw_handle() as *mut c_void,
                SE_FILE_OBJECT,
                OWNER_SECURITY_INFORMATION,
                expected,
                std::ptr::null_mut(),
                std::ptr::null(),
                std::ptr::null(),
            )
        };
        if status != 0 {
            return Err(std::io::Error::from_raw_os_error(status as i32)).context("无法接管配置目录所有权");
        }
        Ok(())
    }

    fn is_os_error(error: &anyhow::Error, code: u32) -> bool {
        error
            .chain()
            .filter_map(|cause| cause.downcast_ref::<std::io::Error>())
            .any(|io| io.raw_os_error() == Some(code as i32))
    }

    /// Recreates the root as a directory the current user owns and moves its contents over.
    /// Any failure puts the data back so a half-moved root never reads as a fresh install.
    fn rebuild_root(root: &Path, expected: PSID) -> Result<()> {
        let parent = root.parent().context("配置目录没有上级目录")?;
        let mut stale = root.file_name().context("配置目录没有名称")?.to_os_string();
        stale.push(format!(".stale-{}", std::process::id()));
        let stale = parent.join(stale);
        std::fs::rename(root, &stale).context("无法暂存旧配置目录")?;
        if let Err(error) = std::fs::create_dir(root) {
            let _ = std::fs::rename(&stale, root);
            return Err(error).context("无法重建配置目录");
        }
        let moved = (|| -> Result<()> {
            let dir = open_no_reparse(root, true, READ_CONTROL)?;
            if !owner_matches(&dir, expected)? {
                drop(dir);
                take_ownership(root, expected)?;
            }
            for entry in std::fs::read_dir(&stale)? {
                let name = entry?.file_name();
                if name == clash_verge_service_ipc::OWNER_TOKEN_FILE_NAME {
                    continue;
                }
                std::fs::rename(stale.join(&name), root.join(&name))
                    .with_context(|| format!("无法迁移 {name:?}"))?;
            }
            Ok(())
        })();
        if let Err(error) = moved {
            if let Ok(entries) = std::fs::read_dir(root) {
                for entry in entries.flatten() {
                    let name = entry.file_name();
                    let _ = std::fs::rename(root.join(&name), stale.join(&name));
                }
            }
            let _ = std::fs::remove_dir(root);
            let _ = std::fs::rename(&stale, root);
            return Err(error);
        }
        let _ = std::fs::remove_dir_all(&stale);
        Ok(())
    }

    fn drop_foreign_token(root: &Path, expected: PSID) -> Result<()> {
        let path = root.join(clash_verge_service_ipc::OWNER_TOKEN_FILE_NAME);
        let owned = match open_no_reparse(&path, false, READ_CONTROL) {
            Ok(file) => owner_matches(&file, expected)?,
            Err(error) if is_os_error(&error, ERROR_FILE_NOT_FOUND) || is_os_error(&error, ERROR_PATH_NOT_FOUND) => {
                return Ok(());
            }
            Err(_) => false,
        };
        if !owned {
            std::fs::remove_file(&path).context("无法移除属于其它账户的服务身份文件")?;
        }
        Ok(())
    }

    pub fn repair(root: &Path, sid: &str, allow_rebuild: bool) -> Result<()> {
        std::fs::create_dir_all(root).context("无法创建配置目录")?;
        let root = std::fs::canonicalize(root).context("无法定位配置目录")?;
        let expected = LocalSid::from_string(sid)?;
        let owned = {
            let dir = open_no_reparse(&root, true, READ_CONTROL)?;
            owner_matches(&dir, expected.0)?
        };
        if !owned {
            match take_ownership(&root, expected.0) {
                Ok(()) => {}
                Err(error) if allow_rebuild && is_os_error(&error, ERROR_ACCESS_DENIED) => {
                    rebuild_root(&root, expected.0)?;
                }
                Err(error) => return Err(error),
            }
        }
        drop_foreign_token(&root, expected.0)
    }
}

/// Gives the application data root and owner token back to the current Windows account.
#[cfg(windows)]
pub fn repair_app_data_root_owner(root: &Path, allow_rebuild: bool) -> Result<()> {
    root_owner::repair(root, &current_sid()?, allow_rebuild)
}

#[cfg(windows)]
fn current_sid() -> Result<String> {
    use std::ffi::c_void;
    use windows_sys::Win32::Foundation::{CloseHandle, LocalFree};
    use windows_sys::Win32::Security::Authorization::ConvertSidToStringSidW;
    use windows_sys::Win32::Security::{GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser};
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    unsafe {
        let mut token = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            anyhow::bail!("无法确认当前用户");
        }
        let mut required = 0_u32;
        GetTokenInformation(token, TokenUser, std::ptr::null_mut(), 0, &mut required);
        let min_size = std::mem::size_of::<TOKEN_USER>();
        if (required as usize) < min_size {
            let _ = CloseHandle(token);
            anyhow::bail!("无法确认当前用户");
        }
        // Align backing storage for TOKEN_USER pointer fields.
        let words = (required as usize).div_ceil(std::mem::size_of::<usize>());
        let mut buffer = vec![0_usize; words];
        let byte_len = (buffer.len() * std::mem::size_of::<usize>()) as u32;
        let mut written = 0_u32;
        if GetTokenInformation(token, TokenUser, buffer.as_mut_ptr().cast(), byte_len, &mut written) == 0
            || (written as usize) < min_size
        {
            let _ = CloseHandle(token);
            anyhow::bail!("无法确认当前用户");
        }
        let user = &*buffer.as_ptr().cast::<TOKEN_USER>();
        let mut raw = std::ptr::null_mut();
        if ConvertSidToStringSidW(user.User.Sid, &mut raw) == 0 || raw.is_null() {
            let _ = CloseHandle(token);
            anyhow::bail!("无法确认当前用户");
        }
        let mut len = 0_usize;
        while *raw.add(len) != 0 {
            len += 1;
        }
        let sid = String::from_utf16_lossy(std::slice::from_raw_parts(raw, len));
        LocalFree(raw.cast::<c_void>());
        let _ = CloseHandle(token);
        Ok(sid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundle_respects_disabled_external_controller_and_guards_tun_dns() -> Result<()> {
        let root = std::env::temp_dir().join(format!(
            "clash-verge-gpui-bundle-test-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("providers"))?;
        std::fs::write(root.join("Country.mmdb"), b"geo")?;
        std::fs::write(root.join("geoip.metadb"), b"meta")?;
        std::fs::write(root.join("providers/local.yaml"), b"proxies: []\n")?;
        let config_path = root.join("clash-verge.yaml");
        std::fs::write(
            &config_path,
            format!(
                "mixed-port: 7897\nexternal-controller: 127.0.0.1:9097\nexternal-controller-pipe: \\\\.\\pipe\\stale\ntun:\n  enable: false\n  dns-hijack: []\nproxy-providers:\n  local:\n    type: file\n    path: {}\n  remote:\n    type: http\n    url: https://example.com/sub.yaml\n    path: ./providers/remote.yaml\n",
                root.join("providers/local.yaml").display()
            ),
        )?;
        let core = root.join("verge-mihomo.exe");
        std::fs::write(&core, b"core")?;

        let bundle = build_runtime_bundle(&root, &config_path, &core, false, "127.0.0.1:9097", "sec", true)?;
        let doc: Value = serde_yaml_ng::from_str(&bundle.yaml)?;

        assert_eq!(doc["external-controller"].as_str(), Some(""));
        assert!(doc.get("external-controller-pipe").is_none());
        assert_eq!(doc["secret"].as_str(), Some("sec"));
        assert_eq!(doc["tun"]["enable"].as_bool(), Some(true));
        assert_eq!(
            doc["tun"]["dns-hijack"].as_sequence().and_then(|s| s.first()).and_then(Value::as_str),
            Some("any:53")
        );
        assert_eq!(doc["dns"]["enable"].as_bool(), Some(true));
        assert!(doc["dns"]["nameserver"].as_sequence().is_some_and(|s| !s.is_empty()));
        assert_eq!(
            doc["proxy-providers"]["local"]["path"].as_str(),
            Some("providers/local.yaml")
        );
        assert_eq!(
            doc["proxy-providers"]["remote"]["path"].as_str(),
            Some("providers/remote.yaml")
        );
        assert!(bundle.assets.iter().any(|a| a.destination == "Country.mmdb"));
        assert!(bundle.assets.iter().any(|a| a.destination == "geoip.metadb"));
        assert!(bundle.assets.iter().any(|a| a.destination == "providers/local.yaml"));
        assert_eq!(bundle.remote_providers.len(), 1);
        assert_eq!(bundle.remote_providers[0].destination, "providers/remote.yaml");

        let _ = std::fs::remove_dir_all(&root);
        Ok(())
    }
}
