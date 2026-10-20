use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context as _, Result, anyhow};
use serde_yaml_ng::{Mapping, Value};

use crate::model::*;

const DEFAULT_BYPASS: &str = "localhost;127.*;192.168.*;10.*;172.16.*;172.17.*;172.18.*;172.19.*;172.20.*;172.21.*;172.22.*;172.23.*;172.24.*;172.25.*;172.26.*;172.27.*;172.28.*;172.29.*;172.30.*;172.31.*;*.local;<local>";

pub struct Store {
    pub home: PathBuf,
}

pub struct DiskState {
    pub verge: VergeView,
    pub profiles: Vec<ProfileCard>,
    pub chain: Vec<String>,
    pub backups: Vec<String>,
}

impl Store {
    pub fn new() -> Self {
        Self { home: app_home() }
    }

    pub fn load(&self) -> DiskState {
        let _ = fs::create_dir_all(self.home.join("profiles"));
        let verge_doc = read_yaml(&self.home.join("verge.yaml"));
        let clash_doc = read_yaml(&self.home.join("config.yaml"));
        let runtime_doc = read_yaml(&self.home.join("clash-verge.yaml"));
        let mut verge = verge_view(&verge_doc, &clash_doc, &runtime_doc);
        verge.app_home = self.home.display().to_string();
        DiskState {
            verge,
            profiles: profiles_of(&read_yaml(&self.home.join("profiles.yaml"))),
            chain: chain_of(&read_yaml(&self.home.join("chain.json.yaml"))),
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
        let path = self.home.join("verge.yaml");
        let mut doc = read_yaml(&path);
        let root = doc.as_mapping_mut().context("配置格式不正确")?;
        let cards = root
            .entry(Value::String("home_cards".into()))
            .or_insert_with(|| Value::Mapping(Mapping::new()));
        let map = cards.as_mapping_mut().context("首页卡片配置不正确")?;
        map.insert(Value::String(key.into()), Value::Bool(on));
        write_yaml(&path, &doc)
    }

    pub fn set_tun(&self, on: bool) -> Result<()> {
        for name in ["config.yaml", "clash-verge.yaml"] {
            let path = self.home.join(name);
            if !path.exists() && name == "config.yaml" {
                continue;
            }
            let mut doc = read_yaml(&path);
            let root = match doc.as_mapping_mut() {
                Some(root) => root,
                None => continue,
            };
            let tun = root
                .entry(Value::String("tun".into()))
                .or_insert_with(|| Value::Mapping(Mapping::new()));
            if tun.as_mapping().is_none() {
                *tun = Value::Mapping(Mapping::new());
            }
            if let Some(map) = tun.as_mapping_mut() {
                map.insert(Value::String("enable".into()), Value::Bool(on));
                if on {
                    map.entry(Value::String("stack".into()))
                        .or_insert_with(|| Value::String("gvisor".into()));
                    map.entry(Value::String("auto-route".into()))
                        .or_insert_with(|| Value::Bool(true));
                    map.entry(Value::String("dns-hijack".into()))
                        .or_insert_with(|| Value::Sequence(vec![Value::String("any:53".into())]));
                }
            }
            write_yaml(&path, &doc)?;
        }
        Ok(())
    }

    pub fn import_local(&self, _source: &str, body: String, url: Option<String>, info: TrafficInfo) -> Result<String> {
        let uid = new_uid();
        let file = format!("{uid}.yaml");
        let _ = fs::create_dir_all(self.home.join("profiles"));
        fs::write(self.home.join("profiles").join(&file), &body).context("写入订阅文件失败")?;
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
        let path = self.home.join("profiles.yaml");
        let mut doc = read_yaml(&path);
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
        let path = self.home.join("profiles.yaml");
        let mut doc = read_yaml(&path);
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
        if let Some(file) = file {
            let target = self.home.join("profiles").join(file);
            let _ = fs::remove_file(target);
        }
        Ok(())
    }

    pub fn reorder(&self, uid: &str, up: bool) -> Result<()> {
        let path = self.home.join("profiles.yaml");
        let mut doc = read_yaml(&path);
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

    pub fn rename_profile(&self, uid: &str, name: &str) -> Result<()> {
        let path = self.home.join("profiles.yaml");
        let mut doc = read_yaml(&path);
        let root = doc.as_mapping_mut().context("订阅配置格式不正确")?;
        let seq = root
            .get_mut(&Value::String("items".into()))
            .and_then(|value| value.as_sequence_mut())
            .context("订阅列表为空")?;
        let item = seq
            .iter_mut()
            .find(|item| text_of(item.get("uid")) == uid)
            .context("找不到订阅")?;
        let map = item.as_mapping_mut().context("订阅格式不正确")?;
        map.insert(Value::String("name".into()), Value::String(name.trim().to_string()));
        write_yaml(&path, &doc)
    }

    pub fn create_profile(&self, kind: &str, name: &str) -> Result<String> {
        let kind = match kind {
            "remote" | "local" | "merge" | "script" => kind,
            _ => "local",
        };
        let uid = new_uid();
        let file = format!("{uid}.yaml");
        let _ = fs::create_dir_all(self.home.join("profiles"));
        let body = if kind == "script" {
            "function main(config) {\n  return config;\n}\n"
        } else {
            "# Clash Verge\n"
        };
        fs::write(self.home.join("profiles").join(&file), body).context("写入订阅文件失败")?;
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
        let path = self.home.join("profiles.yaml");
        let mut doc = read_yaml(&path);
        let root = doc.as_mapping_mut().context("订阅配置格式不正确")?;
        root.insert(Value::String("current".into()), Value::String(uid.to_string()));
        write_yaml(&path, &doc)
    }

    pub fn profile_by_uid(&self, uid: &str) -> Result<ProfileCard> {
        self.load().profiles.into_iter().find(|item| item.uid == uid).context("找不到订阅")
    }

    pub fn read_profile_text(&self, uid: &str) -> Result<String> {
        let card = self.profile_by_uid(uid)?;
        let path = self.home.join("profiles").join(&card.file);
        fs::read_to_string(&path).with_context(|| format!("读取订阅失败: {}", path.display()))
    }

    pub fn profile_path(&self, uid: &str) -> Result<PathBuf> {
        let card = self.profile_by_uid(uid)?;
        Ok(self.home.join("profiles").join(card.file))
    }

    pub fn runtime_path(&self) -> PathBuf {
        self.home.join("clash-verge.yaml")
    }

    pub fn launch_config(&self, verge: &VergeView) -> Result<PathBuf> {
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
        let controller = verge.controller.trim().trim_start_matches("https://").trim_start_matches("http://").trim_end_matches('/');
        let controller = if controller.is_empty() { "127.0.0.1:9097" } else { controller };
        root.insert(Value::String("external-controller".into()), Value::String(controller.into()));
        if !verge.secret.is_empty() {
            root.insert(Value::String("secret".into()), Value::String(verge.secret.clone()));
        }
        // This process is not the privileged service, so the virtual NIC stays off.
        let tun = root.entry(Value::String("tun".into())).or_insert_with(|| Value::Mapping(Mapping::new()));
        if tun.as_mapping().is_none() {
            *tun = Value::Mapping(Mapping::new());
        }
        if let Some(map) = tun.as_mapping_mut() {
            map.insert(Value::String("enable".into()), Value::Bool(false));
        }
        let path = self.home.join("clash-verge.launch.yaml");
        write_yaml(&path, &doc)?;
        Ok(path)
    }

    pub fn write_runtime_from_profile(&self, uid: &str, verge: &VergeView) -> Result<PathBuf> {
        let source = self.profile_path(uid)?;
        let text = fs::read_to_string(&source).context("读取订阅失败")?;
        let mut doc: Value = serde_yaml_ng::from_str(&text).context("订阅不是有效的配置")?;
        let root = doc.as_mapping_mut().context("订阅不是有效的配置")?;
        root.insert(Value::String("mixed-port".into()), Value::from(verge.mixed_port as i64));
        root.insert(Value::String("allow-lan".into()), Value::Bool(verge.allow_lan));
        root.insert(Value::String("mode".into()), Value::String(verge.mode.clone()));
        root.insert(Value::String("ipv6".into()), Value::Bool(verge.ipv6));
        root.insert(Value::String("log-level".into()), Value::String(verge.log_level.clone()));
        root.insert(Value::String("external-controller".into()), Value::String(verge.controller.clone()));
        if !verge.secret.is_empty() {
            root.insert(Value::String("secret".into()), Value::String(verge.secret.clone()));
        }
        let tun = root
            .entry(Value::String("tun".into()))
            .or_insert_with(|| Value::Mapping(Mapping::new()));
        if tun.as_mapping().is_none() {
            *tun = Value::Mapping(Mapping::new());
        }
        if let Some(map) = tun.as_mapping_mut() {
            map.insert(Value::String("enable".into()), Value::Bool(verge.tun));
        }
        let path = self.runtime_path();
        write_yaml(&path, &doc)?;
        Ok(path)
    }

    pub fn apply_chain(&self, nodes: &[String]) -> Result<PathBuf> {
        if nodes.len() < 2 {
            anyhow::bail!("链式代理至少需要 2 个节点");
        }
        let path = self.runtime_path();
        let mut doc = read_yaml(&path);
        let root = doc.as_mapping_mut().context("还没有可写入的运行配置")?;
        let proxies = root
            .entry(Value::String("proxies".into()))
            .or_insert_with(|| Value::Sequence(Default::default()));
        if proxies.as_sequence().is_none() {
            *proxies = Value::Sequence(Default::default());
        }
        let seq = proxies.as_sequence_mut().context("代理列表格式不正确")?;
        seq.retain(|item| text_of(item.get("name")) != "链式代理");
        let mut relay = Mapping::new();
        relay.insert(Value::String("name".into()), Value::String("链式代理".into()));
        relay.insert(Value::String("type".into()), Value::String("relay".into()));
        relay.insert(
            Value::String("proxies".into()),
            Value::Sequence(nodes.iter().cloned().map(Value::String).collect()),
        );
        seq.push(Value::Mapping(relay));
        if let Some(groups) = root.get_mut(&Value::String("proxy-groups".into())).and_then(|v| v.as_sequence_mut()) {
            if let Some(group) = groups.iter_mut().find(|item| text_of(item.get("type")) == "Selector") {
                if let Some(list) = group.get_mut("proxies").and_then(|v| v.as_sequence_mut()) {
                    if !list.iter().any(|item| item.as_str() == Some("链式代理")) {
                        list.push(Value::String("链式代理".into()));
                    }
                }
            }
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

    pub fn save_profile_file(&self, uid: &str, body: &str) -> Result<()> {
        let path = self.profile_path(uid)?;
        fs::write(&path, body).with_context(|| format!("保存失败: {}", path.display()))
    }

    pub fn update_profile_meta(&self, uid: &str, info: &TrafficInfo) -> Result<()> {
        let path = self.home.join("profiles.yaml");
        let mut doc = read_yaml(&path);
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
        let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
        let dest = self.backup_root().join(stamp);
        fs::create_dir_all(&dest).context("创建备份目录失败")?;
        for name in ["verge.yaml", "profiles.yaml", "config.yaml", "clash-verge.yaml", "dns_config.yaml"] {
            let source = self.home.join(name);
            if source.exists() {
                fs::copy(&source, dest.join(name)).with_context(|| format!("备份 {name} 失败"))?;
            }
        }
        let profiles = self.home.join("profiles");
        if profiles.exists() {
            copy_dir(&profiles, &dest.join("profiles"))?;
        }
        Ok(())
    }

    pub fn restore_backup(&self, name: &str) -> Result<()> {
        let source = self.backup_root().join(name);
        if !source.is_dir() {
            anyhow::bail!("找不到备份");
        }
        for name in ["verge.yaml", "profiles.yaml", "config.yaml", "clash-verge.yaml", "dns_config.yaml"] {
            let file = source.join(name);
            if file.exists() {
                fs::copy(&file, self.home.join(name)).with_context(|| format!("恢复 {name} 失败"))?;
            }
        }
        let profiles = source.join("profiles");
        if profiles.exists() {
            copy_dir(&profiles, &self.home.join("profiles"))?;
        }
        Ok(())
    }

    pub fn delete_backup(&self, name: &str) -> Result<()> {
        let path = self.backup_root().join(name);
        if path.is_dir() {
            fs::remove_dir_all(path).context("删除备份失败")?;
        }
        Ok(())
    }

    fn backup_root(&self) -> PathBuf {
        self.home.join("clash-verge-rev-backup")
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
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("io.github.clash-verge-rev.clash-verge-rev")
}

fn read_yaml(path: &Path) -> Value {
    fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_yaml_ng::from_str(&text).ok())
        .filter(|value: &Value| value.as_mapping().is_some())
        .unwrap_or_else(|| Value::Mapping(Mapping::new()))
}

fn write_yaml(path: &Path, value: &Value) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let text = serde_yaml_ng::to_string(value).context("序列化配置失败")?;
    fs::write(path, text).with_context(|| format!("写入失败: {}", path.display()))
}

fn patch_key(path: &Path, key: &str, value: Value) -> Result<()> {
    let mut doc = if path.exists() { read_yaml(path) } else { Value::Mapping(Mapping::new()) };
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
    view.tray_event = text_at(verge, "tray_event", "none");
    view.env_type = text_at(verge, "env_type", "bash");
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
    view.controller = text_at(live, "external-controller", "127.0.0.1:9097");
    view.secret = text_at(live, "secret", "");
    if let Some(enable) = live.get("tun").and_then(|v| v.get("enable")).and_then(|v| v.as_bool()) {
        view.tun = enable;
    }
    view.socks_enabled = bool_at(verge, "verge_socks_enabled", false);
    view.socks_port = number_at(verge, "verge_socks_port", number_at(live, "socks-port", 7898)) as u16;
    view.http_enabled = bool_at(verge, "verge_http_enabled", false);
    view.http_port = number_at(verge, "verge_port", number_at(live, "port", 7899)) as u16;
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
                file: text_at(item, "file", ""),
                url: text_at(item, "url", ""),
                home: text_at(item, "home", ""),
                updated: item.get("updated").and_then(|v| v.as_i64()),
                upload: number_at(extra, "upload", 0) as u64,
                download: number_at(extra, "download", 0) as u64,
                total: number_at(extra, "total", 0) as u64,
                expire: number_at(extra, "expire", 0) as u64,
                current: uid == current,
            })
        })
        .collect()
}

fn chain_of(doc: &Value) -> Vec<String> {
    doc.get("nodes")
        .and_then(|v| v.as_sequence())
        .map(|seq| seq.iter().filter_map(|item| item.as_str().map(|s| s.to_string())).collect())
        .unwrap_or_default()
}

fn list_backups(root: &Path) -> Vec<String> {
    let mut names = fs::read_dir(root)
        .ok()
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.path().is_dir())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect::<Vec<_>>();
    names.sort();
    names.reverse();
    names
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

fn copy_dir(source: &Path, dest: &Path) -> Result<()> {
    fs::create_dir_all(dest)?;
    for entry in fs::read_dir(source).with_context(|| format!("读取目录失败: {}", source.display()))? {
        let entry = entry?;
        let target = dest.join(entry.file_name());
        if entry.path().is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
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
    format!("g{}", now_millis())
}

fn now_secs() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

fn now_millis() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0)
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

fn string_list(doc: &Value, key: &str) -> Vec<String> {
    doc.get(key)
        .and_then(|value| value.as_sequence())
        .map(|seq| seq.iter().filter_map(|item| item.as_str().map(|text| text.to_string())).collect())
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
        let path = self.home.join("verge.yaml");
        let mut doc = if path.exists() { read_yaml(&path) } else { Value::Mapping(Mapping::new()) };
        let root = doc.as_mapping_mut().context("配置格式不正确")?;
        root.insert(Value::String(key.into()), Value::Sequence(lines.iter().cloned().map(Value::String).collect()));
        write_yaml(&path, &doc)
    }

    pub fn save_dns(&self, text: &str) -> Result<()> {
        let parsed = if text.trim().is_empty() {
            None
        } else {
            Some(serde_yaml_ng::from_str::<Value>(text).context("DNS 配置无法解析")?)
        };
        for name in ["config.yaml", "clash-verge.yaml"] {
            let path = self.home.join(name);
            if !path.exists() && name == "config.yaml" {
                continue;
            }
            let mut doc = if path.exists() { read_yaml(&path) } else { Value::Mapping(Mapping::new()) };
            let root = doc.as_mapping_mut().context("配置格式不正确")?;
            match &parsed {
                Some(value) => {
                    root.insert(Value::String("dns".into()), value.clone());
                }
                None => {
                    root.remove(&Value::String("dns".into()));
                }
            }
            write_yaml(&path, &doc)?;
        }
        Ok(())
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
        for name in ["config.yaml", "clash-verge.yaml"] {
            let path = self.home.join(name);
            if !path.exists() && name == "config.yaml" {
                continue;
            }
            let mut doc = if path.exists() { read_yaml(&path) } else { Value::Mapping(Mapping::new()) };
            let root = doc.as_mapping_mut().context("配置格式不正确")?;
            root.insert(Value::String("tunnels".into()), seq.clone());
            write_yaml(&path, &doc)?;
        }
        Ok(())
    }
}
