use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result, anyhow};
use futures_util::StreamExt as _;
use reqwest::header::{HeaderMap, HeaderValue, AUTHORIZATION};
use reqwest::{Client, Proxy};
use serde_json::{Value as Json, json};
use tokio_tungstenite::connect_async;

use crate::model::*;
use crate::store::{Store, TrafficInfo, parse_subscription_info};

struct LiveTarget {
    controller: String,
    secret: String,
    log_level: String,
    pipe: String,
}

impl Default for LiveTarget {
    fn default() -> Self {
        Self { controller: String::new(), secret: String::new(), log_level: "info".into(), pipe: String::new() }
    }
}

impl Clone for LiveTarget {
    fn clone(&self) -> Self {
        Self { controller: self.controller.clone(), secret: self.secret.clone(), log_level: self.log_level.clone(), pipe: self.pipe.clone() }
    }
}

struct Effect {
    notice: Option<String>,
    delays: HashMap<String, i64>,
    site: Option<(String, String)>,
    ip: Option<IpInfo>,
    unlocks: Option<Vec<UnlockRow>>,
    unlock_item: Option<UnlockRow>,
    viewer: Option<(String, String, Option<String>)>,
}

impl Effect {
    fn none() -> Self {
        Self { notice: None, delays: HashMap::new(), site: None, ip: None, unlocks: None, unlock_item: None, viewer: None }
    }

    fn notice(text: impl Into<String>) -> Self {
        let mut effect = Self::none();
        effect.notice = Some(text.into());
        effect
    }
}

struct Backend {
    direct: Client,
    store: Store,
    controller: String,
    secret: String,
    seeded: bool,
    core: Option<Child>,
    core_since: Option<Instant>,
    core_attempt: Option<Instant>,
    core_note: String,
    update_checked: bool,
    pipe: String,
}

pub fn spawn() -> (std::sync::mpsc::Sender<Cmd>, std::sync::mpsc::Receiver<Event>) {
    let (cmd_tx, cmd_rx) = std::sync::mpsc::channel();
    let (event_tx, event_rx) = std::sync::mpsc::channel();
    std::thread::Builder::new().name("verge-backend".into()).spawn(move || {
        let runtime = tokio::runtime::Builder::new_multi_thread().enable_all().build().expect("runtime");
        runtime.block_on(run(cmd_rx, event_tx));
    }).expect("backend thread");
    (cmd_tx, event_rx)
}

async fn run(cmd_rx: std::sync::mpsc::Receiver<Cmd>, event_tx: std::sync::mpsc::Sender<Event>) {
    let (watch_tx, watch_rx) = tokio::sync::watch::channel(LiveTarget::default());
    tokio::spawn(stream_traffic(watch_rx.clone(), event_tx.clone()));
    tokio::spawn(stream_memory(watch_rx.clone(), event_tx.clone()));
    tokio::spawn(stream_logs(watch_rx, event_tx.clone()));
    let mut backend = Backend::new();
    let mut last = Instant::now() - Duration::from_secs(30);
    loop {
        match cmd_rx.recv_timeout(Duration::from_millis(200)) {
            Ok(cmd) => {
                backend.handle(cmd, &event_tx, &watch_tx).await;
                last = Instant::now();
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                if last.elapsed() >= Duration::from_secs(2) {
                    backend.refresh(&event_tx, &watch_tx).await;
                    last = Instant::now();
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
    if let Some(mut child) = backend.core.take() {
        let _ = child.kill();
        let _ = child.wait();
    }
}

impl Backend {
    fn new() -> Self {
        let direct = Client::builder().no_proxy().timeout(Duration::from_secs(12)).build().expect("http client");
        Self { direct, store: Store::new(), controller: "127.0.0.1:9097".into(), secret: String::new(), seeded: false, core: None, core_since: None, core_attempt: None, core_note: String::new(), update_checked: false, pipe: String::new() }
    }

    fn sync_disk(&mut self) -> crate::store::DiskState {
        let disk = self.store.load();
        self.controller = normalize_controller(&disk.verge.controller);
        self.secret = disk.verge.secret.clone();
        disk
    }

    fn base(&self) -> String { format!("http://{}", self.controller) }

    fn headers(&self) -> HeaderMap {
        let mut headers = HeaderMap::new();
        if !self.secret.is_empty()
            && let Ok(value) = HeaderValue::from_str(&format!("Bearer {}", self.secret))
        {
            headers.insert(AUTHORIZATION, value);
        }
        headers
    }

    async fn handle(&mut self, cmd: Cmd, tx: &std::sync::mpsc::Sender<Event>, watch: &tokio::sync::watch::Sender<LiveTarget>) {
        if matches!(cmd, Cmd::UnlockAll) {
            match self.stream_unlocks(tx).await {
                Ok(rows) => {
                    let _ = tx.send(Event::Unlocks(rows));
                    let _ = tx.send(Event::Notice { ok: true, text: "流媒体测试完成".into() });
                }
                Err(error) => {
                    let _ = tx.send(Event::Notice { ok: false, text: friendly(&error) });
                    let _ = tx.send(Event::Unlocks(Vec::new()));
                }
            }
            self.refresh(tx, watch).await;
            return;
        }
        match self.dispatch(cmd).await {
            Ok(effect) => emit_effect(tx, effect),
            Err(error) => { let _ = tx.send(Event::Notice { ok: false, text: friendly(&error) }); }
        }
        self.refresh(tx, watch).await;
    }

    async fn refresh(&mut self, tx: &std::sync::mpsc::Sender<Event>, watch: &tokio::sync::watch::Sender<LiveTarget>) {
        let mut disk = self.sync_disk();
        if let Some(enabled) = system_proxy_enabled() {
            disk.verge.system_proxy = enabled;
        }
        let (service_installed, service_running) = service_state();
        let mut snap = Snapshot {
            verge: disk.verge.clone(),
            profiles: disk.profiles,
            chain: disk.chain,
            backups: disk.backups,
            service_installed,
            service_running,
            core_message: "代理服务未运行".into(),
            ..Snapshot::default()
        };
        self.pipe.clear();
        // The installed app exposes the live core on a named pipe. Prefer that
        // over spawning another process, which would fight over the same port.
        if let Some(pipe) = discover_pipe(&self.secret).await {
            self.pipe = pipe;
        }
        match self.pull_live(&disk.verge).await {
            Ok(live) => apply_live(&mut snap, live, service_running),
            Err(error) if core_unreachable(&error) => {
                self.pipe.clear();
                match self.pull_live(&disk.verge).await {
                    Ok(live) => apply_live(&mut snap, live, service_running),
                    Err(error) if core_unreachable(&error) => {
                        self.boot_core(&mut snap, &disk.verge, service_running).await;
                    }
                    Err(error) => {
                        snap.core_ok = false;
                        snap.core_message = friendly(&error);
                    }
                }
            }
            Err(error) => {
                snap.core_ok = false;
                snap.core_message = friendly(&error);
            }
        }
        if snap.verge.auto_check_update && !self.update_checked {
            self.update_checked = true;
            let tx = tx.clone();
            let client = self.direct.clone();
            tokio::spawn(async move {
                if let Some(url) = newer_release(&client).await {
                    let _ = tx.send(Event::UpdateAvailable { url });
                }
            });
        }
        let next = LiveTarget {
            controller: self.controller.clone(),
            secret: self.secret.clone(),
            log_level: snap.verge.log_level.clone(),
            pipe: self.pipe.clone(),
        };
        let changed = {
            let current = watch.borrow();
            current.controller != next.controller || current.secret != next.secret || current.log_level != next.log_level || current.pipe != next.pipe
        };
        if changed {
            let _ = watch.send(next);
        }
        if !self.seeded {
            self.seeded = true;
            let _ = tx.send(Event::Seed(Seed {
                port: snap.verge.mixed_port.to_string(),
                latency_url: snap.verge.latency_url.clone(),
                bypass: snap.verge.bypass.clone(),
                webdav_url: snap.verge.webdav_url.clone(),
                webdav_user: snap.verge.webdav_user.clone(),
                webdav_pass: snap.verge.webdav_pass.clone(),
                import_url: String::new(),
                socks: snap.verge.socks_port.to_string(),
                http: snap.verge.http_port.to_string(),
                host: snap.verge.proxy_host.clone(),
            }));
        }
        let _ = tx.send(Event::Snapshot(snap));
    }

    async fn pull_live(&self, verge: &VergeView) -> Result<LiveDump> {
        let version = self.get_json("/version").await.context("代理服务未运行")?;
        let configs = self.get_json("/configs").await.context("读取内核配置失败")?;
        let proxies = self.get_json("/proxies").await.unwrap_or_else(|_| json!({}));
        let rules = self.get_json("/rules").await.unwrap_or_else(|_| json!({}));
        let connections = self.get_json("/connections").await.unwrap_or_else(|_| json!({}));
        let providers = self.get_json("/providers/proxies").await.unwrap_or_else(|_| json!({}));
        let rule_providers = self.get_json("/providers/rules").await.unwrap_or_else(|_| json!({}));
        let mode = configs["mode"].as_str().unwrap_or(verge.mode.as_str()).to_string();
        Ok(LiveDump {
            version: version["version"].as_str().unwrap_or("").to_string(),
            mode: mode.clone(),
            mixed_port: configs["mixed-port"].as_u64().unwrap_or(verge.mixed_port as u64) as u16,
            allow_lan: configs["allow-lan"].as_bool().unwrap_or(verge.allow_lan),
            ipv6: configs["ipv6"].as_bool().unwrap_or(verge.ipv6),
            log_level: configs["log-level"].as_str().unwrap_or(&verge.log_level).to_string(),
            tun: configs["tun"]["enable"].as_bool().unwrap_or(verge.tun),
            groups: parse_groups(&proxies, &mode),
            providers: parse_providers(&providers),
            rule_providers: parse_providers(&rule_providers),
            rules: parse_rules(&rules),
            connections: parse_connections(&connections),
            upload_total: connections["uploadTotal"].as_u64().unwrap_or(0),
            download_total: connections["downloadTotal"].as_u64().unwrap_or(0),
        })
    }

    async fn call(&self, method: &str, path: &str, body: Option<Json>) -> Result<(u16, Vec<u8>)> {
        let bytes = body.map(|value| value.to_string().into_bytes());
        api_call(&self.direct, &self.pipe, &self.controller, &self.secret, method, path, bytes).await
    }

    async fn get_json(&self, path: &str) -> Result<Json> {
        let (status, body) = self.call("GET", path, None).await.context("代理服务未运行")?;
        if !(200..300).contains(&status) {
            anyhow::bail!("内核返回 {status}");
        }
        serde_json::from_slice(&body).context("内核响应无法解析")
    }

    async fn patch_live(&self, body: Json) -> Result<()> {
        let (status, _) = self.call("PATCH", "/configs", Some(body)).await.context("代理服务未运行")?;
        if !(200..300).contains(&status) {
            anyhow::bail!("内核没有接受这次修改");
        }
        Ok(())
    }

    async fn reload_path(&self, path: &Path) -> Result<()> {
        let (status, _) = self
            .call("PUT", "/configs?force=true", Some(json!({"path": path.to_string_lossy()})))
            .await
            .context("代理服务未运行")?;
        if !(200..300).contains(&status) {
            anyhow::bail!("重载配置失败");
        }
        Ok(())
    }

    fn proxied_client(&self) -> Result<Client> {
        let port = self.store.load().verge.mixed_port;
        Client::builder()
            .proxy(Proxy::all(format!("http://127.0.0.1:{port}")).context("创建代理失败")?)
            .timeout(Duration::from_secs(20))
            .build()
            .context("创建代理客户端失败")
    }
    async fn dispatch(&mut self, cmd: Cmd) -> Result<Effect> {
        self.sync_disk();
        match cmd {
            Cmd::Refresh => Ok(Effect::none()),
            Cmd::SetMode(mode) => {
                self.patch_live(json!({"mode": mode})).await?;
                self.store.patch_file("config.yaml", "mode", serde_yaml_ng::Value::String(mode.clone()))?;
                self.store.patch_file("clash-verge.yaml", "mode", serde_yaml_ng::Value::String(mode))?;
                Ok(Effect::notice("代理模式已切换"))
            }
            Cmd::SelectProxy { group, name } => {
                let (status, _) = self.call("PUT", &format!("/proxies/{}", encode(&group)), Some(json!({"name": name}))).await.context("切换节点失败")?;
                if !(200..300).contains(&status) { anyhow::bail!("切换节点失败"); }
                Ok(Effect::notice("节点已切换"))
            }
            Cmd::DelayOne { name } => {
                let ms = self.delay_of(&name).await;
                let mut effect = Effect::none();
                effect.delays.insert(name, ms);
                Ok(effect)
            }
            Cmd::DelayGroup { group } => {
                let names = self.group_nodes(&group).await?;
                let verge = self.store.load().verge;
                let client = self.direct.clone();
                let pipe = self.pipe.clone();
                let controller = self.controller.clone();
                let secret = self.secret.clone();
                let mut effect = Effect::notice("延迟测试完成");
                let mut pending = futures_util::stream::iter(names.into_iter().map(|name| {
                    let client = client.clone();
                    let pipe = pipe.clone();
                    let controller = controller.clone();
                    let secret = secret.clone();
                    let url = verge.latency_url.clone();
                    let timeout = verge.latency_timeout;
                    async move { (name.clone(), delay_request(&client, &pipe, &controller, &secret, &name, &url, timeout).await) }
                })).buffer_unordered(8);
                while let Some((name, ms)) = pending.next().await { effect.delays.insert(name, ms); }
                Ok(effect)
            }
            Cmd::CloseConnection(id) => {
                self.call("DELETE", &format!("/connections/{}", encode(&id)), None).await.context("关闭连接失败")?;
                Ok(Effect::none())
            }
            Cmd::CloseAllConnections => {
                self.call("DELETE", "/connections", None).await.context("关闭连接失败")?;
                Ok(Effect::notice("连接已关闭"))
            }
            Cmd::SetSystemProxy(on) => {
                let verge = self.store.load().verge;
                set_system_proxy(on, verge.mixed_port, &verge.bypass)?;
                self.store.patch_verge("enable_system_proxy", serde_yaml_ng::Value::Bool(on))?;
                Ok(Effect::notice(if on { "系统代理已开启" } else { "系统代理已关闭" }))
            }
            Cmd::SetTun(on) => {
                self.patch_live(json!({"tun": {"enable": on}})).await?;
                self.store.patch_verge("enable_tun_mode", serde_yaml_ng::Value::Bool(on))?;
                self.store.set_tun(on)?;
                Ok(Effect::notice(if on { "虚拟网卡模式已开启" } else { "虚拟网卡模式已关闭" }))
            }
            Cmd::SetAllowLan(on) => {
                self.patch_live(json!({"allow-lan": on})).await?;
                self.store.patch_file("config.yaml", "allow-lan", serde_yaml_ng::Value::Bool(on))?;
                self.store.patch_file("clash-verge.yaml", "allow-lan", serde_yaml_ng::Value::Bool(on))?;
                Ok(Effect::none())
            }
            Cmd::SetIpv6(on) => {
                self.patch_live(json!({"ipv6": on})).await?;
                self.store.patch_file("config.yaml", "ipv6", serde_yaml_ng::Value::Bool(on))?;
                self.store.patch_file("clash-verge.yaml", "ipv6", serde_yaml_ng::Value::Bool(on))?;
                Ok(Effect::none())
            }
            Cmd::SetLogLevel(level) => {
                self.patch_live(json!({"log-level": level})).await?;
                self.store.patch_file("config.yaml", "log-level", serde_yaml_ng::Value::String(level.clone()))?;
                self.store.patch_file("clash-verge.yaml", "log-level", serde_yaml_ng::Value::String(level))?;
                Ok(Effect::none())
            }
            Cmd::SetMixedPort(port) => {
                self.patch_live(json!({"mixed-port": port})).await?;
                self.store.patch_verge("verge_mixed_port", serde_yaml_ng::Value::from(i64::from(port)))?;
                self.store.patch_file("config.yaml", "mixed-port", serde_yaml_ng::Value::from(i64::from(port)))?;
                self.store.patch_file("clash-verge.yaml", "mixed-port", serde_yaml_ng::Value::from(i64::from(port)))?;
                let verge = self.store.load().verge;
                if system_proxy_enabled().unwrap_or(false) { set_system_proxy(true, port, &verge.bypass)?; }
                Ok(Effect::notice("混合端口已更新"))
            }
            Cmd::SetTheme(mode) => { self.store.patch_verge("theme_mode", serde_yaml_ng::Value::String(mode))?; Ok(Effect::none()) }
            Cmd::SetLanguage(lang) => { self.store.patch_verge("language", serde_yaml_ng::Value::String(lang))?; Ok(Effect::none()) }
            Cmd::SetCollapse(on) => { self.store.patch_verge("collapse_navbar", serde_yaml_ng::Value::Bool(on))?; Ok(Effect::none()) }
            Cmd::SetAutoLaunch(on) => {
                set_auto_launch(on)?;
                self.store.patch_verge("enable_auto_launch", serde_yaml_ng::Value::Bool(on))?;
                Ok(Effect::notice(if on { "已设置开机自启" } else { "已关闭开机自启" }))
            }
            Cmd::SetSilentStart(on) => { self.store.patch_verge("enable_silent_start", serde_yaml_ng::Value::Bool(on))?; Ok(Effect::none()) }
            Cmd::SetTrafficGraph(on) => { self.store.patch_verge("traffic_graph", serde_yaml_ng::Value::Bool(on))?; Ok(Effect::none()) }
            Cmd::SetAutoCheckUpdate(on) => { self.store.patch_verge("auto_check_update", serde_yaml_ng::Value::Bool(on))?; Ok(Effect::none()) }
            Cmd::SetHomeCard { key, on } => { self.store.patch_home_card(&key, on)?; Ok(Effect::none()) }
            Cmd::SetLatencyUrl(url) => { self.store.patch_verge("default_latency_test", serde_yaml_ng::Value::String(url))?; Ok(Effect::notice("延迟测试链接已保存")) }
            Cmd::SetBypass(text) => {
                self.store.patch_verge("system_proxy_bypass", serde_yaml_ng::Value::String(text.clone()))?;
                self.store.patch_verge("use_default_bypass", serde_yaml_ng::Value::Bool(false))?;
                let port = self.store.load().verge.mixed_port;
                if system_proxy_enabled().unwrap_or(false) { set_system_proxy(true, port, &text)?; }
                Ok(Effect::notice("绕过规则已保存"))
            }
            Cmd::SaveWebdav { url, user, pass } => {
                self.store.patch_verge("webdav_url", serde_yaml_ng::Value::String(url))?;
                self.store.patch_verge("webdav_username", serde_yaml_ng::Value::String(user))?;
                self.store.patch_verge("webdav_password", serde_yaml_ng::Value::String(pass))?;
                Ok(Effect::notice("WebDAV 配置已保存"))
            }
            Cmd::ImportProfile(source) => self.import_profile(source).await,
            Cmd::DeleteProfile(uid) => { self.store.delete_profile(&uid)?; Ok(Effect::notice("订阅已删除")) }
            Cmd::UpdateProfile(uid) => self.update_profile(&uid).await,
            Cmd::UpdateAllProfiles => self.update_all().await,
            Cmd::ActivateProfile(uid) => self.activate_profile(&uid).await,
            Cmd::ReorderProfile { uid, up } => { self.store.reorder(&uid, up)?; Ok(Effect::none()) }
            Cmd::ReloadRuntime => {
                let path = self.store.runtime_path();
                self.reload_path(&path).await?;
                Ok(Effect::notice("配置已重载"))
            }
            Cmd::ViewProfile(uid) => {
                let body = self.store.read_profile_text(&uid)?;
                let mut effect = Effect::none();
                effect.viewer = Some((format!("订阅 {uid}"), body, Some(uid)));
                Ok(effect)
            }
            Cmd::ViewRuntime => {
                let body = std::fs::read_to_string(self.store.runtime_path()).unwrap_or_default();
                let mut effect = Effect::none();
                effect.viewer = Some(("运行时配置".into(), body, None));
                Ok(effect)
            }
            Cmd::SaveProfileFile { uid, body } => { self.store.save_profile_file(&uid, &body)?; Ok(Effect::notice("订阅文件已保存")) }
            Cmd::PatchVergeBool { key, on } => {
                self.store.patch_verge(&key, serde_yaml_ng::Value::Bool(on))?;
                Ok(Effect::notice("设置已保存"))
            }
            Cmd::PatchVergeText { key, value } => {
                self.store.patch_verge(&key, serde_yaml_ng::Value::String(value))?;
                Ok(Effect::notice("设置已保存"))
            }
            Cmd::PatchClashBool { key, on } => {
                let mut body = serde_json::Map::new();
                body.insert(key.clone(), serde_json::Value::Bool(on));
                let _ = self.patch_live(serde_json::Value::Object(body)).await;
                let value = serde_yaml_ng::Value::Bool(on);
                self.store.patch_file("config.yaml", &key, value.clone())?;
                self.store.patch_file("clash-verge.yaml", &key, value)?;
                Ok(Effect::notice("设置已保存"))
            }
            Cmd::PatchClashText { key, value } => {
                let mut body = serde_json::Map::new();
                body.insert(key.clone(), serde_json::Value::String(value.clone()));
                let _ = self.patch_live(serde_json::Value::Object(body)).await;
                let yaml = serde_yaml_ng::Value::String(value);
                self.store.patch_file("config.yaml", &key, yaml.clone())?;
                self.store.patch_file("clash-verge.yaml", &key, yaml)?;
                Ok(Effect::notice("设置已保存"))
            }
            Cmd::RenameProfile { uid, name } => {
                self.store.rename_profile(&uid, &name)?;
                Ok(Effect::notice("订阅名称已保存"))
            }
            Cmd::CreateProfile { kind, name } => {
                self.store.create_profile(&kind, &name)?;
                Ok(Effect::notice("订阅已创建"))
            }
            Cmd::SetSocks { port, enabled } => {
                self.store.patch_verge("verge_socks_port", serde_yaml_ng::Value::from(i64::from(port)))?;
                self.store.patch_verge("verge_socks_enabled", serde_yaml_ng::Value::Bool(enabled))?;
                if enabled {
                    let _ = self.patch_live(json!({"socks-port": port})).await;
                    let value = serde_yaml_ng::Value::from(i64::from(port));
                    let _ = self.store.patch_file("config.yaml", "socks-port", value.clone());
                    self.store.patch_file("clash-verge.yaml", "socks-port", value)?;
                }
                Ok(Effect::notice("SOCKS 端口已保存"))
            }
            Cmd::SetHttp { port, enabled } => {
                self.store.patch_verge("verge_port", serde_yaml_ng::Value::from(i64::from(port)))?;
                self.store.patch_verge("verge_http_enabled", serde_yaml_ng::Value::Bool(enabled))?;
                if enabled {
                    let _ = self.patch_live(json!({"port": port})).await;
                    let value = serde_yaml_ng::Value::from(i64::from(port));
                    let _ = self.store.patch_file("config.yaml", "port", value.clone());
                    self.store.patch_file("clash-verge.yaml", "port", value)?;
                }
                Ok(Effect::notice("HTTP 端口已保存"))
            }
            Cmd::PatchVergeNumber { key, value } => {
                self.store.patch_verge(&key, serde_yaml_ng::Value::from(value))?;
                Ok(Effect::notice("设置已保存"))
            }
            Cmd::PatchVergeLines { key, lines } => {
                self.store.patch_verge_lines(&key, &lines)?;
                Ok(Effect::notice("设置已保存"))
            }
            Cmd::SaveDns(text) => {
                self.store.save_dns(&text)?;
                Ok(Effect::notice("DNS 配置已保存"))
            }
            Cmd::SaveTunnels(rows) => {
                self.store.save_tunnels(&rows)?;
                Ok(Effect::notice("流量隧道已保存"))
            }
            other => self.dispatch_more(other).await,
        }
    }
    async fn dispatch_more(&mut self, cmd: Cmd) -> Result<Effect> {
        match cmd {
            Cmd::TestSite { name, url } => {
                let started = Instant::now();
                let client = self.proxied_client()?;
                let text = match client.get(&url).send().await {
                    Ok(response) if response.status().as_u16() < 500 => format!("{} ms", started.elapsed().as_millis()),
                    Ok(response) => format!("失败 {}", response.status().as_u16()),
                    Err(_) => "失败".into(),
                };
                let mut effect = Effect::none();
                effect.site = Some((name, text));
                Ok(effect)
            }
            Cmd::RefreshIp => {
                let mut effect = Effect::none();
                effect.ip = Some(self.fetch_ip().await?);
                Ok(effect)
            }
            Cmd::UnlockOne(name) => {
                let client = self.proxied_client()?;
                let item = clash_verge_media_unlock::check_media_unlock_item(&client, &name)
                    .await
                    .map_err(anyhow::Error::msg)?;
                let mut effect = Effect::none();
                effect.unlock_item = Some(unlock_row(&item));
                Ok(effect)
            }
            Cmd::CreateBackup => { self.store.create_backup()?; Ok(Effect::notice("本地备份已创建")) }
            Cmd::RestoreBackup(name) => {
                self.store.restore_backup(&name)?;
                let path = self.store.runtime_path();
                let _ = self.reload_path(&path).await;
                Ok(Effect::notice("备份已恢复"))
            }
            Cmd::DeleteBackup(name) => { self.store.delete_backup(&name)?; Ok(Effect::notice("备份已删除")) }
            Cmd::OpenDir(kind) => {
                let path = match kind {
                    DirKind::App | DirKind::Core => self.store.home.clone(),
                    DirKind::Logs => self.store.home.join("logs"),
                };
                let _ = std::fs::create_dir_all(&path);
                open_path(&path)?;
                Ok(Effect::none())
            }
            Cmd::InstallService => { run_service_tool(true)?; Ok(Effect::notice("已请求安装服务，请在系统提示中确认")) }
            Cmd::UninstallService => { run_service_tool(false)?; Ok(Effect::notice("已请求卸载服务，请在系统提示中确认")) }
            Cmd::ApplyChain(nodes) => {
                let path = self.store.apply_chain(&nodes)?;
                match self.reload_path(&path).await {
                    Ok(()) => Ok(Effect::notice("链式代理已写入并重载")),
                    Err(_) => Ok(Effect::notice("链式代理已写入，但内核没有响应")),
                }
            }
            Cmd::UpdateProvider { rules, name } => {
                let kind = if rules { "rules" } else { "proxies" };
                let (status, _) = self.call("PUT", &format!("/providers/{kind}/{}", encode(&name)), None).await.context("更新集合失败")?;
                if !(200..300).contains(&status) { anyhow::bail!("更新集合失败"); }
                Ok(Effect::notice(format!("{name} 更新成功")))
            }
            _ => Ok(Effect::none()),
        }
    }

    async fn delay_of(&self, name: &str) -> i64 {
        let verge = self.store.load().verge;
        delay_request(&self.direct, &self.pipe, &self.controller, &self.secret, name, &verge.latency_url, verge.latency_timeout).await
    }

    async fn group_nodes(&self, group: &str) -> Result<Vec<String>> {
        let body = self.get_json("/proxies").await.context("读取代理失败")?;
        let proxies = &body["proxies"];
        let Some(all) = proxies[group]["all"].as_array() else { anyhow::bail!("找不到代理组"); };
        Ok(all.iter().filter_map(|item| item.as_str()).filter(|name| !is_policy(proxies[name]["type"].as_str().unwrap_or(""))).map(|name| name.to_string()).collect())
    }

    async fn import_profile(&mut self, source: String) -> Result<Effect> {
        let source = source.trim().to_string();
        if source.is_empty() { anyhow::bail!("请输入订阅链接"); }
        if source.starts_with("http://") || source.starts_with("https://") {
            let (body, info) = self.download_profile(&source).await?;
            if !body.contains(':') { anyhow::bail!("订阅内容不是有效的配置"); }
            let uid = self.store.import_local(&source, body, Some(source.clone()), info)?;
            let current = self.store.load().profiles.into_iter().any(|item| item.uid == uid && item.current);
            if current { return self.activate_profile(&uid).await; }
            Ok(Effect::notice("订阅已导入"))
        } else {
            let path = std::path::PathBuf::from(&source);
            if !path.is_file() { anyhow::bail!("找不到订阅文件"); }
            let body = std::fs::read_to_string(&path).context("读取订阅文件失败")?;
            self.store.import_local(&source, body, None, TrafficInfo::default())?;
            Ok(Effect::notice("订阅已导入"))
        }
    }

    async fn download_profile(&self, url: &str) -> Result<(String, TrafficInfo)> {
        let direct = self.direct.get(url).header("user-agent", "clash-verge/2.5.9").send().await;
        let response = match direct {
            Ok(response) if response.status().is_success() => response,
            _ => self.proxied_client()?.get(url).header("user-agent", "clash-verge/2.5.9").send().await.context("导入订阅失败")?,
        };
        if !response.status().is_success() { anyhow::bail!("导入订阅失败"); }
        let info = response.headers().get("subscription-userinfo").and_then(|value| value.to_str().ok()).map(parse_subscription_info).unwrap_or_default();
        let body = response.text().await.context("读取订阅失败")?;
        Ok((body, info))
    }

    async fn update_profile(&mut self, uid: &str) -> Result<Effect> {
        let card = self.store.profile_by_uid(uid)?;
        if card.url.is_empty() { anyhow::bail!("这个订阅没有更新地址"); }
        let (body, info) = self.download_profile(&card.url).await?;
        self.store.save_profile_file(uid, &body)?;
        self.store.update_profile_meta(uid, &info)?;
        if card.current { let _ = self.activate_profile(uid).await; }
        Ok(Effect::notice("订阅已更新"))
    }

    async fn update_all(&mut self) -> Result<Effect> {
        let ids = self.store.load().profiles.into_iter().filter(|item| item.kind == "remote" && !item.url.is_empty()).map(|item| item.uid).collect::<Vec<_>>();
        if ids.is_empty() { anyhow::bail!("没有可更新的远程订阅"); }
        for uid in ids { self.update_profile(&uid).await?; }
        Ok(Effect::notice("订阅已全部更新"))
    }

    async fn activate_profile(&mut self, uid: &str) -> Result<Effect> {
        self.store.set_current(uid)?;
        let verge = self.store.load().verge;
        let path = self.store.write_runtime_from_profile(uid, &verge)?;
        match self.reload_path(&path).await {
            Ok(()) => Ok(Effect::notice("订阅已切换")),
            Err(_) => Ok(Effect::notice("订阅已切换，但内核没有响应")),
        }
    }

    async fn fetch_ip(&self) -> Result<IpInfo> {
        let client = self.proxied_client()?;
        let response = client.get("https://api.ip.sb/geoip").header("user-agent", "clash-verge").send().await.context("获取 IP 信息失败")?;
        let body: Json = response.json().await.context("获取 IP 信息失败")?;
        Ok(IpInfo {
            ip: json_text(&body, "ip"),
            country: json_text(&body, "country"),
            city: json_text(&body, "city"),
            isp: json_text(&body, "isp"),
            org: json_text(&body, "organization"),
            asn: body["asn"].as_u64().map(|n| n.to_string()).unwrap_or_else(|| json_text(&body, "asn")),
            timezone: json_text(&body, "timezone"),
        })
    }

    async fn stream_unlocks(&self, tx: &std::sync::mpsc::Sender<Event>) -> Result<Vec<UnlockRow>> {
        let client = self.proxied_client()?;
        let tx = tx.clone();
        let items = clash_verge_media_unlock::check_media_unlock(&client, move |item| {
            let _ = tx.send(Event::UnlockItem(unlock_row(item)));
        }).await;
        let mut rows = items.into_iter().map(|item| unlock_row(&item)).collect::<Vec<_>>();
        rows.sort_by(|left, right| left.name.to_lowercase().cmp(&right.name.to_lowercase()));
        Ok(rows)
    }
}
struct LiveDump {
    version: String,
    mode: String,
    mixed_port: u16,
    allow_lan: bool,
    ipv6: bool,
    log_level: String,
    tun: bool,
    groups: Vec<ProxyGroup>,
    providers: Vec<ProviderInfo>,
    rule_providers: Vec<ProviderInfo>,
    rules: Vec<RuleRow>,
    connections: Vec<ConnectionRow>,
    upload_total: u64,
    download_total: u64,
}

fn emit_effect(tx: &std::sync::mpsc::Sender<Event>, effect: Effect) {
    if let Some(text) = effect.notice { let _ = tx.send(Event::Notice { ok: true, text }); }
    if !effect.delays.is_empty() { let _ = tx.send(Event::Delays(effect.delays)); }
    if let Some((name, text)) = effect.site { let _ = tx.send(Event::Site { name, text }); }
    if let Some(ip) = effect.ip { let _ = tx.send(Event::Ip(ip)); }
    if let Some(rows) = effect.unlocks { let _ = tx.send(Event::Unlocks(rows)); }
    if let Some(row) = effect.unlock_item { let _ = tx.send(Event::UnlockItem(row)); }
    if let Some((title, body, profile_uid)) = effect.viewer { let _ = tx.send(Event::Viewer { title, body, profile_uid }); }
}

async fn delay_request(client: &Client, pipe: &str, controller: &str, secret: &str, name: &str, url: &str, timeout: u64) -> i64 {
    let path = format!("/proxies/{}/delay?timeout={timeout}&url={}", encode(name), encode(url));
    let Ok((status, body)) = api_call(client, pipe, controller, secret, "GET", &path, None).await else { return 0; };
    if !(200..300).contains(&status) { return 0; }
    serde_json::from_slice::<Json>(&body).ok().and_then(|item| item["delay"].as_i64()).unwrap_or(0)
}

async fn api_call(client: &Client, pipe: &str, controller: &str, secret: &str, method: &str, path: &str, body: Option<Vec<u8>>) -> Result<(u16, Vec<u8>)> {
    if !pipe.is_empty() {
        return pipe_http(pipe, secret, method, path, body).await;
    }
    let method = reqwest::Method::from_bytes(method.as_bytes()).context("无效请求")?;
    let mut request = client.request(method, format!("http://{controller}{path}"));
    if !secret.is_empty() {
        request = request.header(AUTHORIZATION, format!("Bearer {secret}"));
    }
    if let Some(body) = body {
        request = request.header("content-type", "application/json").body(body);
    }
    let response = request.send().await.context("代理服务未运行")?;
    let status = response.status().as_u16();
    let bytes = response.bytes().await.context("读取内核响应失败")?.to_vec();
    Ok((status, bytes))
}

async fn discover_pipe(secret: &str) -> Option<String> {
    let pipes = mihomo_pipes();
    let mut notes = Vec::new();
    notes.push(format!("pipes {}", pipes.len()));
    for pipe in &pipes {
        match pipe_http(pipe, secret, "GET", "/version", None).await {
            Ok((status, _)) if (200..300).contains(&status) => {
                notes.push(format!("ok {status} {pipe}"));
                let _ = std::fs::write(r"C:\Users\admin\AppData\Local\Temp\verge-discover.log", notes.join("\n"));
                return Some(pipe.clone());
            }
            Ok((status, body)) => notes.push(format!("status {status} {pipe} {}", String::from_utf8_lossy(&body[..body.len().min(80)]))),
            Err(err) => notes.push(format!("err {pipe} {err:#}")),
        }
    }
    let _ = std::fs::write(r"C:\Users\admin\AppData\Local\Temp\verge-discover.log", notes.join("\n"));
    None
}

fn mihomo_pipes() -> Vec<String> {
    #[cfg(windows)]
    {
        let mut names = Vec::new();
        let mut note = String::new();
        let root = r"\\.\pipe\";
        match std::fs::read_dir(root) {
            Ok(entries) => {
                let mut all = 0usize;
                for entry in entries.flatten() {
                    all += 1;
                    let name = entry.file_name().to_string_lossy().to_string();
                    if name.starts_with("verge-mihomo") {
                        names.push(format!(r"\\.\pipe\{name}"));
                    }
                }
                note = format!("entries {all} matched {}", names.len());
            }
            Err(err) => note = format!("readdir {err}"),
        }
        let _ = std::fs::write(r"C:\Users\admin\AppData\Local\Temp\verge-pipes.log", &note);
        names.sort_by_key(|pipe| if pipe.contains("production") { 0 } else { 1 });
        return names;
    }
    #[cfg(not(windows))]
    Vec::new()
}

async fn pipe_http(pipe: &str, secret: &str, method: &str, path: &str, body: Option<Vec<u8>>) -> Result<(u16, Vec<u8>)> {
    let pipe = pipe.to_string();
    let secret = secret.to_string();
    let method = method.to_string();
    let path = path.to_string();
    match tokio::task::spawn_blocking(move || pipe_http_blocking(&pipe, &secret, &method, &path, body)).await {
        Ok(result) => result,
        Err(_) => anyhow::bail!("内核请求被中断"),
    }
}

fn pipe_http_blocking(pipe: &str, secret: &str, method: &str, path: &str, body: Option<Vec<u8>>) -> Result<(u16, Vec<u8>)> {
    #[cfg(windows)]
    {
        use std::io::{Read, Write};
        let mut file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(pipe)
            .with_context(|| format!("无法连接内核 {pipe}"))?;
        let request = http_bytes(method, path, secret, body.as_deref());
        file.write_all(&request).context("写入内核请求失败")?;
        let _ = file.flush();
        let mut buf = Vec::new();
        file.read_to_end(&mut buf).context("读取内核响应失败")?;
        return try_parse_http(&buf).context("内核不完整响应");
    }
    #[cfg(not(windows))]
    {
        let _ = (pipe, secret, method, path, body);
        anyhow::bail!("当前系统没有命名管道")
    }
}


fn http_bytes(method: &str, path: &str, secret: &str, body: Option<&[u8]>) -> Vec<u8> {
    let mut head = format!("{method} {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n");
    if !secret.is_empty() {
        head.push_str(&format!("Authorization: Bearer {secret}\r\n"));
    }
    if let Some(body) = body {
        head.push_str("Content-Type: application/json\r\n");
        head.push_str(&format!("Content-Length: {}\r\n", body.len()));
    }
    head.push_str("\r\n");
    let mut bytes = head.into_bytes();
    if let Some(body) = body {
        bytes.extend_from_slice(body);
    }
    bytes
}

fn try_parse_http(buf: &[u8]) -> Option<(u16, Vec<u8>)> {
    let sep = buf.windows(4).position(|item| item == b"\r\n\r\n")?;
    let header = std::str::from_utf8(buf.get(..sep)?).ok()?;
    let mut lines = header.split("\r\n");
    let status = lines.next()?.split_whitespace().nth(1)?.parse::<u16>().ok()?;
    let mut length = None;
    let mut chunked = false;
    for line in lines {
        let lower = line.to_ascii_lowercase();
        if let Some(value) = lower.strip_prefix("content-length:") {
            length = value.trim().parse::<usize>().ok();
        } else if lower.starts_with("transfer-encoding:") && lower.contains("chunked") {
            chunked = true;
        }
    }
    let rest = buf.get(sep + 4..)?;
    if chunked {
        return decode_chunks(rest).map(|body| (status, body));
    }
    if let Some(length) = length {
        return rest.get(..length).map(|body| (status, body.to_vec()));
    }
    if rest.is_empty() {
        return None;
    }
    Some((status, rest.to_vec()))
}

fn decode_chunks(mut input: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    loop {
        let line_end = input.windows(2).position(|item| item == b"\r\n")?;
        let size_text = std::str::from_utf8(input.get(..line_end)?).ok()?.split(';').next()?.trim();
        let size = usize::from_str_radix(size_text, 16).ok()?;
        input = input.get(line_end + 2..)?;
        if size == 0 {
            return Some(out);
        }
        if input.len() < size + 2 {
            return None;
        }
        out.extend_from_slice(input.get(..size)?);
        input = input.get(size..)?;
        if !input.starts_with(b"\r\n") {
            return None;
        }
        input = input.get(2..)?;
    }
}

fn is_policy(kind: &str) -> bool {
    matches!(kind, "Selector" | "URLTest" | "Fallback" | "LoadBalance" | "Relay" | "Compatible")
}

fn json_text(body: &Json, key: &str) -> String { body[key].as_str().unwrap_or("").to_string() }

fn normalize_controller(raw: &str) -> String {
    let raw = raw.trim().trim_end_matches('/');
    let raw = raw.trim_start_matches("https://").trim_start_matches("http://");
    if raw.is_empty() { "127.0.0.1:9097".into() } else { raw.into() }
}

fn encode(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(byte as char),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

fn friendly(error: &anyhow::Error) -> String {
    let text = format!("{error}");
    if text.contains("Connection refused") || text.contains("error sending request") || text.contains("tcp connect error") {
        return "代理服务未运行".into();
    }
    text
}
fn parse_groups(body: &Json, mode: &str) -> Vec<ProxyGroup> {
    let Some(proxies) = body["proxies"].as_object() else { return Vec::new(); };
    let mut names = proxies.iter().filter_map(|(name, item)| {
        let kind = item["type"].as_str().unwrap_or("");
        if !is_policy(kind) { return None; }
        if mode == "global" { (name == "GLOBAL").then_some(name.clone()) } else if name == "GLOBAL" { None } else { Some(name.clone()) }
    }).collect::<Vec<_>>();
    names.sort();
    names.into_iter().map(|name| {
        let item = &proxies[&name];
        let nodes = item["all"].as_array().map(|list| list.iter().filter_map(|entry| entry.as_str().map(|text| text.to_string())).map(|node_name| {
            let node = proxies.get(&node_name);
            ProxyNode {
                name: node_name,
                kind: node.and_then(|item| item["type"].as_str()).unwrap_or("").to_string(),
                udp: node.and_then(|item| item["udp"].as_bool()).unwrap_or(false),
                delay: node.and_then(|item| item["history"].as_array()).and_then(|history| history.last()).and_then(|entry| entry["delay"].as_i64()),
            }
        }).collect()).unwrap_or_default();
        ProxyGroup {
            kind: item["type"].as_str().unwrap_or("").to_string(),
            now: item["now"].as_str().unwrap_or("").to_string(),
            icon: item["icon"].as_str().unwrap_or("").to_string(),
            name,
            nodes,
        }
    }).collect()
}

fn parse_providers(body: &Json) -> Vec<ProviderInfo> {
    let mut list = body["providers"].as_object().map(|map| map.iter().map(|(name, item)| ProviderInfo {
        name: name.clone(),
        vehicle: item["vehicleType"].as_str().unwrap_or("").to_string(),
        behavior: item["behavior"].as_str().unwrap_or("").to_string(),
        count: item["ruleCount"].as_u64().or_else(|| item["proxies"].as_array().map(|list| list.len() as u64)).unwrap_or(0),
        updated: item["updatedAt"].as_str().unwrap_or("").to_string(),
    }).collect::<Vec<_>>()).unwrap_or_default();
    list.sort_by(|left, right| left.name.cmp(&right.name));
    list
}

fn parse_rules(body: &Json) -> Vec<RuleRow> {
    body["rules"].as_array().map(|list| list.iter().map(|item| RuleRow {
        kind: item["type"].as_str().unwrap_or("").to_string(),
        payload: item["payload"].as_str().unwrap_or("").to_string(),
        proxy: item["proxy"].as_str().unwrap_or("").to_string(),
    }).collect()).unwrap_or_default()
}

fn json_scalar(value: &Json) -> String {
    if let Some(text) = value.as_str() {
        return text.to_string();
    }
    if let Some(number) = value.as_u64() {
        return number.to_string();
    }
    if let Some(number) = value.as_i64() {
        return number.to_string();
    }
    String::new()
}

fn join_host(name: &str, port: &str) -> String {
    if name.is_empty() { return String::new(); }
    if port.is_empty() { name.to_string() } else { format!("{name}:{port}") }
}

fn parse_connections(body: &Json) -> Vec<ConnectionRow> {
    body["connections"].as_array().map(|list| list.iter().map(|item| {
        let meta = &item["metadata"];
        let port = json_scalar(&meta["destinationPort"]);
        let host_name = meta["host"].as_str().filter(|text| !text.is_empty())
            .or_else(|| meta["destinationIP"].as_str().filter(|text| !text.is_empty()))
            .or_else(|| meta["remoteDestination"].as_str().filter(|text| !text.is_empty()))
            .unwrap_or("");
        let destination = if meta["destinationIP"].as_str().is_some_and(|text| !text.is_empty()) {
            join_host(meta["destinationIP"].as_str().unwrap_or(""), &port)
        } else {
            join_host(meta["remoteDestination"].as_str().unwrap_or(""), &port)
        };
        let chains = item["chains"].as_array().map(|list| list.iter().filter_map(|entry| entry.as_str()).collect::<Vec<_>>().join(" -> ")).unwrap_or_default();
        let rule = item["rule"].as_str().unwrap_or("");
        let payload = item["rulePayload"].as_str().unwrap_or("");
        let rule = if rule.is_empty() { String::new() } else if payload.is_empty() { rule.to_string() } else { format!("{rule}({payload})") };
        ConnectionRow {
            id: item["id"].as_str().unwrap_or("").to_string(),
            host: join_host(host_name, &port),
            process: meta["process"].as_str().filter(|text| !text.is_empty()).or_else(|| meta["processPath"].as_str()).unwrap_or("").to_string(),
            network: meta["network"].as_str().unwrap_or("").to_string(),
            kind: meta["type"].as_str().unwrap_or("").to_string(),
            rule,
            chains,
            upload: item["upload"].as_u64().unwrap_or(0),
            download: item["download"].as_u64().unwrap_or(0),
            upload_speed: 0,
            download_speed: 0,
            source: join_host(&json_scalar(&meta["sourceIP"]), &json_scalar(&meta["sourcePort"])),
            destination,
            start: item["start"].as_str().unwrap_or("").to_string(),
        }
    }).collect()).unwrap_or_default()
}


fn unlock_row(item: &clash_verge_media_unlock::UnlockItem) -> UnlockRow {
    UnlockRow {
        name: item.name.clone(),
        status: item.status.clone(),
        region: item.region.clone().unwrap_or_default(),
        time: item.check_time.clone().unwrap_or_default(),
    }
}

async fn stream_pipe(
    pipe: &str,
    secret: &str,
    path: &str,
    tx: &std::sync::mpsc::Sender<Event>,
    on_text: &mut impl FnMut(&str, &std::sync::mpsc::Sender<Event>),
) {
    let (line_tx, mut line_rx) = tokio::sync::mpsc::unbounded_channel();
    let pipe = pipe.to_string();
    let secret = secret.to_string();
    let path = path.to_string();
    let reader = tokio::task::spawn_blocking(move || stream_pipe_blocking(&pipe, &secret, &path, line_tx));
    while let Some(text) = line_rx.recv().await {
        on_text(&text, tx);
    }
    let _ = reader.await;
}

fn stream_pipe_blocking(pipe: &str, secret: &str, path: &str, line_tx: tokio::sync::mpsc::UnboundedSender<String>) {
    #[cfg(windows)]
    {
        use std::io::{Read, Write};
        let Ok(mut file) = std::fs::OpenOptions::new().read(true).write(true).open(pipe) else { return };
        let request = http_bytes("GET", path, secret, None);
        if file.write_all(&request).is_err() {
            return;
        }
        let _ = file.flush();
        let mut buf = Vec::new();
        let mut tmp = [0_u8; 8192];
        let mut header = true;
        loop {
            let read = match file.read(&mut tmp) {
                Ok(0) | Err(_) => break,
                Ok(n) => n,
            };
            buf.extend_from_slice(&tmp[..read]);
            if header {
                if let Some(sep) = buf.windows(4).position(|item| item == b"\r\n\r\n") {
                    buf.drain(..sep + 4);
                    header = false;
                } else if buf.len() > 65_536 {
                    break;
                } else {
                    continue;
                }
            }
            loop {
                match take_chunk(&mut buf) {
                    Chunk::NeedMore => break,
                    Chunk::Done => return,
                    Chunk::Data(data) => {
                        if let Ok(text) = String::from_utf8(data) {
                            let text = text.trim();
                            if text.is_empty() {
                                continue;
                            }
                            if line_tx.send(text.to_string()).is_err() {
                                return;
                            }
                        }
                    }
                }
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (pipe, secret, path, line_tx);
    }
}


enum Chunk {
    NeedMore,
    Done,
    Data(Vec<u8>),
}

fn take_chunk(buf: &mut Vec<u8>) -> Chunk {
    let Some(line_end) = buf.windows(2).position(|item| item == b"\r\n") else {
        return Chunk::NeedMore;
    };
    let Ok(size_line) = std::str::from_utf8(&buf[..line_end]) else {
        return Chunk::Done;
    };
    let Some(size_text) = size_line.split(';').next() else {
        return Chunk::Done;
    };
    let Ok(size) = usize::from_str_radix(size_text.trim(), 16) else {
        return Chunk::NeedMore;
    };
    if buf.len() < line_end + 2 + size + 2 {
        return Chunk::NeedMore;
    }
    let start = line_end + 2;
    let data = buf[start..start + size].to_vec();
    buf.drain(..start + size + 2);
    if size == 0 { Chunk::Done } else { Chunk::Data(data) }
}

async fn stream_traffic(watch: tokio::sync::watch::Receiver<LiveTarget>, tx: std::sync::mpsc::Sender<Event>) {
    stream_socket(watch, tx, "traffic", |text, tx| {
        if let Ok(body) = serde_json::from_str::<Json>(text) {
            let _ = tx.send(Event::Traffic { up: body["up"].as_u64().unwrap_or(0), down: body["down"].as_u64().unwrap_or(0) });
        }
    }).await;
}

async fn stream_memory(watch: tokio::sync::watch::Receiver<LiveTarget>, tx: std::sync::mpsc::Sender<Event>) {
    stream_socket(watch, tx, "memory", |text, tx| {
        if let Ok(body) = serde_json::from_str::<Json>(text) {
            let _ = tx.send(Event::Memory(body["inuse"].as_u64().unwrap_or(0)));
        }
    }).await;
}

async fn stream_logs(watch: tokio::sync::watch::Receiver<LiveTarget>, tx: std::sync::mpsc::Sender<Event>) {
    stream_socket(watch, tx, "logs", |text, tx| {
        if let Ok(body) = serde_json::from_str::<Json>(text) {
            let _ = tx.send(Event::Log(LogLine { level: body["type"].as_str().unwrap_or("info").to_string(), payload: body["payload"].as_str().unwrap_or("").to_string() }));
        }
    }).await;
}

async fn stream_socket(mut watch: tokio::sync::watch::Receiver<LiveTarget>, tx: std::sync::mpsc::Sender<Event>, kind: &str, mut on_text: impl FnMut(&str, &std::sync::mpsc::Sender<Event>)) {
    loop {
        let target = watch.borrow().clone();
        if target.controller.is_empty() && target.pipe.is_empty() {
            tokio::time::sleep(Duration::from_secs(1)).await;
            continue;
        }
        if !target.pipe.is_empty() {
            let path = if kind == "logs" {
                format!("/logs?level={}", encode(&target.log_level))
            } else {
                format!("/{kind}")
            };
            tokio::select! {
                _ = stream_pipe(&target.pipe, &target.secret, &path, &tx, &mut on_text) => {}
                changed = watch.changed() => { if changed.is_err() { return; } }
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
            continue;
        }
        let level = if kind == "logs" { format!("&level={}", target.log_level) } else { String::new() };
        let url = format!("ws://{}/{}?token={}{}", target.controller, kind, encode(&target.secret), level);
        match connect_async(&url).await {
            Ok((mut socket, _)) => loop {
                tokio::select! {
                    changed = watch.changed() => { if changed.is_err() { return; } break; }
                    message = socket.next() => {
                        match message {
                            Some(Ok(message)) => { if let Ok(text) = message.into_text() { on_text(&text.to_string(), &tx); } }
                            _ => break,
                        }
                    }
                }
            },
            Err(_) => tokio::time::sleep(Duration::from_secs(2)).await,
        }
    }
}

fn system_proxy_enabled() -> Option<bool> {
    #[cfg(windows)]
    {
        let hkcu = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
        let Ok(key) = hkcu.open_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Internet Settings") else { return None; };
        let Ok(enabled) = key.get_value::<u32, _>("ProxyEnable") else { return None; };
        return Some(enabled != 0);
    }
    #[cfg(not(windows))]
    None
}

fn set_system_proxy(on: bool, port: u16, bypass: &str) -> Result<()> {
    #[cfg(windows)]
    {
        let hkcu = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
        let (key, _) = hkcu.create_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Internet Settings").context("无法修改系统代理")?;
        key.set_value("ProxyEnable", &if on { 1u32 } else { 0u32 }).context("无法修改系统代理")?;
        if on {
            key.set_value("ProxyServer", &format!("127.0.0.1:{port}")).context("无法修改系统代理")?;
            key.set_value("ProxyOverride", &bypass).context("无法修改系统代理")?;
        }
        refresh_internet_settings();
        return Ok(());
    }
    #[cfg(not(windows))]
    { let _ = (on, port, bypass); anyhow::bail!("请在系统设置中修改代理"); }
}

#[cfg(windows)]
fn refresh_internet_settings() {
    #[link(name = "wininet")]
    unsafe extern "system" {
        fn InternetSetOptionW(handle: *mut core::ffi::c_void, option: u32, buffer: *mut core::ffi::c_void, length: u32) -> i32;
    }
    unsafe {
        InternetSetOptionW(std::ptr::null_mut(), 39, std::ptr::null_mut(), 0);
        InternetSetOptionW(std::ptr::null_mut(), 37, std::ptr::null_mut(), 0);
    }
}

fn set_auto_launch(on: bool) -> Result<()> {
    #[cfg(windows)]
    {
        let hkcu = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
        let (key, _) = hkcu.create_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Run").context("无法修改开机自启")?;
        if on {
            let exe = std::env::current_exe().context("无法定位程序")?;
            key.set_value("Clash Verge", &exe.display().to_string()).context("无法修改开机自启")?;
        } else {
            let _ = key.delete_value("Clash Verge");
        }
        return Ok(());
    }
    #[cfg(not(windows))]
    { let _ = on; anyhow::bail!("请在系统设置中修改开机自启"); }
}


fn command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut command = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW still allocates a console. Windows Terminal, as the
        // default host, flashes a window for that. DETACHED_PROCESS skips the
        // console entirely; CREATE_NO_WINDOW is ignored beside it.
        command.creation_flags(0x08000000 | 0x00000008);
    }
    command
}

fn service_state() -> (bool, bool) {
    #[cfg(windows)]
    {
        return service_state_scm();
    }
    #[cfg(not(windows))]
    (false, false)
}

#[cfg(windows)]
fn service_state_scm() -> (bool, bool) {
    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn OpenSCManagerW(machine: *const u16, database: *const u16, access: u32) -> *mut core::ffi::c_void;
        fn OpenServiceW(scm: *mut core::ffi::c_void, name: *const u16, access: u32) -> *mut core::ffi::c_void;
        fn QueryServiceStatus(service: *mut core::ffi::c_void, status: *mut ServiceStatus) -> i32;
        fn CloseServiceHandle(handle: *mut core::ffi::c_void) -> i32;
    }
    #[repr(C)]
    struct ServiceStatus {
        service_type: u32,
        current_state: u32,
        controls_accepted: u32,
        win32_exit_code: u32,
        service_specific_exit_code: u32,
        check_point: u32,
        wait_hint: u32,
    }
    const SC_MANAGER_CONNECT: u32 = 0x0001;
    const SERVICE_QUERY_STATUS: u32 = 0x0004;
    const SERVICE_STOPPED: u32 = 0x00000001;
    const SERVICE_STOP_PENDING: u32 = 0x00000003;
    const SERVICE_RUNNING: u32 = 0x00000004;

    unsafe {
        let scm = OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_CONNECT);
        if scm.is_null() {
            return (false, false);
        }
        let mut installed = false;
        let mut running = false;
        for name in ["clash-verge-service", "ClashVergeService", "clash_verge_service"] {
            let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
            let service = OpenServiceW(scm, wide.as_ptr(), SERVICE_QUERY_STATUS);
            if service.is_null() {
                continue;
            }
            installed = true;
            let mut status = ServiceStatus {
                service_type: 0,
                current_state: 0,
                controls_accepted: 0,
                win32_exit_code: 0,
                service_specific_exit_code: 0,
                check_point: 0,
                wait_hint: 0,
            };
            if QueryServiceStatus(service, &mut status) != 0
                && matches!(status.current_state, SERVICE_STOPPED | SERVICE_STOP_PENDING | SERVICE_RUNNING)
            {
                running = status.current_state == SERVICE_RUNNING;
                CloseServiceHandle(service);
                break;
            }
            CloseServiceHandle(service);
        }
        CloseServiceHandle(scm);
        (installed, running)
    }
}


fn install_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    for key in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Some(programs) = std::env::var_os(key) {
            let programs = PathBuf::from(programs);
            dirs.push(programs.join("Clash Verge"));
            dirs.push(programs.join("Clash Verge").join("resources"));
            dirs.push(programs.join("Clash Verge Rev"));
            dirs.push(programs.join("Clash Verge Rev").join("resources"));
        }
    }
    #[cfg(windows)]
    {
        use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
        for hive in [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER] {
            for sub in [
                r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
                r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
            ] {
                let Ok(key) = winreg::RegKey::predef(hive).open_subkey(sub) else { continue };
                for name in key.enum_keys().filter_map(Result::ok) {
                    let Ok(app) = key.open_subkey(&name) else { continue };
                    let display: String = app.get_value("DisplayName").unwrap_or_default();
                    if !display.to_ascii_lowercase().contains("clash verge") {
                        continue;
                    }
                    for field in ["InstallLocation", "DisplayIcon"] {
                        let Ok(raw) = app.get_value::<String, _>(field) else { continue };
                        let raw = raw.trim().trim_matches(|ch: char| ch == '"' || ch == '\'').trim();
                        if raw.is_empty() {
                            continue;
                        }
                        let path = PathBuf::from(raw);
                        let dir = if path.extension().is_some() {
                            path.parent().map(Path::to_path_buf)
                        } else {
                            Some(path)
                        };
                        if let Some(dir) = dir {
                            dirs.push(dir.join("resources"));
                            dirs.push(dir);
                        }
                    }
                }
            }
        }
    }
    dirs
}

fn find_tool(name: &str) -> Option<std::path::PathBuf> {
    let mut dirs = Vec::new();
    if let Some(dir) = service_binary_dir() {
        dirs.push(dir);
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            dirs.push(parent.to_path_buf());
            dirs.push(parent.join("resources"));
            if let Some(grand) = parent.parent() { dirs.push(grand.join("resources")); }
        }
    }
    dirs.extend(install_dirs());
    dirs.into_iter().map(|dir| dir.join(name)).find(|path| path.is_file())
}

#[cfg(windows)]
fn service_binary_dir() -> Option<PathBuf> {
    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn OpenSCManagerW(machine: *const u16, database: *const u16, access: u32) -> *mut core::ffi::c_void;
        fn OpenServiceW(scm: *mut core::ffi::c_void, name: *const u16, access: u32) -> *mut core::ffi::c_void;
        fn QueryServiceConfigW(service: *mut core::ffi::c_void, config: *mut u8, size: u32, needed: *mut u32) -> i32;
        fn CloseServiceHandle(handle: *mut core::ffi::c_void) -> i32;
    }
    #[repr(C)]
    struct QueryServiceConfig {
        service_type: u32,
        start_type: u32,
        error_control: u32,
        binary_path: *const u16,
        load_order_group: *const u16,
        tag_id: u32,
        dependencies: *const u16,
        start_name: *const u16,
        display_name: *const u16,
    }
    const SC_MANAGER_CONNECT: u32 = 0x0001;
    const SERVICE_QUERY_CONFIG: u32 = 0x0001;
    unsafe {
        let scm = OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_CONNECT);
        if scm.is_null() {
            return None;
        }
        let mut found = None;
        for name in ["clash_verge_service", "clash-verge-service", "ClashVergeService"] {
            let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
            let service = OpenServiceW(scm, wide.as_ptr(), SERVICE_QUERY_CONFIG);
            if service.is_null() {
                continue;
            }
            let mut needed = 0u32;
            QueryServiceConfigW(service, std::ptr::null_mut(), 0, &mut needed);
            if needed > 0 {
                let mut buf = vec![0u8; needed as usize];
                if QueryServiceConfigW(service, buf.as_mut_ptr(), needed, &mut needed) != 0 {
                    let config = &*(buf.as_ptr() as *const QueryServiceConfig);
                    if !config.binary_path.is_null() {
                        let mut len = 0usize;
                        while *config.binary_path.add(len) != 0 { len += 1; }
                        let raw = String::from_utf16_lossy(std::slice::from_raw_parts(config.binary_path, len));
                        let raw = raw.trim().trim_matches('"').trim();
                        let path = PathBuf::from(raw);
                        found = path.parent().map(Path::to_path_buf);
                    }
                }
            }
            CloseServiceHandle(service);
            if found.is_some() { break; }
        }
        CloseServiceHandle(scm);
        found
    }
}

#[cfg(not(windows))]
fn service_binary_dir() -> Option<PathBuf> { None }

fn open_path(path: &Path) -> Result<()> {
    #[cfg(windows)]
    { std::process::Command::new("explorer").arg(path).spawn().context("无法打开目录")?; return Ok(()); }
    #[cfg(target_os = "macos")]
    { std::process::Command::new("open").arg(path).spawn().context("无法打开目录")?; return Ok(()); }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    { std::process::Command::new("xdg-open").arg(path).spawn().context("无法打开目录")?; Ok(()) }
}

pub fn open_url(url: &str) {
    #[cfg(windows)]
    {
        // ShellExecute does not start cmd.exe, so no console host is created.
        let file: Vec<u16> = url.encode_utf16().chain(std::iter::once(0)).collect();
        let op: Vec<u16> = "open".encode_utf16().chain(std::iter::once(0)).collect();
        #[link(name = "shell32")]
        unsafe extern "system" {
            fn ShellExecuteW(hwnd: *mut core::ffi::c_void, operation: *const u16, file: *const u16, params: *const u16, dir: *const u16, show: i32) -> isize;
        }
        unsafe { ShellExecuteW(std::ptr::null_mut(), op.as_ptr(), file.as_ptr(), std::ptr::null(), std::ptr::null(), 1); }
    }
    #[cfg(target_os = "macos")]
    { let _ = std::process::Command::new("open").arg(url).spawn(); }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    { let _ = std::process::Command::new("xdg-open").arg(url).spawn(); }
}

fn run_service_tool(install: bool) -> Result<()> {
    let name = if install { "clash-verge-service-install.exe" } else { "clash-verge-service-uninstall.exe" };
    let tool = find_tool(name).context("没有找到服务安装程序")?;
    if !install {
        command(&tool).spawn().context("无法启动服务程序")?;
        return Ok(());
    }
    let core = find_core_binary("verge-mihomo").context("没有找到可用的内核")?;
    let core_name = core.file_name().and_then(|item| item.to_str()).unwrap_or("verge-mihomo.exe");
    let output = command(&tool)
        .arg("--prepare-install")
        .arg("--prompt")
        .arg("安装 Clash Verge 服务")
        .arg("--core")
        .arg(core_name)
        .arg(&core)
        .output()
        .context("无法启动服务程序")?;
    if output.status.success() {
        return Ok(());
    }
    let detail = String::from_utf8_lossy(&output.stderr);
    let detail = detail.trim();
    if detail.is_empty() {
        anyhow::bail!("服务安装失败");
    }
    anyhow::bail!("{detail}");
}

fn apply_live(snap: &mut Snapshot, live: LiveDump, service_running: bool) {
    snap.groups = live.groups;
    snap.providers = live.providers;
    snap.rule_providers = live.rule_providers;
    snap.rules = live.rules;
    snap.connections = live.connections;
    snap.upload_total = live.upload_total;
    snap.download_total = live.download_total;
    snap.core_ok = true;
    snap.core_message = if service_running { "服务模式".into() } else { "用户模式".into() };
    snap.verge.mode = live.mode;
    snap.verge.mixed_port = live.mixed_port;
    snap.verge.allow_lan = live.allow_lan;
    snap.verge.ipv6 = live.ipv6;
    snap.verge.log_level = live.log_level.clone();
    snap.verge.tun = live.tun;
    snap.verge.version = live.version;
}

impl Backend {
    async fn boot_core(&mut self, snap: &mut Snapshot, verge: &VergeView, service_running: bool) {
        // The service already owns the core. Spawning another console process
        // just to probe a dead port flashes a terminal and fights the service.
        if service_running {
            snap.core_ok = false;
            snap.core_message = "内核没有响应".into();
            return;
        }
        match self.ensure_core(verge) {
            Ensure::Spawned => {
                tokio::time::sleep(Duration::from_millis(800)).await;
                match self.pull_live(verge).await {
                    Ok(live) => apply_live(snap, live, service_running),
                    Err(_) => {
                        snap.core_ok = false;
                        snap.core_message = "正在启动".into();
                    }
                }
            }
            Ensure::Pending(message) => {
                snap.core_ok = false;
                snap.core_message = message;
            }
        }
    }

    fn ensure_core(&mut self, verge: &VergeView) -> Ensure {
        if !controller_is_local(&self.controller) {
            return Ensure::Pending("代理服务未运行".into());
        }
        if let Some(child) = self.core.as_mut() {
            match child.try_wait() {
                Ok(None) => {
                    let started = self.core_since.unwrap_or_else(Instant::now);
                    if started.elapsed() > Duration::from_secs(12) {
                        return Ensure::Pending("内核没有响应".into());
                    }
                    return Ensure::Pending("正在启动".into());
                }
                _ => {
                    self.core = None;
                    self.core_since = None;
                }
            }
        }
        if let Some(at) = self.core_attempt
            && at.elapsed() < Duration::from_secs(8)
        {
            let note = if self.core_note.is_empty() { "正在启动".into() } else { self.core_note.clone() };
            return Ensure::Pending(note);
        }
        self.core_attempt = Some(Instant::now());
        let Some(bin) = find_core_binary(&verge.clash_core) else {
            self.core_note = "没有找到可用的内核".into();
            return Ensure::Pending(self.core_note.clone());
        };
        let config = match self.store.launch_config(verge) {
            Ok(path) => path,
            Err(_) => {
                self.core_note = "还没有可用的配置".into();
                return Ensure::Pending(self.core_note.clone());
            }
        };
        match spawn_core(&bin, &self.store.home, &config) {
            Ok(child) => {
                self.core = Some(child);
                self.core_since = Some(Instant::now());
                self.core_note = "正在启动".into();
                Ensure::Spawned
            }
            Err(_) => {
                self.core_note = "内核启动失败".into();
                Ensure::Pending(self.core_note.clone())
            }
        }
    }
}

enum Ensure {
    Spawned,
    Pending(String),
}

fn controller_is_local(controller: &str) -> bool {
    let host = controller.split(':').next().unwrap_or("").trim_start_matches('[').trim_end_matches(']');
    matches!(host, "127.0.0.1" | "localhost" | "0.0.0.0" | "::1" | "")
}

fn core_unreachable(error: &anyhow::Error) -> bool {
    let text = format!("{error:#}").to_ascii_lowercase();
    text.contains("connection refused")
        || text.contains("error sending request")
        || text.contains("tcp connect")
        || text.contains("timed out")
        || text.contains("os error 10061")
        || text.contains("os error 10054")
        || text.contains("actively refused")
}

fn find_core_binary(preferred: &str) -> Option<PathBuf> {
    let names = core_file_names(preferred);
    let mut dirs = Vec::new();
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let mut cursor = dir.to_path_buf();
        for _ in 0..5 {
            dirs.push(cursor.clone());
            dirs.push(cursor.join("resources"));
            dirs.push(cursor.join("src-tauri").join("target").join("debug"));
            dirs.push(cursor.join("src-tauri").join("target").join("release"));
            dirs.push(cursor.join("src-tauri").join("sidecar"));
            dirs.push(cursor.join("target").join("debug"));
            dirs.push(cursor.join("target").join("release"));
            if !cursor.pop() {
                break;
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        dirs.push(cwd.join("src-tauri").join("target").join("debug"));
        dirs.push(cwd.join("src-tauri").join("target").join("release"));
        dirs.push(cwd.join("src-tauri").join("sidecar"));
        dirs.push(cwd.join("target").join("debug"));
        dirs.push(cwd.join("target").join("release"));
    }
    dirs.push(crate::store::app_home());
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        let local = PathBuf::from(local);
        dirs.push(local.join("Programs").join("Clash Verge"));
        dirs.push(local.join("Clash Verge"));
    }
    dirs.extend(install_dirs());
    for dir in dirs {
        for name in &names {
            let path = dir.join(name);
            if path.is_file() {
                return Some(path);
            }
        }
    }
    None
}

fn core_file_names(preferred: &str) -> Vec<String> {
    let mut bases = Vec::new();
    for name in [preferred, "verge-mihomo", "mihomo"] {
        if !name.is_empty() && !bases.contains(&name.to_string()) {
            bases.push(name.to_string());
        }
    }
    let suffix = if cfg!(windows) {
        match std::env::consts::ARCH {
            "aarch64" => "aarch64-pc-windows-msvc.exe",
            _ => "x86_64-pc-windows-msvc.exe",
        }
    } else if cfg!(target_os = "macos") {
        match std::env::consts::ARCH {
            "aarch64" => "aarch64-apple-darwin",
            _ => "x86_64-apple-darwin",
        }
    } else {
        match std::env::consts::ARCH {
            "aarch64" => "aarch64-unknown-linux-gnu",
            _ => "x86_64-unknown-linux-gnu",
        }
    };
    let mut names = Vec::new();
    for base in bases {
        if cfg!(windows) {
            names.push(format!("{base}.exe"));
        } else {
            names.push(base.clone());
        }
        names.push(format!("{base}-{suffix}"));
    }
    names
}

fn spawn_core(bin: &Path, home: &Path, config: &Path) -> std::io::Result<Child> {
    command(bin)
        .arg("-d")
        .arg(home)
        .arg("-f")
        .arg(config)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
}

async fn newer_release(client: &Client) -> Option<String> {
    let response = client
        .get("https://api.github.com/repos/clash-verge-rev/clash-verge-rev/releases/latest")
        .header("User-Agent", "Clash-Verge")
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .ok()?;
    if !response.status().is_success() {
        return None;
    }
    let body: Json = response.json().await.ok()?;
    let tag = body["tag_name"].as_str()?;
    let url = body["html_url"].as_str().unwrap_or("https://github.com/clash-verge-rev/clash-verge-rev/releases/latest");
    version_is_newer(tag, "2.5.9").then(|| url.to_string())
}

fn version_is_newer(tag: &str, current: &str) -> bool {
    let parse = |text: &str| {
        text.trim()
            .trim_start_matches('v')
            .split(|ch: char| !ch.is_ascii_digit())
            .filter(|part| !part.is_empty())
            .map(|part| part.parse::<u64>().unwrap_or(0))
            .collect::<Vec<_>>()
    };
    parse(tag) > parse(current)
}


