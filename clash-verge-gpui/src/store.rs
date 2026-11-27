use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context as _, Result};
use sha2::Digest as _;
use serde_yaml_ng::{Mapping, Value};

use crate::model::*;

const DEFAULT_BYPASS: &str = "localhost;127.*;192.168.*;10.*;172.16.*;172.17.*;172.18.*;172.19.*;172.20.*;172.21.*;172.22.*;172.23.*;172.24.*;172.25.*;172.26.*;172.27.*;172.28.*;172.29.*;172.30.*;172.31.*;*.local;<local>";
const MAX_BACKUP_UNCOMPRESSED_BYTES: u64 = 50 * 1024 * 1024;
const MAX_BACKUP_ZIP_BYTES: u64 = 64 * 1024 * 1024;
const MAX_BACKUP_ENTRIES: usize = 500;
const ALLOWED_BACKUP_ROOT_FILES: &[&str] = &[
    "verge.yaml",
    "profiles.yaml",
    "config.yaml",
    "clash-verge.yaml",
    "dns_config.yaml",
];

// Serializes read-modify-write operations on config files across threads.
static STORE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub struct Store {
    pub home: PathBuf,
    dns_notice: std::sync::Mutex<Option<String>>,
    enhance_notice: std::sync::Mutex<Option<String>>,
}

pub struct DiskState {
    pub verge: VergeView,
    pub profiles: Vec<ProfileCard>,
    pub chain: Vec<String>,
    pub backups: Vec<String>,
}

impl Store {
    pub fn new() -> Self {
        Self { home: app_home(), dns_notice: std::sync::Mutex::new(None), enhance_notice: std::sync::Mutex::new(None) }
    }

    pub fn load(&self) -> DiskState {
        let _ = fs::create_dir_all(self.home.join("profiles"));
        let verge_doc = read_yaml(&self.home.join("verge.yaml"));
        let clash_doc = read_yaml(&self.home.join("config.yaml"));
        let runtime_doc = read_yaml(&self.home.join("clash-verge.yaml"));
        let mut verge = verge_view(&verge_doc, &clash_doc, &runtime_doc);
        verge.app_home = self.home.display().to_string();
        if let Ok(dns) = fs::read_to_string(self.home.join("dns_config.yaml")) {
            if !dns.trim().is_empty() {
                verge.dns_text = dns;
            }
        }
        DiskState {
            verge,
            profiles: profiles_of(&read_yaml(&self.home.join("profiles.yaml"))),
            chain: load_chain(&self.home),
            backups: list_backups(&self.backup_root()),
        }
    }

    pub fn patch_verge(&self, key: &str, value: Value) -> Result<()> {
        patch_key(&self.home.join("verge.yaml"), key, value)
    }

    pub fn patch_file(&self, name: &str, key: &str, value: Value) -> Result<()> {
        patch_key(&self.home.join(name), key, value)
    }

    pub fn patch_home_card(&self, key: &str, on: bool) -> Result<()> {
        let _guard = STORE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let path = self.home.join("verge.yaml");
        let mut doc = read_yaml_strict(&path)?;
        let root = doc.as_mapping_mut().context("配置格式不正确")?;
        let cards = root
            .entry(Value::String("home_cards".into()))
            .or_insert_with(|| Value::Mapping(Mapping::new()));
        let map = cards.as_mapping_mut().context("首页卡片配置不正确")?;
        map.insert(Value::String(key.into()), Value::Bool(on));
        write_yaml(&path, &doc)
    }

    pub fn set_tun(&self, on: bool) -> Result<()> {
        let _guard = STORE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        for name in ["config.yaml", "clash-verge.yaml"] {
            let path = self.home.join(name);
            if !path.exists() && name == "config.yaml" {
                continue;
            }
            let mut doc = read_yaml_strict(&path)?;
            let root = match doc.as_mapping_mut() {
                Some(root) => root,
                None => continue,
            };
            let ipv6 = root
                .get(Value::String("ipv6".into()))
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let tun = root
                .entry(Value::String("tun".into()))
                .or_insert_with(|| Value::Mapping(Mapping::new()));
            if tun.as_mapping().is_none() {
                *tun = Value::Mapping(Mapping::new());
            }
            if let Some(map) = tun.as_mapping_mut() {
                map.insert(Value::String("enable".into()), Value::Bool(on));
                if on {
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
            if on && name == "clash-verge.yaml" {
                tune_dns_for_tun(root, ipv6);
            }
            write_yaml(&path, &doc)?;
        }
        Ok(())
    }

    pub fn remove_key(&self, name: &str, key: &str) -> Result<()> {
        let _guard = STORE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let path = self.home.join(name);
        if !path.exists() {
            return Ok(());
        }
        let mut doc = read_yaml_strict(&path)?;
        let Some(root) = doc.as_mapping_mut() else { return Ok(()) };
        root.remove(Value::String(key.into()));
        write_yaml(&path, &doc)
    }

    pub fn set_listener(&self, verge_port: &str, verge_flag: &str, clash_key: &str, port: u16, enabled: bool) -> Result<()> {
        self.patch_verge(verge_port, Value::from(i64::from(port)))?;
        self.patch_verge(verge_flag, Value::Bool(enabled))?;
        for name in ["config.yaml", "clash-verge.yaml"] {
            if enabled {
                self.patch_file(name, clash_key, Value::from(i64::from(port)))?;
            } else {
                self.remove_key(name, clash_key)?;
            }
        }
        Ok(())
    }

    pub fn set_controller(&self, enabled: bool, address: &str, secret: &str) -> Result<()> {
        let address = address.trim();
        self.patch_verge("enable_external_controller", Value::Bool(enabled))?;
        self.patch_file("config.yaml", "external-controller", Value::String(address.into()))?;
        if secret.is_empty() {
            self.remove_key("config.yaml", "secret")?;
        } else {
            self.patch_file("config.yaml", "secret", Value::String(secret.into()))?;
        }
        let runtime = if enabled {
            if address.is_empty() { "127.0.0.1:9097".into() } else { address.to_string() }
        } else if cfg!(windows) {
            String::new()
        } else {
            loopback_controller(address)
        };
        self.remove_key("clash-verge.yaml", "external-controller-pipe")?;
        self.patch_file("clash-verge.yaml", "external-controller", Value::String(runtime))?;
        if secret.is_empty() {
            self.remove_key("clash-verge.yaml", "secret")?;
        } else {
            self.patch_file("clash-verge.yaml", "secret", Value::String(secret.into()))?;
        }
        Ok(())
    }

    pub fn save_cors(&self, private_network: bool, origins: &[String]) -> Result<()> {
        let value = cors_value(private_network, origins);
        self.patch_file("config.yaml", "external-controller-cors", value.clone())?;
        self.patch_file("clash-verge.yaml", "external-controller-cors", value)?;
        Ok(())
    }

    pub fn save_theme(&self, theme: &ThemeSetting) -> Result<()> {
        let mut map = Mapping::new();
        for (key, value) in [
            ("primary_color", theme.primary_color.as_str()),
            ("secondary_color", theme.secondary_color.as_str()),
            ("primary_text", theme.primary_text.as_str()),
            ("secondary_text", theme.secondary_text.as_str()),
            ("info_color", theme.info_color.as_str()),
            ("warning_color", theme.warning_color.as_str()),
            ("error_color", theme.error_color.as_str()),
            ("success_color", theme.success_color.as_str()),
            ("font_family", theme.font_family.as_str()),
            ("css_injection", theme.css_injection.as_str()),
        ] {
            let value = value.trim();
            if !value.is_empty() {
                map.insert(Value::String(key.into()), Value::String(value.into()));
            }
        }
        self.patch_verge("theme_setting", Value::Mapping(map))
    }

    pub fn save_tests(&self, tests: &[TestSite]) -> Result<()> {
        let seq = tests
            .iter()
            .map(|item| {
                let mut map = Mapping::new();
                map.insert(Value::String("uid".into()), Value::String(item.uid.clone()));
                map.insert(Value::String("name".into()), Value::String(item.name.clone()));
                map.insert(Value::String("url".into()), Value::String(item.url.clone()));
                if !item.icon.trim().is_empty() {
                    map.insert(Value::String("icon".into()), Value::String(item.icon.trim().to_string()));
                }
                Value::Mapping(map)
            })
            .collect();
        self.patch_verge("test_list", Value::Sequence(seq))
    }

    pub fn import_local(&self, _source: &str, body: String, url: Option<String>, info: TrafficInfo) -> Result<String> {
        let uid = new_uid();
        let file = format!("{uid}.yaml");
        atomic_write(&self.home.join("profiles").join(&file), body.as_bytes()).context("写入订阅文件失败")?;
        let mut name = url
            .as_deref()
            .and_then(host_of)
            .unwrap_or_else(|| "本地订阅".into());
        if let Some(found) = guess_name(&body) {
            name = found;
        }
        let mut item = Mapping::new();
        item.insert(Value::String("uid".into()), Value::String(uid.clone()));
        item.insert(
            Value::String("type".into()),
            Value::String(if url.is_some() { "remote" } else { "local" }.into()),
        );
        item.insert(Value::String("name".into()), Value::String(name));
        item.insert(Value::String("file".into()), Value::String(file));
        if let Some(url) = url {
            item.insert(Value::String("url".into()), Value::String(url));
        }
        item.insert(Value::String("updated".into()), Value::from(now_secs()));
        let mut extra = Mapping::new();
        extra.insert(Value::String("upload".into()), Value::from(info.upload as i64));
        extra.insert(Value::String("download".into()), Value::from(info.download as i64));
        extra.insert(Value::String("total".into()), Value::from(info.total as i64));
        extra.insert(Value::String("expire".into()), Value::from(info.expire as i64));
        item.insert(Value::String("extra".into()), Value::Mapping(extra));
        self.push_item(Value::Mapping(item), &uid)?;
        Ok(uid)
    }

    fn push_item(&self, item: Value, uid: &str) -> Result<()> {
        let _guard = STORE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let path = self.home.join("profiles.yaml");
        let mut doc = read_yaml_strict(&path)?;
        let root = doc.as_mapping_mut().context("订阅配置格式不正确")?;
        let items = root
            .entry(Value::String("items".into()))
            .or_insert_with(|| Value::Sequence(Default::default()));
        let seq = items.as_sequence_mut().context("订阅列表格式不正确")?;
        seq.push(item);
        if root.get(&Value::String("current".into())).and_then(|v| v.as_str()).is_none() {
            root.insert(Value::String("current".into()), Value::String(uid.to_string()));
        }
        write_yaml(&path, &doc)
    }

    pub fn delete_profile(&self, uid: &str) -> Result<()> {
        let file = {
            let _guard = STORE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            let path = self.home.join("profiles.yaml");
            let mut doc = read_yaml_strict(&path)?;
            let file = profile_file(&doc, uid);
            let root = doc.as_mapping_mut().context("订阅配置格式不正确")?;
            if let Some(seq) = root.get_mut(&Value::String("items".into())).and_then(|v| v.as_sequence_mut()) {
                seq.retain(|item| text_of(item.get("uid")) != uid);
            }
            if text_of(root.get(&Value::String("current".into()))) == uid {
                let next = root
                    .get(Value::String("items".into()))
                    .and_then(|v| v.as_sequence())
                    .and_then(|seq| {
                        seq.iter().find_map(|item| {
                            let kind = text_of(item.get("type"));
                            if kind == "remote" || kind == "local" {
                                Some(text_of(item.get("uid")))
                            } else {
                                None
                            }
                        })
                    });
                match next {
                    Some(next) if !next.is_empty() => {
                        root.insert(Value::String("current".into()), Value::String(next));
                    }
                    _ => {
                        root.insert(Value::String("current".into()), Value::Null);
                    }
                }
            }
            write_yaml(&path, &doc)?;
            file
        };
        if let Some(file) = file {
            if let Ok(safe) = safe_profile_filename(&file) {
                let target = self.home.join("profiles").join(safe);
                let _ = fs::remove_file(target);
            }
        }
        Ok(())
    }

    pub fn reorder(&self, uid: &str, up: bool) -> Result<()> {
        let _guard = STORE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let path = self.home.join("profiles.yaml");
        let mut doc = read_yaml_strict(&path)?;
        let root = doc.as_mapping_mut().context("订阅配置格式不正确")?;
        let seq = root
            .get_mut(&Value::String("items".into()))
            .and_then(|v| v.as_sequence_mut())
            .context("订阅列表为空")?;
        let index = seq.iter().position(|item| text_of(item.get("uid")) == uid).context("找不到订阅")?;
        let target = if up { index.saturating_sub(1) } else { (index + 1).min(seq.len() - 1) };
        if target != index {
            seq.swap(index, target);
        }
        write_yaml(&path, &doc)
    }

    pub fn create_profile(&self, kind: &str, name: &str) -> Result<String> {
        let kind = match kind {
            "remote" | "local" | "merge" | "script" => kind,
            _ => "local",
        };
        let uid = if kind == "merge" && !self.kind_exists("merge") {
            "Merge".to_string()
        } else if kind == "script" && !self.kind_exists("script") {
            "Script".to_string()
        } else {
            new_uid()
        };
        let file = if kind == "script" { format!("{uid}.js") } else { format!("{uid}.yaml") };
        let body = match kind {
            "script" => SCRIPT_TEMPLATE,
            "merge" if uid == "Merge" => MERGE_GLOBAL,
            "merge" => MERGE_EMPTY,
            _ => "# Clash Verge\n",
        };
        atomic_write(&self.home.join("profiles").join(&file), body.as_bytes()).context("写入订阅文件失败")?;
        let mut item = Mapping::new();
        item.insert(Value::String("uid".into()), Value::String(uid.clone()));
        item.insert(Value::String("type".into()), Value::String(kind.into()));
        item.insert(Value::String("name".into()), Value::String(if name.trim().is_empty() { "未命名".into() } else { name.trim().to_string() }));
        item.insert(Value::String("file".into()), Value::String(file));
        item.insert(Value::String("updated".into()), Value::from(now_secs()));
        self.push_item(Value::Mapping(item), &uid)?;
        Ok(uid)
    }

    pub fn set_current(&self, uid: &str) -> Result<()> {
        let _guard = STORE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let path = self.home.join("profiles.yaml");
        let mut doc = read_yaml_strict(&path)?;
        let root = doc.as_mapping_mut().context("订阅配置格式不正确")?;
        root.insert(Value::String("current".into()), Value::String(uid.to_string()));
        write_yaml(&path, &doc)
    }

    pub fn profile_by_uid(&self, uid: &str) -> Result<ProfileCard> {
        self.load().profiles.into_iter().find(|item| item.uid == uid).context("找不到订阅")
    }

    pub fn read_profile_text(&self, uid: &str) -> Result<String> {
        let path = self.profile_path(uid)?;
        fs::read_to_string(&path).with_context(|| format!("读取订阅失败: {}", path.display()))
    }

    pub fn profile_path(&self, uid: &str) -> Result<PathBuf> {
        let card = self.profile_by_uid(uid)?;
        let file = safe_profile_filename(&card.file)?;
        Ok(self.home.join("profiles").join(file))
    }

    pub fn runtime_path(&self) -> PathBuf {
        self.home.join("clash-verge.yaml")
    }

    pub fn launch_config(&self, verge: &VergeView, allow_tun: bool) -> Result<PathBuf> {
        let runtime = self.runtime_path();
        if !runtime.is_file() {
            let uid = self
                .load()
                .profiles
                .into_iter()
                .find(|item| item.current)
                .map(|item| item.uid)
                .context("no current profile")?;
            self.write_runtime_from_profile(&uid, verge)?;
        }
        let mut doc = read_yaml(&runtime);
        let root = doc.as_mapping_mut().context("runtime config is empty")?;
        if root.is_empty() {
            anyhow::bail!("runtime config is empty");
        }
        root.remove(&Value::String("external-controller-pipe".into()));
        let controller_value = if verge.enable_external_controller {
            let controller = verge
                .controller
                .trim()
                .trim_start_matches("https://")
                .trim_start_matches("http://")
                .trim_end_matches('/');
            if controller.is_empty() { "127.0.0.1:9097".into() } else { controller.to_string() }
        } else if cfg!(windows) {
            // Sidecar receives `-ext-ctl-pipe` on the command line so TCP stays closed when disabled.
            String::new()
        } else {
            loopback_controller(&verge.controller)
        };
        root.insert(
            Value::String("external-controller".into()),
            Value::String(controller_value),
        );
        if verge.secret.is_empty() {
            root.remove(&Value::String("secret".into()));
        } else {
            root.insert(Value::String("secret".into()), Value::String(verge.secret.clone()));
        }
        let enable_tun = allow_tun && verge.tun;
        let tun = root.entry(Value::String("tun".into())).or_insert_with(|| Value::Mapping(Mapping::new()));
        if tun.as_mapping().is_none() {
            *tun = Value::Mapping(Mapping::new());
        }
        if let Some(map) = tun.as_mapping_mut() {
            map.insert(Value::String("enable".into()), Value::Bool(enable_tun));
            if enable_tun {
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
        if enable_tun {
            tune_dns_for_tun(root, verge.ipv6);
        }
        let path = self.home.join("clash-verge.launch.yaml");
        write_yaml(&path, &doc)?;
        Ok(path)
    }

    pub fn write_runtime_from_profile(&self, uid: &str, verge: &VergeView) -> Result<PathBuf> {
        let source = self.profile_path(uid)?;
        let body = fs::read_to_string(&source).context("读取订阅失败")?;
        let mut doc: Value = serde_yaml_ng::from_str(&body).context("订阅不是有效的配置")?;
        let card = self.profile_by_uid(uid)?;
        let root = doc.as_mapping_mut().context("订阅不是有效的配置")?;
        let source = dns_override_source(uid, root);
        let apply_dns = self.sync_dns_override(uid, verge, source.as_deref());
        let mut config = std::mem::take(root);
        config = crate::enhance::sequences(
            config,
            self.chain_map(&card.option.rules),
            self.chain_map(&card.option.proxies),
            self.chain_map(&card.option.groups),
        );
        self.overlay_runtime(&mut config, verge, apply_dns);
        let lock = if apply_dns { dns_lock(&verge.dns_text) } else { None };
        let (config, report) = crate::enhance::extensions(
            config,
            &card.name,
            self.chain_map_by_uid("Merge"),
            self.chain_text_by_uid("Script"),
            self.chain_map(&card.option.merge),
            &card.option.merge,
            self.chain_text(&card.option.script),
            &card.option.script,
            verge.enable_builtin_enhanced,
            lock.as_ref(),
        );
        *root = config;
        self.save_script_logs(&report.logs);
        if !report.discarded.is_empty() {
            self.note_enhance(format!(
                "扩展配置或脚本写入了由应用设置接管的字段 {}，这些值已被丢弃",
                report.discarded.join(", ")
            ));
        }
        self.reapply_saved_chain(root);
        let path = self.runtime_path();
        write_yaml(&path, &doc)?;
        Ok(path)
    }

    pub fn save_script_logs(&self, logs: &[(String, Vec<(String, String)>)]) {
        let mut map = Mapping::new();
        for (uid, rows) in logs {
            if uid.is_empty() {
                continue;
            }
            let seq = rows
                .iter()
                .map(|(level, text)| Value::Sequence(vec![Value::String(level.clone()), Value::String(text.clone())]))
                .collect();
            map.insert(Value::String(uid.clone()), Value::Sequence(seq));
        }
        let _ = write_yaml(&self.home.join("script-console.yaml"), &Value::Mapping(map));
    }

    pub fn script_logs(&self) -> HashMap<String, Vec<(String, String)>> {
        let doc = read_yaml(&self.home.join("script-console.yaml"));
        let mut out = HashMap::new();
        if let Some(map) = doc.as_mapping() {
            for (key, value) in map {
                let Some(uid) = key.as_str() else { continue };
                out.insert(uid.to_string(), log_pairs(value));
            }
        } else {
            let pairs = log_pairs(&doc);
            if !pairs.is_empty() {
                out.insert("Script".into(), pairs);
            }
        }
        out
    }

    pub fn note_enhance(&self, text: String) {
        if let Ok(mut notice) = self.enhance_notice.lock() {
            *notice = Some(text);
        }
    }

    pub fn take_enhance_notice(&self) -> Option<String> {
        self.enhance_notice.lock().ok().and_then(|mut notice| notice.take())
    }

    pub fn affects_runtime(&self, uid: &str) -> bool {
        if matches!(uid, "Merge" | "Script") {
            return true;
        }
        let profiles = self.load().profiles;
        let Some(current) = profiles.iter().find(|card| card.current) else { return false };
        current.uid == uid
            || current.option.merge == uid
            || current.option.script == uid
            || current.option.rules == uid
            || current.option.proxies == uid
            || current.option.groups == uid
    }


    pub fn clear_chain(&self) -> Result<PathBuf> {
        let _guard = STORE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let path = self.runtime_path();
        if path.exists() {
            let mut doc = read_yaml_strict(&path)?;
            if doc.as_mapping().is_some() {
                if let Some(root) = doc.as_mapping_mut() {
                    strip_legacy_chain(root);
                    if let Some(seq) = proxy_sequence(root) {
                        clear_dialers(seq);
                    }
                }
                write_yaml(&path, &doc)?;
            }
        }
        let _ = fs::remove_file(self.home.join("chain.json.yaml"));
        Ok(path)
    }

    pub fn apply_chain(&self, nodes: &[String]) -> Result<PathBuf> {
        if nodes.is_empty() {
            return self.clear_chain();
        }
        if nodes.len() < 2 {
            anyhow::bail!("链式代理至少需要 2 个节点");
        }
        let _guard = STORE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let path = self.runtime_path();
        let mut doc = read_yaml_strict(&path)?;
        {
            let root = doc.as_mapping_mut().context("还没有可写入的运行配置")?;
            strip_legacy_chain(root);
            let seq = proxy_sequence(root).context("代理列表格式不正确")?;
            link_dialers(seq, nodes)?;
        }
        write_yaml(&path, &doc)?;
        let mut chain = Mapping::new();
        chain.insert(
            Value::String("nodes".into()),
            Value::Sequence(nodes.iter().cloned().map(Value::String).collect()),
        );
        write_yaml(&self.home.join("chain.json.yaml"), &Value::Mapping(chain))?;
        Ok(path)
    }

    fn reapply_saved_chain(&self, root: &mut Mapping) {
        let saved = chain_of(&read_yaml(&self.home.join("chain.json.yaml")));
        if saved.len() < 2 {
            return;
        }
        strip_legacy_chain(root);
        if let Some(seq) = proxy_sequence(root) {
            let _ = link_dialers(seq, &saved);
        }
    }

    pub fn save_profile_file(&self, uid: &str, body: &str) -> Result<()> {
        let path = self.profile_path(uid)?;
        atomic_write(&path, body.as_bytes()).with_context(|| format!("保存失败: {}", path.display()))?;
        if matches!(uid, "Merge" | "Script") && self.load().verge.auto_backup_on_change {
            let kind = if uid == "Merge" { "merge" } else { "script" };
            let _ = self.create_auto_backup(kind);
        }
        Ok(())
    }

    pub fn update_profile_meta(&self, uid: &str, info: &TrafficInfo) -> Result<()> {
        let _guard = STORE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let path = self.home.join("profiles.yaml");
        let mut doc = read_yaml_strict(&path)?;
        let root = doc.as_mapping_mut().context("订阅配置格式不正确")?;
        let seq = root
            .get_mut(&Value::String("items".into()))
            .and_then(|value| value.as_sequence_mut())
            .context("订阅列表为空")?;
        let item = seq
            .iter_mut()
            .find(|item| text_of(item.get("uid")) == uid)
            .context("找不到订阅")?;
        if let Some(map) = item.as_mapping_mut() {
            map.insert(Value::String("updated".into()), Value::from(now_secs()));
            let mut extra = Mapping::new();
            extra.insert(Value::String("upload".into()), Value::from(info.upload as i64));
            extra.insert(Value::String("download".into()), Value::from(info.download as i64));
            extra.insert(Value::String("total".into()), Value::from(info.total as i64));
            extra.insert(Value::String("expire".into()), Value::from(info.expire as i64));
            map.insert(Value::String("extra".into()), Value::Mapping(extra));
        }
        write_yaml(&path, &doc)
    }

    pub fn create_backup(&self) -> Result<()> {
        self.write_backup("")?;
        Ok(())
    }

    pub fn create_auto_backup(&self, kind: &str) -> Result<()> {
        if !reserve_auto_backup() {
            return Ok(());
        }
        self.write_backup(&format!("auto-{kind}"))?;
        Ok(())
    }

    fn write_backup(&self, suffix: &str) -> Result<String> {
        let (name, bytes) = self.zip_backup()?;
        let name = if suffix.is_empty() {
            name
        } else {
            match name.rsplit_once('.') {
                Some((stem, ext)) => format!("{stem}-{suffix}.{ext}"),
                None => format!("{name}-{suffix}"),
            }
        };
        let root = self.backup_root();
        atomic_write(&root.join(&name), &bytes).context("写入备份失败")?;
        self.prune_auto_backups();
        Ok(name)
    }

    pub fn import_backup(&self, source: &str) -> Result<()> {
        let source = PathBuf::from(source);
        if !source.is_file() {
            anyhow::bail!("找不到备份文件");
        }
        let zip = source.extension().and_then(|ext| ext.to_str()).is_some_and(|ext| ext.eq_ignore_ascii_case("zip"));
        if !zip {
            anyhow::bail!("只支持 zip 备份");
        }
        let name = source.file_name().and_then(|name| name.to_str()).context("备份文件名不正确")?;
        let name = backup_name(name)?;
        let root = self.backup_root();
        fs::create_dir_all(&root).context("创建备份目录失败")?;
        let dest = root.join(&name);
        if dest.exists() {
            anyhow::bail!("备份已存在");
        }
        fs::copy(&source, &dest).context("导入备份失败")?;
        Ok(())
    }

    pub fn export_backup(&self, name: &str, dest: &str) -> Result<()> {
        let source = self.backup_root().join(backup_name(name)?);
        if !source.is_file() {
            anyhow::bail!("找不到备份");
        }
        let dest = PathBuf::from(dest);
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent).context("无法创建导出目录")?;
        }
        fs::copy(&source, &dest).context("导出备份失败")?;
        Ok(())
    }

    pub fn restore_backup(&self, name: &str) -> Result<()> {
        let source = self.backup_root().join(backup_name(name)?);
        let kept = self.load().verge;
        if source.is_file() {
            let meta = fs::metadata(&source).context("找不到备份")?;
            if meta.len() > MAX_BACKUP_ZIP_BYTES {
                anyhow::bail!("备份体积超过 64 MiB 限制");
            }
            let bytes = fs::read(&source).context("找不到备份")?;
            extract_backup_zip(&bytes, &self.home)?;
            let _ = self.patch_verge("webdav_url", Value::String(kept.webdav_url));
            let _ = self.patch_verge("webdav_username", Value::String(kept.webdav_user));
            let _ = self.patch_verge("webdav_password", Value::String(kept.webdav_pass));
            return Ok(());
        }
        if !source.is_dir() {
            anyhow::bail!("找不到备份");
        }
        {
            let _guard = STORE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            for name in ALLOWED_BACKUP_ROOT_FILES {
                let file = source.join(name);
                if !file.is_file() {
                    continue;
                }
                let mut data = fs::read(&file).with_context(|| format!("读取 {name} 失败"))?;
                if *name == "verge.yaml" {
                    data = sanitize_restored_verge_yaml(&data)?;
                }
                atomic_write(&self.home.join(name), &data).with_context(|| format!("恢复 {name} 失败"))?;
            }
            let profiles = source.join("profiles");
            if profiles.is_dir() {
                for entry in fs::read_dir(&profiles).context("读取备份订阅目录失败")? {
                    let entry = entry?;
                    let meta = fs::symlink_metadata(entry.path())?;
                    if meta.file_type().is_symlink() || !meta.is_file() {
                        continue;
                    }
                    let Some(fname) = entry.file_name().into_string().ok() else { continue };
                    if !allowed_backup_profile_name(&fname) {
                        continue;
                    }
                    let data = fs::read(entry.path()).with_context(|| format!("读取订阅 {fname} 失败"))?;
                    atomic_write(&self.home.join("profiles").join(&fname), &data)
                        .with_context(|| format!("恢复订阅 {fname} 失败"))?;
                }
            }
        }
        let _ = self.patch_verge("webdav_url", Value::String(kept.webdav_url));
        let _ = self.patch_verge("webdav_username", Value::String(kept.webdav_user));
        let _ = self.patch_verge("webdav_password", Value::String(kept.webdav_pass));
        Ok(())
    }

    pub fn delete_backup(&self, name: &str) -> Result<()> {
        let path = self.backup_root().join(backup_name(name)?);
        if path.is_dir() {
            fs::remove_dir_all(path).context("删除备份失败")?;
        } else if path.is_file() {
            fs::remove_file(path).context("删除备份失败")?;
        }
        Ok(())
    }

    fn prune_auto_backups(&self) {
        let mut autos = fs::read_dir(self.backup_root())
            .ok()
            .into_iter()
            .flatten()
            .filter_map(|entry| entry.ok())
            .filter(|entry| entry.file_name().to_string_lossy().contains("-auto-"))
            .collect::<Vec<_>>();
        autos.sort_by(|left, right| right.file_name().cmp(&left.file_name()));
        for entry in autos.into_iter().skip(20) {
            let path = entry.path();
            if path.is_file() {
                let _ = fs::remove_file(path);
            } else if path.is_dir() {
                let _ = fs::remove_dir_all(path);
            }
        }
    }

    fn backup_root(&self) -> PathBuf {
        self.home.join("clash-verge-rev-backup")
    }

    pub fn clean_logs(&self, mode: i32) {
        let days: u64 = match mode {
            1 => 1,
            2 => 7,
            3 => 30,
            4 => 90,
            _ => return,
        };
        let Some(cutoff) = SystemTime::now().checked_sub(std::time::Duration::from_secs(days * 86_400)) else {
            return;
        };
        let Ok(entries) = fs::read_dir(self.home.join("logs")) else { return; };
        for entry in entries.flatten() {
            let Ok(meta) = entry.metadata() else { continue };
            if meta.is_file() && meta.modified().ok().is_some_and(|time| time < cutoff) {
                let _ = fs::remove_file(entry.path());
            }
        }
    }

    pub fn ensure_links(&self, parent: &str) -> Result<()> {
        let card = self.profile_by_uid(parent)?;
        if card.kind != "remote" && card.kind != "local" {
            return Ok(());
        }
        for kind in ["merge", "script", "rules", "proxies", "groups"] {
            self.ensure_link(parent, kind)?;
        }
        Ok(())
    }

    pub fn ensure_link(&self, parent: &str, kind: &str) -> Result<String> {
        let card = self.profile_by_uid(parent)?;
        if card.kind == kind {
            return Ok(card.uid);
        }
        let existing = match kind {
            "merge" => card.option.merge.clone(),
            "script" => card.option.script.clone(),
            "rules" => card.option.rules.clone(),
            "proxies" => card.option.proxies.clone(),
            "groups" => card.option.groups.clone(),
            _ => String::new(),
        };
        if !existing.is_empty() && self.profile_by_uid(&existing).is_ok() {
            return Ok(existing);
        }
        let child = self.create_chain_item(kind)?;
        self.set_option_link(parent, kind, &child)?;
        Ok(child)
    }

    pub fn save_profile_form(&self, form: &ProfileForm) -> Result<()> {
        self.with_item(&form.uid, |map| {
            map.insert(Value::String("name".into()), Value::String(form.name.trim().to_string()));
            if form.desc.trim().is_empty() {
                map.remove(Value::String("desc".into()));
            } else {
                map.insert(Value::String("desc".into()), Value::String(form.desc.trim().to_string()));
            }
            let url = form.url.trim();
            if url.is_empty() {
                map.remove(Value::String("url".into()));
            } else {
                map.insert(Value::String("url".into()), Value::String(url.to_string()));
            }
            let option = map
                .entry(Value::String("option".into()))
                .or_insert_with(|| Value::Mapping(Mapping::new()));
            if option.as_mapping().is_none() {
                *option = Value::Mapping(Mapping::new());
            }
            let option = option.as_mapping_mut().context("订阅选项格式不正确")?;
            put_text_option(option, "user_agent", form.user_agent.trim());
            put_number_option(option, "update_interval", form.update_interval);
            put_number_option(option, "timeout_seconds", form.timeout_seconds);
            option.insert(Value::String("with_proxy".into()), Value::Bool(form.with_proxy));
            option.insert(Value::String("self_proxy".into()), Value::Bool(form.self_proxy));
            option.insert(Value::String("danger_accept_invalid_certs".into()), Value::Bool(form.invalid_certs));
            option.insert(Value::String("allow_auto_update".into()), Value::Bool(form.allow_auto));
            Ok(())
        })
    }

    pub fn note_profile_headers(&self, uid: &str, home: Option<&str>, interval: Option<u64>) -> Result<()> {
        self.with_item(uid, |map| {
            if let Some(home) = home
                .map(str::trim)
                .filter(|text| {
                    let lower = text.to_ascii_lowercase();
                    (lower.starts_with("http://") || lower.starts_with("https://"))
                        && !text.chars().any(|ch| ch.is_control())
                })
            {
                map.insert(Value::String("home".into()), Value::String(home.to_string()));
            }
            if let Some(interval) = interval.filter(|value| *value > 0) {
                let option = map
                    .entry(Value::String("option".into()))
                    .or_insert_with(|| Value::Mapping(Mapping::new()));
                if option.as_mapping().is_none() {
                    *option = Value::Mapping(Mapping::new());
                }
                if let Some(option) = option.as_mapping_mut() {
                    let current = option.get(Value::String("update_interval".into())).and_then(Value::as_i64).unwrap_or(0);
                    if current <= 0 {
                        option.insert(Value::String("update_interval".into()), Value::from(interval as i64));
                    }
                }
            }
            Ok(())
        })
    }

    pub fn record_selected(&self, group: &str, node: &str) -> Result<()> {
        let Some(current) = self.load().profiles.into_iter().find(|item| item.current) else {
            return Ok(());
        };
        self.with_item(&current.uid, |map| {
            let selected = map
                .entry(Value::String("selected".into()))
                .or_insert_with(|| Value::Sequence(Default::default()));
            if selected.as_sequence().is_none() {
                *selected = Value::Sequence(Default::default());
            }
            let seq = selected.as_sequence_mut().context("节点记录格式不正确")?;
            if let Some(found) = seq.iter_mut().find(|item| text_of(item.get("name")) == group) {
                if let Some(found) = found.as_mapping_mut() {
                    found.insert(Value::String("now".into()), Value::String(node.to_string()));
                }
            } else {
                let mut row = Mapping::new();
                row.insert(Value::String("name".into()), Value::String(group.to_string()));
                row.insert(Value::String("now".into()), Value::String(node.to_string()));
                seq.push(Value::Mapping(row));
            }
            Ok(())
        })
    }

    pub fn forget_selected(&self, group: &str) -> Result<()> {
        let Some(current) = self.load().profiles.into_iter().find(|item| item.current) else {
            return Ok(());
        };
        self.with_item(&current.uid, |map| {
            if let Some(seq) = map.get_mut(&Value::String("selected".into())).and_then(Value::as_sequence_mut) {
                seq.retain(|item| text_of(item.get("name")) != group);
            }
            Ok(())
        })
    }

    pub fn ensure_globals(&self) -> Result<()> {
        if !self.uid_exists("Merge") {
            self.create_fixed("Merge", "merge", "全局扩展覆写配置", "yaml", MERGE_GLOBAL)?;
        }
        if !self.uid_exists("Script") {
            self.create_fixed("Script", "script", "全局扩展脚本", "js", SCRIPT_TEMPLATE)?;
        }
        Ok(())
    }

    fn uid_exists(&self, uid: &str) -> bool {
        self.load().profiles.iter().any(|item| item.uid == uid)
    }

    fn create_fixed(&self, uid: &str, kind: &str, name: &str, ext: &str, body: &str) -> Result<()> {
        let file = format!("{uid}.{ext}");
        atomic_write(&self.home.join("profiles").join(&file), body.as_bytes()).context("写入扩展文件失败")?;
        let mut item = Mapping::new();
        item.insert(Value::String("uid".into()), Value::String(uid.into()));
        item.insert(Value::String("type".into()), Value::String(kind.into()));
        item.insert(Value::String("name".into()), Value::String(name.into()));
        item.insert(Value::String("file".into()), Value::String(file));
        item.insert(Value::String("updated".into()), Value::from(now_secs()));
        self.push_item(Value::Mapping(item), uid)
    }

    fn kind_exists(&self, kind: &str) -> bool {
        self.load().profiles.iter().any(|item| item.kind == kind)
    }

    fn create_chain_item(&self, kind: &str) -> Result<String> {
        let uid = new_uid();
        let (file, body) = match kind {
            "script" => (format!("{uid}.js"), SCRIPT_TEMPLATE),
            "rules" => (format!("{uid}.yaml"), RULES_TEMPLATE),
            "proxies" => (format!("{uid}.yaml"), PROXIES_TEMPLATE),
            "groups" => (format!("{uid}.yaml"), GROUPS_TEMPLATE),
            _ => (format!("{uid}.yaml"), MERGE_EMPTY),
        };
        atomic_write(&self.home.join("profiles").join(&file), body.as_bytes()).context("写入扩展文件失败")?;
        let mut item = Mapping::new();
        item.insert(Value::String("uid".into()), Value::String(uid.clone()));
        item.insert(Value::String("type".into()), Value::String(kind.into()));
        item.insert(Value::String("name".into()), Value::String(chain_name(kind).into()));
        item.insert(Value::String("file".into()), Value::String(file));
        item.insert(Value::String("updated".into()), Value::from(now_secs()));
        self.push_item(Value::Mapping(item), &uid)?;
        Ok(uid)
    }

    fn set_option_link(&self, parent: &str, kind: &str, child: &str) -> Result<()> {
        let key = match kind {
            "merge" | "script" | "rules" | "proxies" | "groups" => kind,
            _ => return Ok(()),
        };
        self.with_item(parent, |map| {
            let option = map
                .entry(Value::String("option".into()))
                .or_insert_with(|| Value::Mapping(Mapping::new()));
            if option.as_mapping().is_none() {
                *option = Value::Mapping(Mapping::new());
            }
            option
                .as_mapping_mut()
                .context("订阅选项格式不正确")?
                .insert(Value::String(key.into()), Value::String(child.to_string()));
            Ok(())
        })
    }

    fn with_item<F>(&self, uid: &str, change: F) -> Result<()>
    where
        F: FnOnce(&mut Mapping) -> Result<()>,
    {
        let _guard = STORE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let path = self.home.join("profiles.yaml");
        let mut doc = read_yaml_strict(&path)?;
        let root = doc.as_mapping_mut().context("订阅配置格式不正确")?;
        let seq = root
            .get_mut(&Value::String("items".into()))
            .and_then(Value::as_sequence_mut)
            .context("订阅列表为空")?;
        let item = seq.iter_mut().find(|item| text_of(item.get("uid")) == uid).context("找不到订阅")?;
        let map = item.as_mapping_mut().context("订阅格式不正确")?;
        change(map)?;
        write_yaml(&path, &doc)
    }

    fn chain_map(&self, uid: &str) -> Option<Mapping> {
        if uid.is_empty() { None } else { self.chain_map_by_uid(uid) }
    }

    fn chain_map_by_uid(&self, uid: &str) -> Option<Mapping> {
        let text = self.read_profile_text(uid).ok()?;
        serde_yaml_ng::from_str::<Mapping>(&text).ok()
    }

    fn chain_text(&self, uid: &str) -> Option<String> {
        if uid.is_empty() { None } else { self.chain_text_by_uid(uid) }
    }

    fn chain_text_by_uid(&self, uid: &str) -> Option<String> {
        self.read_profile_text(uid).ok()
    }

    pub fn save_tun(&self, detail: &TunView) -> Result<()> {
        let _guard = STORE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        for name in ["config.yaml", "clash-verge.yaml"] {
            let path = self.home.join(name);
            if !path.exists() && name == "config.yaml" {
                continue;
            }
            let mut doc = read_yaml_strict(&path)?;
            let root = doc.as_mapping_mut().context("配置格式不正确")?;
            let tun = root.entry(Value::String("tun".into())).or_insert_with(|| Value::Mapping(Mapping::new()));
            if tun.as_mapping().is_none() {
                *tun = Value::Mapping(Mapping::new());
            }
            if let Some(map) = tun.as_mapping_mut() {
                let enabled = map.get(Value::String("enable".into())).and_then(Value::as_bool).unwrap_or(false);
                write_tun(map, enabled, detail, true);
            }
            write_yaml(&path, &doc)?;
        }
        Ok(())
    }

    pub fn zip_backup(&self) -> Result<(String, Vec<u8>)> {
        let os = if cfg!(windows) { "windows" } else if cfg!(target_os = "macos") { "macos" } else { "linux" };
        let name = format!("{os}-backup-{}.zip", chrono::Local::now().format("%Y-%m-%d_%H-%M-%S"));
        let cursor = std::io::Cursor::new(Vec::new());
        let mut archive = zip::ZipWriter::new(cursor);
        let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        let profiles = self.home.join("profiles");
        if profiles.is_dir() {
            archive.add_directory("profiles/", options).ok();
            for entry in fs::read_dir(&profiles).context("读取订阅目录失败")?.flatten() {
                if !entry.path().is_file() { continue; }
                let Some(file_name) = entry.file_name().into_string().ok() else { continue; };
                archive.start_file(format!("profiles/{file_name}"), options).context("写入备份失败")?;
                let bytes = fs::read(entry.path()).context("读取订阅文件失败")?;
                std::io::Write::write_all(&mut archive, &bytes).context("写入备份失败")?;
            }
        }
        for file_name in ["config.yaml", "clash-verge.yaml", "profiles.yaml", "dns_config.yaml"] {
            let path = self.home.join(file_name);
            if !path.is_file() { continue; }
            archive.start_file(file_name, options).context("写入备份失败")?;
            let bytes = fs::read(&path).context("读取配置失败")?;
            std::io::Write::write_all(&mut archive, &bytes).context("写入备份失败")?;
        }
        let verge_path = self.home.join("verge.yaml");
        if verge_path.is_file() {
            let mut doc = read_yaml(&verge_path);
            if let Some(root) = doc.as_mapping_mut() {
                root.remove(&Value::String("webdav_url".into()));
                root.remove(&Value::String("webdav_username".into()));
                root.remove(&Value::String("webdav_password".into()));
            }
            archive.start_file("verge.yaml", options).context("写入备份失败")?;
            let text = serde_yaml_ng::to_string(&doc).context("序列化配置失败")?;
            std::io::Write::write_all(&mut archive, text.as_bytes()).context("写入备份失败")?;
        }
        let cursor = archive.finish().context("完成备份失败")?;
        Ok((name, cursor.into_inner()))
    }

    fn overlay_runtime(&self, root: &mut Mapping, verge: &VergeView, apply_dns: bool) {
        root.insert(Value::String("mixed-port".into()), Value::from(verge.mixed_port as i64));
        root.insert(Value::String("allow-lan".into()), Value::Bool(verge.allow_lan));
        root.insert(Value::String("mode".into()), Value::String(verge.mode.clone()));
        root.insert(Value::String("ipv6".into()), Value::Bool(verge.ipv6));
        root.insert(Value::String("unified-delay".into()), Value::Bool(verge.unified_delay));
        root.insert(Value::String("log-level".into()), Value::String(verge.log_level.clone()));
        if verge.socks_enabled {
            root.insert(Value::String("socks-port".into()), Value::from(verge.socks_port as i64));
        } else {
            root.remove(&Value::String("socks-port".into()));
        }
        if verge.http_enabled {
            root.insert(Value::String("port".into()), Value::from(verge.http_port as i64));
        } else {
            root.remove(&Value::String("port".into()));
        }
        apply_optional_port(root, "redir-port", verge.redir_enabled, verge.redir_port, cfg!(not(windows)));
        apply_optional_port(root, "tproxy-port", verge.tproxy_enabled, verge.tproxy_port, cfg!(target_os = "linux"));
        root.remove(&Value::String("external-controller-pipe".into()));
        if verge.enable_external_controller {
            let controller = verge.controller.trim();
            let controller = if controller.is_empty() { "127.0.0.1:9097" } else { controller };
            root.insert(Value::String("external-controller".into()), Value::String(controller.into()));
        } else if cfg!(windows) {
            root.insert(Value::String("external-controller".into()), Value::String(String::new()));
        } else {
            root.insert(Value::String("external-controller".into()), Value::String(loopback_controller(&verge.controller)));
        }
        if verge.secret.is_empty() {
            root.remove(&Value::String("secret".into()));
        } else {
            root.insert(Value::String("secret".into()), Value::String(verge.secret.clone()));
        }
        if verge.cors_set {
            root.insert(Value::String("external-controller-cors".into()), cors_value(verge.cors_private, &verge.cors_origins));
        }
        let tun = root.entry(Value::String("tun".into())).or_insert_with(|| Value::Mapping(Mapping::new()));
        if tun.as_mapping().is_none() {
            *tun = Value::Mapping(Mapping::new());
        }
        if let Some(map) = tun.as_mapping_mut() {
            write_tun(map, verge.tun, &verge.tun_detail, false);
        }
        if verge.tun {
            tune_dns_for_tun(root, verge.ipv6);
        }
        if apply_dns {
            merge_dns_config(root, &verge.dns_text);
        }
        if verge.tunnels.is_empty() {
            root.remove(&Value::String("tunnels".into()));
        } else {
            root.insert(Value::String("tunnels".into()), tunnel_values(&verge.tunnels));
        }
    }
}

#[derive(Default)]
pub struct TrafficInfo {
    pub upload: u64,
    pub download: u64,
    pub total: u64,
    pub expire: u64,
}

pub fn parse_subscription_info(header: &str) -> TrafficInfo {
    let mut info = TrafficInfo::default();
    for part in header.split(';') {
        let mut pair = part.split('=');
        let key = pair.next().unwrap_or("").trim();
        let value = pair.next().unwrap_or("").trim().parse::<u64>().unwrap_or(0);
        match key {
            "upload" => info.upload = value,
            "download" => info.download = value,
            "total" => info.total = value,
            "expire" => info.expire = value,
            _ => {}
        }
    }
    info
}

pub fn app_home() -> PathBuf {
    if let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join(".config")))
        && dir.join("PORTABLE").is_file()
    {
        return dir;
    }
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("io.github.clash-verge-rev.clash-verge-rev")
}

pub fn safe_profile_filename(file: &str) -> Result<&str> {
    let trimmed = file.trim();
    if trimmed.is_empty()
        || trimmed != file
        || file.contains('/')
        || file.contains('\\')
        || file.contains("..")
        || file.contains(':')
        || file.contains('\0')
    {
        anyhow::bail!("订阅文件名不安全");
    }
    let mut components = Path::new(file).components();
    match (components.next(), components.next()) {
        (Some(std::path::Component::Normal(_)), None) => Ok(file),
        _ => anyhow::bail!("订阅文件名不安全"),
    }
}

fn allowed_backup_profile_name(name: &str) -> bool {
    if safe_profile_filename(name).is_err() {
        return false;
    }
    Path::new(name)
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            ext.eq_ignore_ascii_case("yaml")
                || ext.eq_ignore_ascii_case("yml")
                || ext.eq_ignore_ascii_case("js")
                || ext.eq_ignore_ascii_case("txt")
        })
}

fn sanitize_restored_verge_yaml(bytes: &[u8]) -> Result<Vec<u8>> {
    let text = std::str::from_utf8(bytes).context("备份中的 verge.yaml 不是有效的 UTF-8 文本")?;
    let mut doc: Value = serde_yaml_ng::from_str(text).context("备份中的 verge.yaml 格式无效")?;
    if let Some(root) = doc.as_mapping_mut() {
        // Strip arbitrary startup command execution from restored backups.
        root.remove(&Value::String("startup_script".into()));
    }
    serde_yaml_ng::to_string(&doc)
        .map(String::into_bytes)
        .context("序列化恢复配置失败")
}

struct StagingDirGuard(PathBuf);

impl Drop for StagingDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn extract_backup_zip(bytes: &[u8], home: &Path) -> Result<()> {
    use std::collections::HashSet;
    use std::io::Read as _;

    static STAGE_SEQ: AtomicU64 = AtomicU64::new(0);
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).context("备份不是有效的压缩包")?;
    if archive.len() > MAX_BACKUP_ENTRIES {
        anyhow::bail!("备份文件条目数量超过限制");
    }

    fs::create_dir_all(home).context("创建配置目录失败")?;
    let existing_verge = read_yaml(&home.join("verge.yaml"));
    let seq = STAGE_SEQ.fetch_add(1, Ordering::Relaxed);
    let stage_parent = home.parent().unwrap_or(home);
    let staging = stage_parent.join(format!(".clash-verge-restore-{}-{seq}", std::process::id()));
    fs::create_dir_all(&staging).context("创建恢复暂存目录失败")?;
    let _staging_guard = StagingDirGuard(staging.clone());

    let mut total_bytes: u64 = 0;
    let mut seen_targets: HashSet<PathBuf> = HashSet::new();
    let mut staged_files: Vec<(PathBuf, PathBuf)> = Vec::new();

    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).context("读取备份条目失败")?;
        if entry.is_symlink() || entry.unix_mode().is_some_and(|mode| (mode & 0o170000) == 0o120000) {
            anyhow::bail!("备份包含不允许的符号链接");
        }
        let raw_name = entry.name().context("备份条目文件名无效")?.into_owned();
        if raw_name.contains('\\')
            || raw_name.contains('\0')
            || raw_name.contains(':')
            || raw_name.starts_with('/')
        {
            anyhow::bail!("备份包含不安全路径");
        }
        let rel = entry.enclosed_name().context("备份包含越界路径")?;
        if entry.is_dir() {
            continue;
        }

        let parts: Vec<std::path::Component<'_>> = rel.components().collect();
        let target_rel = match parts.as_slice() {
            [std::path::Component::Normal(name)] => {
                let Some(name_str) = name.to_str() else { continue };
                if !ALLOWED_BACKUP_ROOT_FILES.contains(&name_str) {
                    continue;
                }
                PathBuf::from(name_str)
            }
            [std::path::Component::Normal(dir), std::path::Component::Normal(name)]
                if dir.to_str() == Some("profiles") =>
            {
                let Some(name_str) = name.to_str() else { continue };
                if !allowed_backup_profile_name(name_str) {
                    continue;
                }
                PathBuf::from("profiles").join(name_str)
            }
            _ => continue,
        };

        if !seen_targets.insert(target_rel.clone()) {
            anyhow::bail!("备份包含重复的配置文件条目");
        }

        let remaining = MAX_BACKUP_UNCOMPRESSED_BYTES.saturating_sub(total_bytes);
        if entry.size() > remaining {
            anyhow::bail!("备份解压体积超过 50 MiB 限制");
        }
        let mut data = Vec::new();
        (&mut entry)
            .take(remaining.saturating_add(1))
            .read_to_end(&mut data)
            .context("解压备份条目失败")?;
        total_bytes = total_bytes.saturating_add(data.len() as u64);
        if total_bytes > MAX_BACKUP_UNCOMPRESSED_BYTES {
            anyhow::bail!("备份解压体积超过 50 MiB 限制");
        }

        if target_rel == Path::new("verge.yaml") {
            let mut sanitized = sanitize_restored_verge_yaml(&data)?;
            // Preserve current WebDAV credentials before atomic swap when already configured locally.
            if let Ok(text) = std::str::from_utf8(&sanitized)
                && let Ok(mut doc) = serde_yaml_ng::from_str::<Value>(text)
                && let Some(root) = doc.as_mapping_mut()
            {
                for key in ["webdav_url", "webdav_username", "webdav_password"] {
                    let current = text_of(existing_verge.get(key));
                    if !current.is_empty() {
                        root.insert(Value::String(key.into()), Value::String(current));
                    }
                }
                if let Ok(encoded) = serde_yaml_ng::to_string(&doc) {
                    sanitized = encoded.into_bytes();
                }
            }
            data = sanitized;
        }

        let staged_path = staging.join(&target_rel);
        if let Some(parent) = staged_path.parent() {
            fs::create_dir_all(parent).context("创建暂存目录失败")?;
        }
        let mut out = fs::File::create(&staged_path).context("写入恢复暂存文件失败")?;
        std::io::Write::write_all(&mut out, &data).context("写入恢复暂存文件失败")?;
        out.sync_all().context("刷新恢复暂存文件失败")?;
        drop(out);

        staged_files.push((staged_path, home.join(&target_rel)));
    }

    if staged_files.is_empty() {
        anyhow::bail!("备份中没有可恢复的配置文件");
    }

    let _guard = STORE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    for (staged, dest) in staged_files {
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent).context("创建目标目录失败")?;
        }
        replace_file(&staged, &dest).context("恢复备份文件失败")?;
    }
    Ok(())
}

pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    static TMP_SEQ: AtomicU64 = AtomicU64::new(0);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).with_context(|| format!("创建目录失败: {}", parent.display()))?;
    }
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    let base = path.file_name().and_then(|name| name.to_str()).unwrap_or("file");
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = dir.join(format!(".{base}.{}.{seq}.tmp", std::process::id()));
    let result = (|| -> Result<()> {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)
            .with_context(|| format!("创建临时文件失败: {}", tmp.display()))?;
        std::io::Write::write_all(&mut file, bytes)
            .with_context(|| format!("写入临时文件失败: {}", tmp.display()))?;
        file.sync_all()
            .with_context(|| format!("刷新临时文件失败: {}", tmp.display()))?;
        drop(file);
        replace_file(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

#[cfg(windows)]
fn replace_file(from: &Path, to: &Path) -> Result<()> {
    use std::os::windows::ffi::OsStrExt as _;
    use windows_sys::Win32::Storage::FileSystem::{
        MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW,
    };

    let src: Vec<u16> = from.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    let dst: Vec<u16> = to.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    let mut last_err = None;
    for attempt in 0..3 {
        let ok = unsafe {
            MoveFileExW(
                src.as_ptr(),
                dst.as_ptr(),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
        };
        if ok != 0 {
            return Ok(());
        }
        let err = std::io::Error::last_os_error();
        let transient = matches!(err.raw_os_error(), Some(5 | 32));
        last_err = Some(err);
        if !transient || attempt == 2 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let err = last_err.unwrap_or_else(|| std::io::Error::other("replace file failed"));
    Err(anyhow::Error::new(err)).with_context(|| format!("写入失败: {}", to.display()))
}

#[cfg(not(windows))]
fn replace_file(from: &Path, to: &Path) -> Result<()> {
    fs::rename(from, to).with_context(|| format!("写入失败: {}", to.display()))
}

fn read_yaml(path: &Path) -> Value {
    fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_yaml_ng::from_str(&text).ok())
        .filter(|value: &Value| value.as_mapping().is_some())
        .unwrap_or_else(|| Value::Mapping(Mapping::new()))
}

fn read_yaml_strict(path: &Path) -> Result<Value> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Value::Mapping(Mapping::new()));
        }
        Err(err) => {
            return Err(err).with_context(|| format!("读取配置失败: {}", path.display()));
        }
    };
    if text.trim().is_empty() {
        return Ok(Value::Mapping(Mapping::new()));
    }
    let doc: Value = serde_yaml_ng::from_str(&text)
        .with_context(|| format!("配置文件损坏，已取消写入: {}", path.display()))?;
    if doc.is_null() {
        return Ok(Value::Mapping(Mapping::new()));
    }
    if doc.as_mapping().is_none() {
        anyhow::bail!("配置格式不正确，已取消写入: {}", path.display());
    }
    Ok(doc)
}

fn write_yaml(path: &Path, value: &Value) -> Result<()> {
    let text = serde_yaml_ng::to_string(value).context("序列化配置失败")?;
    atomic_write(path, text.as_bytes())
}

fn patch_key(path: &Path, key: &str, value: Value) -> Result<()> {
    let _guard = STORE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut doc = read_yaml_strict(path)?;
    let root = doc.as_mapping_mut().context("配置格式不正确")?;
    root.insert(Value::String(key.into()), value);
    write_yaml(path, &doc)
}

fn verge_view(verge: &Value, clash: &Value, runtime: &Value) -> VergeView {
    let mut view = VergeView::default();
    view.language = text_at(verge, "language", "zh");
    view.theme_mode = text_at(verge, "theme_mode", "system");
    view.collapse_navbar = bool_at(verge, "collapse_navbar", false);
    view.system_proxy = bool_at(verge, "enable_system_proxy", false);
    view.tun = bool_at(verge, "enable_tun_mode", false);
    view.auto_launch = bool_at(verge, "enable_auto_launch", false);
    view.silent_start = bool_at(verge, "enable_silent_start", false);
    view.webdav_url = text_at(verge, "webdav_url", "");
    view.webdav_user = text_at(verge, "webdav_username", "");
    view.webdav_pass = text_at(verge, "webdav_password", "");
    view.latency_url = text_at(verge, "default_latency_test", "https://www.gstatic.com/generate_204");
    view.latency_timeout = number_at(verge, "default_latency_timeout", 5000) as u64;
    view.traffic_graph = bool_at(verge, "traffic_graph", true);
    view.auto_check_update = bool_at(verge, "auto_check_update", true);
    view.bypass = text_at(verge, "system_proxy_bypass", DEFAULT_BYPASS);
    if view.bypass.is_empty() {
        view.bypass = DEFAULT_BYPASS.into();
    }
    view.clash_core = text_at(verge, "clash_core", "verge-mihomo");
    view.tray_event = text_at(verge, "tray_event", "main_window");
    view.env_type = text_at(verge, "env_type", if cfg!(windows) { "powershell" } else { "bash" });
    view.start_page = text_at(verge, "start_page", "/");
    view.startup_script = text_at(verge, "startup_script", "");
    view.enable_memory = bool_at(verge, "enable_memory_usage", true);
    view.enable_group_icon = bool_at(verge, "enable_group_icon", true);
    view.menu_icon = text_at(verge, "menu_icon", "monochrome");
    view.notice_position = text_at(verge, "notice_position", "top-right");
    view.enable_dns = bool_at(verge, "enable_dns_settings", false);
    view.enable_external_controller = bool_at(verge, "enable_external_controller", false);
    view.hover_navigator = bool_at(verge, "enable_hover_jump_navigator", true);
    view.pause_traffic_on_blur = bool_at(verge, "pause_render_traffic_stats_on_blur", false);
    view.enable_tray_speed = bool_at(verge, "enable_tray_speed", false);
    view.enable_tray_icon = bool_at(verge, "enable_tray_icon", true);
    view.enable_global_hotkey = bool_at(verge, "enable_global_hotkey", true);
    view.hotkeys = string_list(verge, "hotkeys");
    view.enable_proxy_guard = bool_at(verge, "enable_proxy_guard", false);
    view.proxy_guard_duration = number_at(verge, "proxy_guard_duration", 30) as u64;
    view.use_default_bypass = bool_at(verge, "use_default_bypass", true);
    view.enable_bypass_check = bool_at(verge, "enable_bypass_check", true);
    view.proxy_auto_config = bool_at(verge, "proxy_auto_config", false);
    view.proxy_host = text_at(verge, "proxy_host", "127.0.0.1");
    view.pac_file_content = text_at(verge, "pac_file_content", "");
    view.web_ui_set = verge.get("web_ui_list").is_some();
    view.web_ui_list = string_list(verge, "web_ui_list");
    view.enable_auto_delay = bool_at(verge, "enable_auto_delay_detection", false);
    view.auto_delay_minutes = number_at(verge, "auto_delay_detection_interval_minutes", 10) as u64;
    view.auto_close_connection = bool_at(verge, "auto_close_connection", true);
    view.auto_log_clean = number_at(verge, "auto_log_clean", 2) as i32;
    view.enable_builtin_enhanced = bool_at(verge, "enable_builtin_enhanced", true);
    view.proxy_layout_column = number_at(verge, "proxy_layout_column", 0) as u8;
    view.auto_backup = bool_at(verge, "enable_auto_backup_schedule", false);
    view.auto_backup_hours = number_at(verge, "auto_backup_interval_hours", 24) as u64;
    view.auto_backup_on_change = bool_at(verge, "auto_backup_on_change", true);
    view.hover_navigator_delay = number_at(verge, "hover_jump_navigator_delay", 280) as u64;
    view.app_log_level = text_at(verge, "app_log_level", "info");
    view.app_log_max_size = number_at(verge, "app_log_max_size", 128) as u64;
    view.app_log_max_count = number_at(verge, "app_log_max_count", 8) as u64;
    view.auto_lightweight = bool_at(verge, "enable_auto_light_weight_mode", false);
    view.lightweight_minutes = number_at(verge, "auto_light_weight_minutes", 10) as u64;
    if let Some(cards) = verge.get("home_cards").and_then(|v| v.as_mapping()) {
        let mut home = HomeCards::default();
        home.profile = bool_in(cards, "profile", true);
        home.proxy = bool_in(cards, "proxy", true);
        home.network = bool_in(cards, "network", true);
        home.mode = bool_in(cards, "mode", true);
        home.traffic = bool_in(cards, "traffic", true);
        home.clashinfo = bool_in(cards, "clashinfo", true);
        home.systeminfo = bool_in(cards, "systeminfo", true);
        home.test = bool_in(cards, "test", true);
        home.ip = bool_in(cards, "ip", true);
        view.home_cards = home;
    }
    let live = if runtime.get("mixed-port").is_some() { runtime } else { clash };
    view.mixed_port = number_at(verge, "verge_mixed_port", number_at(live, "mixed-port", 7897) as i64) as u16;
    if view.mixed_port == 0 {
        view.mixed_port = number_at(live, "mixed-port", 7897) as u16;
    }
    view.allow_lan = bool_at(live, "allow-lan", false);
    view.ipv6 = bool_at(live, "ipv6", false);
    view.unified_delay = bool_at(live, "unified-delay", false);
    view.log_level = text_at(live, "log-level", "info");
    view.mode = text_at(live, "mode", "rule");
    let tun_doc = clash.get("tun").or_else(|| live.get("tun"));
    if let Some(tun) = tun_doc {
        if verge.get("enable_tun_mode").is_none()
            && let Some(enable) = tun.get("enable").and_then(|v| v.as_bool())
        {
            view.tun = enable;
        }
        view.tun_detail.stack = text_at(tun, "stack", "gvisor");
        view.tun_detail.device = text_at(tun, "device", "");
        view.tun_detail.auto_route = bool_at(tun, "auto-route", true);
        view.tun_detail.auto_redirect = bool_at(tun, "auto-redirect", false);
        view.tun_detail.auto_detect = bool_at(tun, "auto-detect-interface", true);
        view.tun_detail.strict_route = bool_at(tun, "strict-route", false);
        view.tun_detail.mtu = number_at(tun, "mtu", 9000) as u64;
        let hijack = join_list(tun, "dns-hijack");
        view.tun_detail.dns_hijack = if hijack.is_empty() { "any:53".into() } else { hijack };
        view.tun_detail.dns_mode = text_at(tun, "dns-mode", "");
        view.tun_detail.route_exclude = join_list(tun, "route-exclude-address");
    }
    view.socks_enabled = bool_at(verge, "verge_socks_enabled", false);
    view.socks_port = number_at(verge, "verge_socks_port", number_at(live, "socks-port", 7898)) as u16;
    view.http_enabled = bool_at(verge, "verge_http_enabled", false);
    view.http_port = number_at(verge, "verge_port", number_at(live, "port", 7899)) as u16;
    view.redir_enabled = bool_at(verge, "verge_redir_enabled", false);
    view.redir_port = number_at(verge, "verge_redir_port", number_at(live, "redir-port", 7895)) as u16;
    view.tproxy_enabled = bool_at(verge, "verge_tproxy_enabled", false);
    view.tproxy_port = number_at(verge, "verge_tproxy_port", number_at(live, "tproxy-port", 7896)) as u16;
    let controller_doc = if text_of(clash.get("external-controller")).is_empty() { live } else { clash };
    view.controller = text_at(controller_doc, "external-controller", "127.0.0.1:9097");
    let secret = text_of(clash.get("secret"));
    view.secret = if secret.is_empty() { text_of(live.get("secret")) } else { secret };
    let cors_doc = if clash.get("external-controller-cors").is_some() { clash } else { live };
    if let Some(cors) = cors_doc.get("external-controller-cors") {
        view.cors_set = true;
        view.cors_private = bool_at(cors, "allow-private-network", true);
        view.cors_origins = string_list(cors, "allow-origins");
    }
    if verge.get("test_list").is_some() {
        view.test_list_set = true;
        view.test_list = test_sites_of(verge);
    }
    view.menu_order = string_list(verge, "menu_order");
    view.tray_groups_mode = text_at(verge, "tray_proxy_groups_display_mode", "default");
    view.tray_inline_outbound = bool_at(verge, "tray_inline_outbound_modes", false);
    view.common_tray_icon = bool_at(verge, "common_tray_icon", false);
    view.sysproxy_tray_icon = bool_at(verge, "sysproxy_tray_icon", false);
    view.tun_tray_icon = bool_at(verge, "tun_tray_icon", false);
    view.proxy_tools_left = text_at(verge, "proxy_group_tools_position", "right") == "left";
    if let Some(rows) = verge.get("profile_dns_settings").and_then(Value::as_mapping) {
        for (key, value) in rows {
            let uid = text_of(Some(key));
            if uid.is_empty() {
                continue;
            }
            view.profile_dns.insert(uid, ProfileDnsSetting {
                enabled: bool_at(value, "enabled", false),
                confirmation: text_at(value, "confirmation", ""),
            });
        }
    }
    if let Some(theme) = verge.get("theme_setting") {
        view.theme.primary_color = text_of(theme.get("primary_color"));
        view.theme.secondary_color = text_of(theme.get("secondary_color"));
        view.theme.primary_text = text_of(theme.get("primary_text"));
        view.theme.secondary_text = text_of(theme.get("secondary_text"));
        view.theme.info_color = text_of(theme.get("info_color"));
        view.theme.warning_color = text_of(theme.get("warning_color"));
        view.theme.error_color = text_of(theme.get("error_color"));
        view.theme.success_color = text_of(theme.get("success_color"));
        view.theme.font_family = text_of(theme.get("font_family"));
        view.theme.css_injection = text_of(theme.get("css_injection"));
    }
    view.dns_text = yaml_of(live.get("dns").filter(|value| !value.is_null()));
    view.tunnels = tunnels_of(live);
    view
}

fn profiles_of(doc: &Value) -> Vec<ProfileCard> {
    let current = text_of(doc.get("current"));
    let Some(items) = doc.get("items").and_then(|v| v.as_sequence()) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            let uid = text_of(item.get("uid"));
            if uid.is_empty() {
                return None;
            }
            let empty = Value::Null;
            let extra = item.get("extra").unwrap_or(&empty);
            Some(ProfileCard {
                uid: uid.clone(),
                kind: text_at(item, "type", "local"),
                name: {
                    let name = display_name(&text_at(item, "name", ""));
                    if name.is_empty() { uid.clone() } else { name }
                },
                desc: text_at(item, "desc", ""),
                file: text_at(item, "file", ""),
                url: text_at(item, "url", ""),
                home: text_at(item, "home", ""),
                updated: item.get("updated").and_then(|v| v.as_i64()),
                upload: number_at(extra, "upload", 0) as u64,
                download: number_at(extra, "download", 0) as u64,
                total: number_at(extra, "total", 0) as u64,
                expire: number_at(extra, "expire", 0) as u64,
                current: uid == current,
                option: option_of(item.get("option")),
                selected: selected_of(item),
                latency_urls: string_map(item.get("latency_test_urls")),
            })
        })
        .collect()
}

fn proxy_sequence(root: &mut Mapping) -> Option<&mut Vec<Value>> {
    root.get_mut(Value::String("proxies".into()))?.as_sequence_mut()
}

fn clear_dialers(seq: &mut [Value]) {
    for item in seq.iter_mut() {
        if let Some(map) = item.as_mapping_mut() {
            map.remove(Value::String("dialer-proxy".into()));
        }
    }
}

fn strip_legacy_chain(root: &mut Mapping) {
    if let Some(seq) = proxy_sequence(root) {
        seq.retain(|item| text_of(item.get("name")) != "链式代理");
    }
    if let Some(groups) = root.get_mut(Value::String("proxy-groups".into())).and_then(|value| value.as_sequence_mut()) {
        for group in groups.iter_mut() {
            if let Some(list) = group.get_mut("proxies").and_then(|value| value.as_sequence_mut()) {
                list.retain(|item| item.as_str() != Some("链式代理"));
            }
        }
    }
}

fn link_dialers(seq: &mut [Value], nodes: &[String]) -> Result<()> {
    clear_dialers(seq);
    if !seq.iter().any(|item| text_of(item.get("name")) == nodes[0].as_str()) {
        anyhow::bail!("链式代理找不到节点 {}", nodes[0]);
    }
    for index in 1..nodes.len() {
        let name = &nodes[index];
        let dialer = nodes[index - 1].clone();
        let Some(proxy) = seq.iter_mut().find(|item| text_of(item.get("name")) == name.as_str()).and_then(|item| item.as_mapping_mut()) else {
            anyhow::bail!("链式代理找不到节点 {name}");
        };
        proxy.insert(Value::String("dialer-proxy".into()), Value::String(dialer));
    }
    Ok(())
}

fn load_chain(home: &Path) -> Vec<String> {
    let saved = chain_of(&read_yaml(&home.join("chain.json.yaml")));
    if saved.len() >= 2 {
        return saved;
    }
    chain_from_runtime(&read_yaml(&home.join("clash-verge.yaml")))
}

fn chain_of(doc: &Value) -> Vec<String> {
    doc.get("nodes")
        .and_then(|v| v.as_sequence())
        .map(|seq| seq.iter().filter_map(|item| item.as_str().map(|s| s.to_string())).collect())
        .unwrap_or_default()
}

fn chain_from_runtime(doc: &Value) -> Vec<String> {
    let Some(seq) = doc.get("proxies").and_then(|value| value.as_sequence()) else {
        return Vec::new();
    };
    let mut dialer_of = HashMap::<String, String>::new();
    for item in seq {
        let name = text_of(item.get("name"));
        let dialer = item.get("dialer-proxy").and_then(|value| value.as_str()).unwrap_or("").trim();
        if !name.is_empty() && !dialer.is_empty() {
            dialer_of.insert(name, dialer.to_string());
        }
    }
    if dialer_of.is_empty() {
        return Vec::new();
    }
    let exits = dialer_of.keys().filter(|name| !dialer_of.values().any(|dialer| dialer == *name)).cloned().collect::<Vec<_>>();
    let Some(exit) = exits.first() else {
        return Vec::new();
    };
    if exits.len() != 1 {
        return Vec::new();
    }
    let mut chain = Vec::new();
    let mut cursor = Some(exit.clone());
    while let Some(name) = cursor {
        if chain.iter().any(|item| item == &name) {
            break;
        }
        cursor = dialer_of.get(&name).cloned();
        chain.push(name);
        if chain.len() > 64 {
            break;
        }
    }
    chain.reverse();
    if chain.len() >= 2 { chain } else { Vec::new() }
}

fn list_backups(root: &Path) -> Vec<String> {
    let mut names = fs::read_dir(root)
        .ok()
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.ok())
        .filter(|entry| {
            let path = entry.path();
            path.is_dir() || path.extension().and_then(|ext| ext.to_str()).is_some_and(|ext| ext.eq_ignore_ascii_case("zip"))
        })
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect::<Vec<_>>();
    names.sort();
    names.reverse();
    names
}

fn backup_name(name: &str) -> Result<String> {
    let name = name.trim();
    if name.is_empty() || name.contains("..") || name.contains('/') || name.contains('\\') {
        anyhow::bail!("备份文件名不正确");
    }
    Ok(name.to_string())
}

fn reserve_auto_backup() -> bool {
    static LAST: AtomicU64 = AtomicU64::new(0);
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|time| time.as_secs()).unwrap_or(0);
    let prev = LAST.load(Ordering::Relaxed);
    if prev != 0 && now.saturating_sub(prev) < 60 {
        return false;
    }
    LAST.store(now, Ordering::Relaxed);
    true
}

fn profile_file(doc: &Value, uid: &str) -> Option<String> {
    doc.get("items")
        .and_then(|v| v.as_sequence())
        .and_then(|seq| {
            seq.iter().find_map(|item| {
                if text_of(item.get("uid")) == uid {
                    let file = text_of(item.get("file"));
                    if file.is_empty() { None } else { Some(file) }
                } else {
                    None
                }
            })
        })
}

fn guess_name(body: &str) -> Option<String> {
    for line in body.lines().take(20) {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("# ") {
            if !rest.is_empty() && rest.len() < 40 {
                return Some(rest.to_string());
            }
        }
    }
    None
}

fn host_of(url: &str) -> Option<String> {
    let rest = url.split("://").nth(1)?;
    let host = rest.split('/').next().unwrap_or(rest);
    if host.is_empty() { None } else { Some(host.to_string()) }
}

fn new_uid() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let tick = SystemTime::now().duration_since(UNIX_EPOCH).map(|time| time.as_nanos()).unwrap_or(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    format!("g{tick}{n}")
}

fn now_secs() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

fn text_of(value: Option<&Value>) -> String {
    match value {
        Some(value) => value.as_str().map(|s| s.to_string()).or_else(|| value.as_i64().map(|n| n.to_string())).unwrap_or_default(),
        None => String::new(),
    }
}

fn display_name(raw: &str) -> String {
    let mut text = raw.trim();
    if let Some(rest) = text.strip_prefix("\\\"") {
        text = rest;
    } else if let Some(rest) = text.strip_prefix('"') {
        text = rest;
    }
    if let Some(rest) = text.strip_suffix("\\\"") {
        text = rest;
    } else if let Some(rest) = text.strip_suffix('\\') {
        text = rest;
    } else if let Some(rest) = text.strip_suffix('"') {
        text = rest;
    }
    text.trim().to_string()
}

fn text_at(doc: &Value, key: &str, default: &str) -> String {
    let text = text_of(doc.get(key));
    if text.is_empty() { default.to_string() } else { text }
}

fn bool_at(doc: &Value, key: &str, default: bool) -> bool {
    doc.get(key).and_then(|v| v.as_bool()).unwrap_or(default)
}

fn bool_in(map: &Mapping, key: &str, default: bool) -> bool {
    map.get(&Value::String(key.into())).and_then(|v| v.as_bool()).unwrap_or(default)
}

fn number_at(doc: &Value, key: &str, default: i64) -> i64 {
    doc.get(key).and_then(|v| v.as_i64().or_else(|| v.as_u64().map(|n| n as i64))).unwrap_or(default)
}

fn string_map(value: Option<&Value>) -> std::collections::HashMap<String, String> {
    value.and_then(Value::as_mapping).map(|map| {
        map.iter().filter_map(|(key, item)| {
            let name = text_of(Some(key));
            if name.is_empty() { None } else { Some((name, text_of(Some(item)))) }
        }).collect()
    }).unwrap_or_default()
}

fn string_list(doc: &Value, key: &str) -> Vec<String> {
    doc.get(key)
        .and_then(|value| value.as_sequence())
        .map(|seq| seq.iter().filter_map(|item| item.as_str().map(|text| text.to_string())).collect())
        .unwrap_or_default()
}

fn loopback_controller(raw: &str) -> String {
    let port = raw.trim().rsplit_once(':').map(|(_, port)| port).unwrap_or("9097");
    let port = if port.chars().all(|ch| ch.is_ascii_digit()) && !port.is_empty() { port } else { "9097" };
    format!("127.0.0.1:{port}")
}

fn apply_optional_port(root: &mut Mapping, key: &str, enabled: bool, port: u16, allowed: bool) {
    let yaml_key = Value::String(key.into());
    if allowed && enabled && port > 0 {
        root.insert(yaml_key, Value::from(i64::from(port)));
    } else {
        root.remove(yaml_key);
    }
}

fn cors_value(private_network: bool, origins: &[String]) -> Value {
    let mut map = Mapping::new();
    map.insert(Value::String("allow-private-network".into()), Value::Bool(private_network));
    let origins = origins
        .iter()
        .map(|item| item.trim())
        .filter(|item| !item.is_empty())
        .map(|item| Value::String(item.into()))
        .collect();
    map.insert(Value::String("allow-origins".into()), Value::Sequence(origins));
    Value::Mapping(map)
}

fn test_sites_of(doc: &Value) -> Vec<TestSite> {
    doc.get("test_list")
        .and_then(|value| value.as_sequence())
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    let name = text_at(item, "name", "");
                    let url = text_at(item, "url", "");
                    if name.is_empty() || url.is_empty() {
                        return None;
                    }
                    let uid = text_at(item, "uid", "");
                    let uid = if uid.is_empty() { name.clone() } else { uid };
                    let icon = text_at(item, "icon", "");
                    Some(TestSite { uid, name, url, icon })
                })
                .collect()
        })
        .unwrap_or_default()
}

fn yaml_of(value: Option<&Value>) -> String {
    value.and_then(|value| serde_yaml_ng::to_string(value).ok()).unwrap_or_default()
}

fn tunnels_of(doc: &Value) -> Vec<TunnelRow> {
    doc.get("tunnels")
        .and_then(|value| value.as_sequence())
        .map(|seq| {
            seq.iter()
                .filter_map(|item| {
                    let address = text_at(item, "address", "");
                    let target = text_at(item, "target", "");
                    if address.is_empty() && target.is_empty() {
                        return None;
                    }
                    let network = item
                        .get("network")
                        .and_then(|value| value.as_sequence())
                        .map(|nets| nets.iter().filter_map(|item| item.as_str()).collect::<Vec<_>>().join("+"))
                        .filter(|text| !text.is_empty())
                        .unwrap_or_else(|| text_at(item, "network", "tcp"));
                    Some(TunnelRow {
                        network,
                        address,
                        target,
                        proxy: text_at(item, "proxy", ""),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

impl Store {
    pub fn patch_verge_lines(&self, key: &str, lines: &[String]) -> Result<()> {
        let _guard = STORE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let path = self.home.join("verge.yaml");
        let mut doc = read_yaml_strict(&path)?;
        let root = doc.as_mapping_mut().context("配置格式不正确")?;
        root.insert(Value::String(key.into()), Value::Sequence(lines.iter().cloned().map(Value::String).collect()));
        write_yaml(&path, &doc)
    }

    pub fn save_dns(&self, text: &str) -> Result<()> {
        let parsed = serde_yaml_ng::from_str::<Value>(text).context("DNS 配置无法解析")?;
        if parsed.as_mapping().is_none() {
            anyhow::bail!("DNS 配置无法解析");
        }
        atomic_write(&self.home.join("dns_config.yaml"), text.as_bytes()).context("DNS 配置无法保存")
    }

    pub fn save_profile_dns(&self, uid: &str, enabled: bool, confirmation: Option<String>) -> Result<()> {
        let _guard = STORE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let path = self.home.join("verge.yaml");
        let mut doc = read_yaml_strict(&path)?;
        let root = doc.as_mapping_mut().context("配置格式不正确")?;
        let rows = root.entry(Value::String("profile_dns_settings".into())).or_insert_with(|| Value::Mapping(Mapping::new()));
        if rows.as_mapping().is_none() {
            *rows = Value::Mapping(Mapping::new());
        }
        let mut row = Mapping::new();
        row.insert(Value::String("enabled".into()), Value::Bool(enabled));
        if let Some(confirmation) = confirmation.filter(|value| !value.is_empty()) {
            row.insert(Value::String("confirmation".into()), Value::String(confirmation));
        }
        rows.as_mapping_mut().context("DNS 覆写格式不正确")?.insert(Value::String(uid.into()), Value::Mapping(row));
        write_yaml(&path, &doc)
    }

    pub fn save_latency_url(&self, group: &str, url: &str) -> Result<()> {
        let uid = self.current_uid().context("没有正在使用的订阅")?;
        self.with_item(&uid, |map| {
            let urls = map.entry(Value::String("latency_test_urls".into())).or_insert_with(|| Value::Mapping(Mapping::new()));
            if urls.as_mapping().is_none() {
                *urls = Value::Mapping(Mapping::new());
            }
            let urls = urls.as_mapping_mut().context("延迟测试链接格式不正确")?;
            let key = Value::String(group.into());
            if url.trim().is_empty() {
                urls.remove(&key);
            } else {
                urls.insert(key, Value::String(url.trim().into()));
            }
            Ok(())
        })
    }

    pub fn group_latency_url(&self, group: &str) -> String {
        let state = self.load();
        state.profiles.iter().find(|card| card.current).and_then(|card| card.latency_urls.get(group).cloned()).filter(|url| !url.trim().is_empty()).unwrap_or(state.verge.latency_url)
    }

    pub fn current_uid(&self) -> Option<String> {
        self.load().profiles.into_iter().find(|card| card.current).map(|card| card.uid)
    }

    pub fn dns_source_for(&self, uid: &str) -> Option<String> {
        let text = self.read_profile_text(uid).ok()?;
        let doc = serde_yaml_ng::from_str::<Value>(&text).ok()?;
        dns_override_source(uid, doc.as_mapping()?)
    }

    pub fn touch_last_check(&self) {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|time| time.as_millis()).unwrap_or(0);
        let _ = atomic_write(&self.home.join("last-check-update.txt"), now.to_string().as_bytes());
    }

    pub fn last_check_text(&self) -> String {
        let Ok(text) = fs::read_to_string(self.home.join("last-check-update.txt")) else { return "-".into() };
        let Ok(ms) = text.trim().parse::<i64>() else { return "-".into() };
        chrono::DateTime::from_timestamp_millis(ms).map(|time| time.format("%Y-%m-%d %H:%M").to_string()).unwrap_or_else(|| "-".into())
    }

    pub fn take_dns_notice(&self) -> Option<String> {
        self.dns_notice.lock().ok().and_then(|mut notice| notice.take())
    }

    fn sync_dns_override(&self, uid: &str, verge: &VergeView, source: Option<&str>) -> bool {
        let (requested, confirmation) = verge.dns_request(uid);
        let confirmed = if confirmation.is_empty() { None } else { Some(confirmation.as_str()) };
        let apply = requested && (source.is_none() || source == confirmed);
        let clear = confirmed.is_some() && source != confirmed;
        let next_confirm = if clear { String::new() } else { confirmation };
        let changed = match verge.profile_dns.get(uid) {
            Some(row) => row.enabled != apply || row.confirmation != next_confirm,
            None => true,
        };
        if changed {
            let confirm = if next_confirm.is_empty() { None } else { Some(next_confirm) };
            let _ = self.save_profile_dns(uid, apply, confirm);
        }
        if requested && !apply {
            if let Ok(mut notice) = self.dns_notice.lock() {
                *notice = Some("检测到当前订阅包含自定义 DNS 配置，已自动关闭 DNS 覆写。".into());
            }
        }
        apply
    }

    pub fn save_tunnels(&self, rows: &[TunnelRow]) -> Result<()> {
        let seq = Value::Sequence(
            rows.iter()
                .map(|row| {
                    let mut map = Mapping::new();
                    let networks: Vec<Value> = row
                        .network
                        .split('+')
                        .map(str::trim)
                        .filter(|item| !item.is_empty())
                        .map(|item| Value::String(item.into()))
                        .collect();
                    map.insert(Value::String("network".into()), Value::Sequence(networks));
                    map.insert(Value::String("address".into()), Value::String(row.address.clone()));
                    map.insert(Value::String("target".into()), Value::String(row.target.clone()));
                    if !row.proxy.is_empty() {
                        map.insert(Value::String("proxy".into()), Value::String(row.proxy.clone()));
                    }
                    Value::Mapping(map)
                })
                .collect(),
        );
        let _guard = STORE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        for name in ["config.yaml", "clash-verge.yaml"] {
            let path = self.home.join(name);
            if !path.exists() && name == "config.yaml" {
                continue;
            }
            let mut doc = read_yaml_strict(&path)?;
            let root = doc.as_mapping_mut().context("配置格式不正确")?;
            root.insert(Value::String("tunnels".into()), seq.clone());
            write_yaml(&path, &doc)?;
        }
        Ok(())
    }
}

fn option_of(value: Option<&Value>) -> ProfileOption {
    let Some(value) = value else { return ProfileOption::default(); };
    ProfileOption {
        user_agent: text_at(value, "user_agent", ""),
        with_proxy: bool_at(value, "with_proxy", false),
        self_proxy: bool_at(value, "self_proxy", false),
        update_interval: number_at(value, "update_interval", 0) as u64,
        timeout_seconds: number_at(value, "timeout_seconds", 0) as u64,
        invalid_certs: bool_at(value, "danger_accept_invalid_certs", false),
        allow_auto: value.get("allow_auto_update").and_then(Value::as_bool).unwrap_or(true),
        merge: text_at(value, "merge", ""),
        script: text_at(value, "script", ""),
        rules: text_at(value, "rules", ""),
        proxies: text_at(value, "proxies", ""),
        groups: text_at(value, "groups", ""),
    }
}

fn selected_of(item: &Value) -> Vec<(String, String)> {
    item.get("selected")
        .and_then(Value::as_sequence)
        .map(|seq| {
            seq.iter()
                .filter_map(|row| {
                    let name = text_at(row, "name", "");
                    let now = text_at(row, "now", "");
                    if name.is_empty() || now.is_empty() { None } else { Some((name, now)) }
                })
                .collect()
        })
        .unwrap_or_default()
}

fn put_text_option(map: &mut Mapping, key: &str, value: &str) {
    let key = Value::String(key.into());
    if value.is_empty() {
        map.remove(&key);
    } else {
        map.insert(key, Value::String(value.to_string()));
    }
}

fn put_number_option(map: &mut Mapping, key: &str, value: u64) {
    let key = Value::String(key.into());
    if value == 0 {
        map.remove(&key);
    } else {
        map.insert(key, Value::from(value as i64));
    }
}

fn chain_name(kind: &str) -> &'static str {
    match kind {
        "script" => "扩展脚本",
        "rules" => "规则扩展",
        "proxies" => "节点扩展",
        "groups" => "代理组扩展",
        _ => "扩展覆写配置",
    }
}

fn tunnel_values(rows: &[TunnelRow]) -> Value {
    Value::Sequence(rows.iter().map(|row| {
        let mut map = Mapping::new();
        let networks = row.network.split('+').map(str::trim).filter(|item| !item.is_empty()).map(|item| Value::String(item.into())).collect();
        map.insert(Value::String("network".into()), Value::Sequence(networks));
        map.insert(Value::String("address".into()), Value::String(row.address.clone()));
        map.insert(Value::String("target".into()), Value::String(row.target.clone()));
        if !row.proxy.is_empty() {
            map.insert(Value::String("proxy".into()), Value::String(row.proxy.clone()));
        }
        Value::Mapping(map)
    }).collect())
}

const MERGE_GLOBAL: &str = "# Profile Enhancement Merge Template for Clash Verge\n\nprofile:\n  store-selected: true\n";
const MERGE_EMPTY: &str = "# Profile Enhancement Merge Template for Clash Verge\n";
const SCRIPT_TEMPLATE: &str = "// Define main function (script entry)\n\nfunction main(config, profileName) {\n  return config;\n}\n";
const RULES_TEMPLATE: &str = "# Profile Enhancement Rules Template for Clash Verge\n\nprepend: []\n\nappend: []\n\ndelete: []\n";
const PROXIES_TEMPLATE: &str = "# Profile Enhancement Proxies Template for Clash Verge\n\nprepend: []\n\nappend: []\n\ndelete: []\n";
const GROUPS_TEMPLATE: &str = "# Profile Enhancement Groups Template for Clash Verge\n\nprepend: []\n\nappend: []\n\ndelete: []\n";

fn write_tun(map: &mut Mapping, enabled: bool, detail: &TunView, explicit_save: bool) {
    map.insert(Value::String("enable".into()), Value::Bool(enabled));
    map.insert(
        Value::String("stack".into()),
        Value::String(if detail.stack.trim().is_empty() { "gvisor".into() } else { detail.stack.trim().to_string() }),
    );
    let device = detail.device.trim();
    if !device.is_empty() {
        map.insert(Value::String("device".into()), Value::String(device.to_string()));
    } else if explicit_save {
        map.remove(&Value::String("device".into()));
    }
    map.insert(Value::String("auto-route".into()), Value::Bool(detail.auto_route));
    if cfg!(target_os = "linux") {
        map.insert(Value::String("auto-redirect".into()), Value::Bool(detail.auto_route && detail.auto_redirect));
    } else {
        map.remove(&Value::String("auto-redirect".into()));
    }
    map.insert(Value::String("auto-detect-interface".into()), Value::Bool(detail.auto_detect));
    map.insert(Value::String("strict-route".into()), Value::Bool(detail.strict_route));
    if explicit_save || (detail.mtu >= 576 && detail.mtu != 9000) || map.contains_key(&Value::String("mtu".into())) {
        map.insert(Value::String("mtu".into()), Value::from(detail.mtu.max(576) as i64));
    }
    let hijack = match split_values(&detail.dns_hijack) {
        Value::Sequence(items) if !items.is_empty() => Value::Sequence(items),
        _ => Value::Sequence(vec![Value::String("any:53".into())]),
    };
    map.insert(Value::String("dns-hijack".into()), hijack);
    if detail.dns_mode.trim().is_empty() {
        if explicit_save {
            map.remove(&Value::String("dns-mode".into()));
        }
    } else {
        map.insert(Value::String("dns-mode".into()), Value::String(detail.dns_mode.trim().to_string()));
    }
    match split_values(&detail.route_exclude) {
        Value::Sequence(items) if !items.is_empty() => {
            map.insert(Value::String("route-exclude-address".into()), Value::Sequence(items));
        }
        _ if explicit_save => {
            map.remove(&Value::String("route-exclude-address".into()));
        }
        _ => {}
    }
}

fn tune_dns_for_tun(root: &mut Mapping, ipv6: bool) {
    let mut dns = root.get(Value::String("dns".into())).and_then(Value::as_mapping).cloned().unwrap_or_default();
    let mode = dns.get(Value::String("enhanced-mode".into())).and_then(Value::as_str).unwrap_or("fake-ip");
    let stated = dns.contains_key(&Value::String("enhanced-mode".into()));
    if mode == "fake-ip" || !stated {
        dns.insert(Value::String("enable".into()), Value::Bool(true));
        dns.insert(Value::String("ipv6".into()), Value::Bool(ipv6));
        if !stated {
            dns.insert(Value::String("enhanced-mode".into()), Value::String("fake-ip".into()));
        }
        if !dns.contains_key(&Value::String("fake-ip-range".into())) {
            dns.insert(Value::String("fake-ip-range".into()), Value::String("198.18.0.1/16".into()));
        }
        if ipv6 && !dns.contains_key(&Value::String("fake-ip-range6".into())) {
            dns.insert(Value::String("fake-ip-range6".into()), Value::String("2001:2::0/64".into()));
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

fn dns_lock(text: &str) -> Option<crate::enhance::DnsLock> {
    let parsed = serde_yaml_ng::from_str::<Value>(text).ok()?;
    let doc = parsed.as_mapping()?.clone();
    let hosts = match doc.get(Value::String("hosts".into())) {
        Some(Value::Mapping(hosts)) if !hosts.is_empty() => Some(Value::Mapping(hosts.clone())),
        _ => None,
    };
    let mut dns = match doc.get(Value::String("dns".into())) {
        Some(Value::Mapping(dns)) => dns.clone(),
        Some(_) => return None,
        None => doc,
    };
    dns.remove(&Value::String("hosts".into()));
    dns.retain(|_, value| dns_value_set(value));
    if dns.is_empty() && hosts.is_none() {
        return None;
    }
    Some(crate::enhance::DnsLock { dns, hosts })
}

fn log_pairs(value: &Value) -> Vec<(String, String)> {
    value
        .as_sequence()
        .map(|rows| {
            rows.iter()
                .filter_map(|row| {
                    let pair = row.as_sequence()?;
                    Some((text_of(pair.first()), text_of(pair.get(1))))
                })
                .collect()
        })
        .unwrap_or_default()
}

fn split_values(text: &str) -> Value {
    Value::Sequence(text.split([',', '\n', ';']).map(str::trim).filter(|item| !item.is_empty()).map(|item| Value::String(item.into())).collect())
}

fn join_list(doc: &Value, key: &str) -> String {
    doc.get(key)
        .and_then(Value::as_sequence)
        .map(|seq| seq.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(","))
        .unwrap_or_default()
}

const DNS_PROVIDER_FIELDS: [&str; 3] = ["proxy-server-nameserver", "proxy-server-nameserver-policy", "nameserver-policy"];

fn dns_override_source(uid: &str, config: &Mapping) -> Option<String> {
    let dns = config.get(Value::String("dns".into()))?.as_mapping()?;
    let mut fields = Mapping::new();
    for key in DNS_PROVIDER_FIELDS {
        let Some(value) = dns.get(Value::String(key.into())) else { continue };
        if dns_value_set(value) {
            fields.insert(Value::String(key.into()), value.clone());
        }
    }
    if fields.is_empty() {
        return None;
    }
    let mut canonical = serde_json::to_value(&fields).ok()?;
    canonical.sort_all_objects();
    let bytes = serde_json::to_vec(&canonical).ok()?;
    let mut digest = sha2::Sha256::new();
    digest.update(uid.as_bytes());
    digest.update([0]);
    digest.update(bytes);
    Some(digest.finalize().iter().map(|byte| format!("{byte:02x}")).collect())
}

fn dns_value_set(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(on) => *on,
        Value::String(text) => !text.trim().is_empty(),
        Value::Sequence(items) => !items.is_empty(),
        Value::Mapping(map) => !map.is_empty(),
        _ => true,
    }
}

fn merge_dns_config(root: &mut Mapping, text: &str) {
    let Ok(parsed) = serde_yaml_ng::from_str::<Value>(text) else { return };
    let Some(doc) = parsed.as_mapping() else { return };
    if let Some(Value::Mapping(hosts)) = doc.get(Value::String("hosts".into())) {
        if !hosts.is_empty() {
            root.insert(Value::String("hosts".into()), Value::Mapping(hosts.clone()));
        }
    }
    let override_dns = match doc.get(Value::String("dns".into())) {
        Some(Value::Mapping(dns)) => Some(dns.clone()),
        Some(_) => None,
        None => Some(doc.clone()),
    };
    let Some(mut override_dns) = override_dns else { return };
    override_dns.retain(|_, value| dns_value_set(value));
    if override_dns.is_empty() {
        return;
    }
    let mut dns = root.get(Value::String("dns".into())).and_then(Value::as_mapping).cloned().unwrap_or_default();
    dns.extend(override_dns);
    let ipv6 = dns.get(Value::String("ipv6".into())).and_then(Value::as_bool).unwrap_or(false);
    let fake_ip = dns.get(Value::String("enhanced-mode".into())).and_then(Value::as_str).map(|mode| mode == "fake-ip").unwrap_or(true);
    let range_missing = dns.get(Value::String("fake-ip-range6".into())).and_then(Value::as_str).map(|text| text.trim().is_empty()).unwrap_or(true);
    if ipv6 && fake_ip && range_missing {
        dns.insert(Value::String("fake-ip-range6".into()), Value::String("2001:2::0/64".into()));
    }
    root.insert(Value::String("dns".into()), Value::Mapping(dns));
}

pub fn default_dns_document() -> String {
    r#"dns:
  enable: true
  ipv6: true
  listen: ":53"
  enhanced-mode: fake-ip
  fake-ip-range: 198.18.0.1/16
  fake-ip-range6: fdfe:dcba:9876::1/64
  fake-ip-filter-mode: blacklist
  prefer-h3: false
  respect-rules: false
  use-hosts: false
  use-system-hosts: false
  fake-ip-filter:
    - "*.lan"
    - "*.local"
    - "*.arpa"
    - time.*.com
    - ntp.*.com
    - +.market.xiaomi.com
    - localhost.ptlogin2.qq.com
    - "*.msftncsi.com"
    - www.msftconnecttest.com
  default-nameserver:
    - system
    - 223.6.6.6
    - 8.8.8.8
    - 2400:3200::1
    - 2001:4860:4860::8888
  nameserver:
    - 8.8.8.8
    - https://doh.pub/dns-query
    - https://dns.alidns.com/dns-query
  fallback: []
  nameserver-policy: {}
  proxy-server-nameserver: []
  direct-nameserver: []
  direct-nameserver-follow-policy: false
  fallback-filter:
    geoip: true
    geoip-code: CN
    ipcidr:
      - 240.0.0.0/4
      - 0.0.0.0/32
    domain:
      - +.google.com
      - +.facebook.com
      - +.youtube.com
hosts: {}
"#.to_string()
}

pub fn save_connection_columns(order: &str, hidden: &str) {
    let _ = atomic_write(&app_home().join("connection-columns.txt"), format!("{order}\n{hidden}\n").as_bytes());
}

pub fn load_connection_columns() -> Option<(String, String)> {
    let text = std::fs::read_to_string(app_home().join("connection-columns.txt")).ok()?;
    let mut lines = text.lines();
    Some((lines.next().unwrap_or("").to_string(), lines.next().unwrap_or("").to_string()))
}

pub fn load_proxy_heads(profile: &str) -> HashMap<String, ProxyHeadState> {
    if profile.is_empty() {
        return HashMap::new();
    }
    let text = fs::read_to_string(app_home().join("proxy-head.json")).unwrap_or_default();
    let all: HashMap<String, HashMap<String, ProxyHeadState>> = serde_json::from_str(&text).unwrap_or_default();
    all.get(profile).cloned().unwrap_or_default()
}

pub fn save_proxy_head(profile: &str, group: &str, state: &ProxyHeadState) {
    if profile.is_empty() || group.is_empty() {
        return;
    }
    let _guard = STORE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let path = app_home().join("proxy-head.json");
    let mut all: HashMap<String, HashMap<String, ProxyHeadState>> = match fs::read_to_string(&path) {
        Ok(text) if text.trim().is_empty() => HashMap::new(),
        Ok(text) => match serde_json::from_str(&text) {
            Ok(parsed) => parsed,
            Err(_) => return,
        },
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => HashMap::new(),
        Err(_) => return,
    };
    all.entry(profile.to_string()).or_default().insert(group.to_string(), state.clone());
    if let Ok(body) = serde_json::to_string(&all) {
        let _ = atomic_write(&path, body.as_bytes());
    }
}

pub fn load_unlock_cache() -> Vec<UnlockRow> {
    let path = app_home().join("unlock-cache.json");
    let Ok(text) = fs::read_to_string(path) else {
        return Vec::new();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

pub fn save_unlock_cache(rows: &[UnlockRow]) {
    let path = app_home().join("unlock-cache.json");
    if let Ok(body) = serde_json::to_string_pretty(rows) {
        let _ = atomic_write(&path, body.as_bytes());
    }
}

fn matches_connection_rule(raw: &str, rule_type: &str, rule_value: &str) -> bool {
    let parts: Vec<&str> = raw.split(',').map(str::trim).collect();
    let has_no_resolve = matches!(rule_type, "IP-CIDR" | "IP-CIDR6")
        && parts.len() == 4
        && parts[3] == "no-resolve";
    if parts.len() != 3 && !has_no_resolve {
        return false;
    }
    if matches!(rule_type, "DOMAIN" | "DOMAIN-SUFFIX") {
        parts[0] == rule_type && parts[1].eq_ignore_ascii_case(rule_value)
    } else {
        parts[0] == rule_type && parts[1] == rule_value
    }
}

/// Finds an existing rule policy for `(rule_type, rule_value)` in the active profile's rules extension.
pub fn find_connection_rule_policy(rule_type: &str, rule_value: &str) -> Option<String> {
    let store = Store::new();
    let current = store.load().profiles.into_iter().find(|card| card.current)?;
    let rules_uid = current.option.rules;
    if rules_uid.is_empty() {
        return None;
    }
    let body = store.read_profile_text(&rules_uid).ok()?;
    let doc: Value = serde_yaml_ng::from_str(&body).ok()?;
    let map = doc.as_mapping()?;
    for key in ["prepend", "append"] {
        let Some(seq) = map.get(Value::String(key.into())).and_then(Value::as_sequence) else {
            continue;
        };
        for item in seq {
            let Some(raw) = item.as_str() else { continue };
            if matches_connection_rule(raw, rule_type, rule_value) {
                let parts: Vec<&str> = raw.split(',').map(str::trim).collect();
                if let Some(policy) = parts.get(2) {
                    return Some((*policy).to_string());
                }
            }
        }
    }
    None
}

impl Store {
    /// Inserts or updates a rule in the active profile's linked rules extension file.
    /// Returns `Ok(true)` if an existing rule was updated, `Ok(false)` if a new rule was prepended.
    pub fn upsert_connection_rule(&self, rule_type: &str, rule_value: &str, policy: &str) -> Result<bool> {
        let current = self.current_uid().context("没有正在使用的订阅")?;
        let rules_uid = self.ensure_link(&current, "rules")?;
        let body = self.read_profile_text(&rules_uid).unwrap_or_else(|_| RULES_TEMPLATE.to_string());
        let mut doc = serde_yaml_ng::from_str::<Value>(&body).unwrap_or_else(|_| Value::Mapping(Mapping::new()));
        if doc.as_mapping().is_none() {
            doc = Value::Mapping(Mapping::new());
        }
        let map = doc.as_mapping_mut().context("规则扩展格式不正确")?;
        let rule_line = format!("{rule_type},{rule_value},{policy}");
        let mut replaced = false;
        for key in ["prepend", "append"] {
            let k = Value::String(key.into());
            let Some(seq) = map.get_mut(&k).and_then(Value::as_sequence_mut) else {
                continue;
            };
            let mut next = Vec::with_capacity(seq.len());
            for item in seq.drain(..) {
                if let Some(raw) = item.as_str() {
                    if matches_connection_rule(raw, rule_type, rule_value) {
                        if !replaced {
                            replaced = true;
                            let suffix = if raw.split(',').count() == 4 { ",no-resolve" } else { "" };
                            next.push(Value::String(format!("{rule_line}{suffix}")));
                        }
                        continue;
                    }
                }
                next.push(item);
            }
            *seq = next;
        }
        if !replaced {
            let prepend_key = Value::String("prepend".into());
            let entry = map.entry(prepend_key).or_insert_with(|| Value::Sequence(Vec::new()));
            if entry.as_sequence().is_none() {
                *entry = Value::Sequence(Vec::new());
            }
            if let Some(seq) = entry.as_sequence_mut() {
                seq.insert(0, Value::String(rule_line));
            }
        }
        let serialized = serde_yaml_ng::to_string(&doc).context("序列化规则扩展失败")?;
        self.save_profile_file(&rules_uid, &serialized)?;
        Ok(replaced)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verge_tun_mode_is_authoritative_over_stale_runtime_yaml() {
        let verge: Value = serde_yaml_ng::from_str("enable_tun_mode: true\nenable_external_controller: false\n").unwrap();
        let clash: Value = serde_yaml_ng::from_str(
            "tun:\n  enable: true\n  stack: gvisor\n  auto-route: true\n  dns-hijack:\n  - any:53\n",
        )
        .unwrap();
        let runtime: Value = serde_yaml_ng::from_str(
            "mixed-port: 7897\ntun:\n  enable: false\n  dns-hijack: []\n",
        )
        .unwrap();

        let view = verge_view(&verge, &clash, &runtime);
        assert!(view.tun, "verge.yaml enable_tun_mode=true must not be overridden by stale runtime yaml");
        assert_eq!(view.tun_detail.device, "");
        assert_eq!(view.tun_detail.mtu, 9000);
        assert_eq!(view.tun_detail.dns_hijack, "any:53");
    }

    #[test]
    fn write_tun_guards_dns_hijack_and_preserves_unset_device() {
        let mut map = Mapping::new();
        let detail = TunView {
            dns_hijack: String::new(),
            device: String::new(),
            mtu: 9000,
            route_exclude: String::new(),
            ..TunView::default()
        };
        write_tun(&mut map, true, &detail, false);

        assert_eq!(map.get(Value::String("enable".into())).and_then(Value::as_bool), Some(true));
        assert!(map.get(Value::String("device".into())).is_none());
        assert!(map.get(Value::String("route-exclude-address".into())).is_none());
        assert_eq!(
            map.get(Value::String("dns-hijack".into()))
                .and_then(Value::as_sequence)
                .and_then(|s| s.first())
                .and_then(Value::as_str),
            Some("any:53")
        );
    }

    #[test]
    fn runtime_generation_keeps_tun_dns_and_strips_pipe() -> Result<()> {
        let root = std::env::temp_dir().join(format!("clash-verge-gpui-store-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("profiles"))?;
        fs::write(
            root.join("verge.yaml"),
            "enable_tun_mode: true\nenable_external_controller: false\nverge_mixed_port: 7897\n",
        )?;
        fs::write(
            root.join("config.yaml"),
            "mixed-port: 7897\nexternal-controller-pipe: \\\\.\\pipe\\stale\ntun:\n  enable: true\n  stack: gvisor\n  auto-route: true\n  auto-detect-interface: true\n  dns-hijack:\n  - any:53\n",
        )?;
        fs::write(
            root.join("profiles.yaml"),
            "current: p1\nitems:\n- uid: p1\n  type: local\n  name: test\n  file: p1.yaml\n",
        )?;
        fs::write(
            root.join("profiles/p1.yaml"),
            "proxies:\n- name: node1\n  type: socks5\n  server: 127.0.0.1\n  port: 1080\nproxy-groups:\n- name: PROXY\n  type: select\n  proxies:\n  - node1\nrules:\n- MATCH,PROXY\n",
        )?;

        let store = Store {
            home: root.clone(),
            dns_notice: std::sync::Mutex::new(None),
            enhance_notice: std::sync::Mutex::new(None),
        };
        let state = store.load();
        assert!(state.verge.tun);
        let runtime_path = store.write_runtime_from_profile("p1", &state.verge)?;
        let doc: Value = serde_yaml_ng::from_str(&fs::read_to_string(&runtime_path)?)?;

        assert_eq!(doc["tun"]["enable"].as_bool(), Some(true));
        assert!(doc["tun"].get("device").is_none());
        assert_eq!(doc["dns"]["enable"].as_bool(), Some(true));
        assert!(doc["dns"]["nameserver"].as_sequence().is_some_and(|s| !s.is_empty()));
        assert!(doc.get("external-controller-pipe").is_none());
        assert!(doc.get("tunnels").is_none());
        if cfg!(windows) {
            assert_eq!(doc["external-controller"].as_str(), Some(""));
        }

        let _ = fs::remove_dir_all(&root);
        Ok(())
    }
}
