use std::collections::HashMap;
use std::io::{Read, Write};
use std::sync::{Mutex, OnceLock};
use std::time::SystemTime;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant, UNIX_EPOCH};

use anyhow::{Context as _, Result};
use futures_util::StreamExt as _;
use reqwest::header::AUTHORIZATION;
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

#[derive(Default)]
struct FetchNote {
    home: Option<String>,
    interval: Option<u64>,
}

struct Effect {
    notice: Option<String>,
    delays: HashMap<String, i64>,
    site: Option<(String, String)>,
    ip: Option<IpInfo>,
    unlocks: Option<Vec<UnlockRow>>,
    unlock_item: Option<UnlockRow>,
    viewer: Option<(String, String, Option<String>)>,
    webdav: Option<Vec<String>>,
    window: Option<String>,
    ifaces: Option<Vec<NetIface>>,
    update: Option<String>,
    update_asset: Option<String>,
    dns_prompt: Option<String>,
}

impl Effect {
    fn none() -> Self {
        Self { notice: None, delays: HashMap::new(), site: None, ip: None, unlocks: None, unlock_item: None, viewer: None, webdav: None, window: None, ifaces: None, update: None, update_asset: None, dns_prompt: None }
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
    logs_cleaned: bool,
    pipe: String,
    hotkeys: tokio::sync::watch::Sender<Vec<String>>,
    tray: tokio::sync::watch::Sender<crate::tray::TraySnap>,
    hotkey_stamp: String,
    profile_attempts: HashMap<String, i64>,
    profile_tick: Instant,
    backup_tick: Instant,
    guard_tick: Instant,
    bootstrapped: bool,
    os_proxy_synced: bool,
    runtime_generated: bool,
    prefer_sidecar: bool,
    update_asset: String,
    update_cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
    service_session: Option<crate::elevate::ServiceSession>,
    live_cache: Option<LiveDump>,
    rules_tick: Option<Instant>,
}


fn quick_refresh(cmd: &Cmd) -> bool {
    matches!(
        cmd,
        Cmd::SetMode(_)
            | Cmd::SetSystemProxy(_)
            | Cmd::SetTun(_)
            | Cmd::SetAllowLan(_)
            | Cmd::SetIpv6(_)
            | Cmd::SetLogLevel(_)
            | Cmd::SetMixedPort(_)
            | Cmd::SetTheme(_)
            | Cmd::SetLanguage(_)
            | Cmd::SetCollapse(_)
            | Cmd::SetAutoLaunch(_)
            | Cmd::SetSilentStart(_)
            | Cmd::SetTrafficGraph(_)
            | Cmd::SetAutoCheckUpdate(_)
            | Cmd::SetHomeCard { .. }
            | Cmd::SetLatencyUrl(_)
            | Cmd::SetBypass(_)
            | Cmd::PatchVergeBool { .. }
            | Cmd::PatchVergeText { .. }
            | Cmd::PatchVergeNumber { .. }
            | Cmd::PatchVergeLines { .. }
            | Cmd::PatchClashBool { .. }
            | Cmd::SetSocks { .. }
            | Cmd::SetHttp { .. }
            | Cmd::SetRedir { .. }
            | Cmd::SetTproxy { .. }
            | Cmd::SaveTun(_)
            | Cmd::RunHotkey(_)
    )
}

pub fn spawn() -> (std::sync::mpsc::Sender<Work>, std::sync::mpsc::Receiver<Event>) {
    let (cmd_tx, cmd_rx) = std::sync::mpsc::channel();
    let (event_tx, event_rx) = std::sync::mpsc::channel();
    let hotkeys = crate::hotkey::start(cmd_tx.clone());
    let tray = crate::tray::start(cmd_tx.clone());
    std::thread::Builder::new().name("verge-backend".into()).spawn(move || {
        let runtime = tokio::runtime::Builder::new_multi_thread().enable_all().build().expect("runtime");
        runtime.block_on(run(cmd_rx, event_tx, hotkeys, tray));
    }).expect("backend thread");
    (cmd_tx, event_rx)
}

async fn run(cmd_rx: std::sync::mpsc::Receiver<Work>, event_tx: std::sync::mpsc::Sender<Event>, hotkeys: tokio::sync::watch::Sender<Vec<String>>, tray: tokio::sync::watch::Sender<crate::tray::TraySnap>) {
    let (watch_tx, watch_rx) = tokio::sync::watch::channel(LiveTarget::default());
    tokio::spawn(stream_traffic(watch_rx.clone(), event_tx.clone()));
    tokio::spawn(stream_memory(watch_rx.clone(), event_tx.clone()));
    tokio::spawn(stream_logs(watch_rx, event_tx.clone()));
    let mut backend = Backend::new(hotkeys, tray);
    let mut last: Option<Instant> = None;
    loop {
        match cmd_rx.recv_timeout(Duration::from_millis(200)) {
            Ok(work) => {
                backend.handle(work, &event_tx, &watch_tx).await;
                last = Some(Instant::now());
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                if last.is_none_or(|at| at.elapsed() >= Duration::from_secs(2)) {
                    if let Ok(work) = cmd_rx.try_recv() {
                        backend.handle(work, &event_tx, &watch_tx).await;
                    } else {
                        backend.refresh(&event_tx, &watch_tx).await;
                    }
                    last = Some(Instant::now());
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
    backend.shutdown_for_exit().await;
}

impl Backend {
    fn new(hotkeys: tokio::sync::watch::Sender<Vec<String>>, tray: tokio::sync::watch::Sender<crate::tray::TraySnap>) -> Self {
        let direct = Client::builder().no_proxy().timeout(Duration::from_secs(12)).build().expect("http client");
        Self { direct, store: Store::new(), controller: "127.0.0.1:9097".into(), secret: String::new(), seeded: false, core: None, core_since: None, core_attempt: None, core_note: String::new(), update_checked: false, logs_cleaned: false, pipe: String::new(), hotkeys, tray, hotkey_stamp: String::new(), profile_attempts: HashMap::new(), profile_tick: Instant::now(), backup_tick: Instant::now(), guard_tick: Instant::now(), bootstrapped: false, os_proxy_synced: false, runtime_generated: false, prefer_sidecar: false, update_asset: String::new(), update_cancel: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)), service_session: None, live_cache: None, rules_tick: None }
    }

    fn sync_disk(&mut self) -> crate::store::DiskState {
        let disk = self.store.load();
        self.controller = normalize_controller(&disk.verge.controller);
        self.secret = disk.verge.secret.clone();
        disk
    }

    async fn handle(&mut self, work: Work, tx: &std::sync::mpsc::Sender<Event>, watch: &tokio::sync::watch::Sender<LiveTarget>) {
        let Work { job, cmd } = work;
        if matches!(cmd, Cmd::DownloadUpdate) {
            self.spawn_update_download(tx);
            self.refresh(tx, watch).await;
            let _ = tx.send(Event::Settled { job });
            return;
        }
        if matches!(cmd, Cmd::UnlockAll) {
            match self.stream_unlocks(tx).await {
                Ok(rows) => {
                    crate::store::save_unlock_cache(&rows);
                    let _ = tx.send(Event::Unlocks(rows));
                    let _ = tx.send(Event::Notice { ok: true, text: "流媒体测试完成".into() });
                }
                Err(error) => {
                    let _ = tx.send(Event::Notice { ok: false, text: friendly(&error) });
                    let _ = tx.send(Event::Unlocks(Vec::new()));
                }
            }
            self.refresh(tx, watch).await;
            let _ = tx.send(Event::Settled { job });
            return;
        }
        let full = !quick_refresh(&cmd);
        match self.dispatch(cmd).await {
            Ok(effect) => emit_effect(tx, effect),
            Err(error) => { let _ = tx.send(Event::Notice { ok: false, text: friendly(&error) }); }
        }
        self.refresh_with(tx, watch, full).await;
        let _ = tx.send(Event::Settled { job });
    }

    async fn refresh(&mut self, tx: &std::sync::mpsc::Sender<Event>, watch: &tokio::sync::watch::Sender<LiveTarget>) {
        self.refresh_with(tx, watch, true).await;
    }

    async fn refresh_with(&mut self, tx: &std::sync::mpsc::Sender<Event>, watch: &tokio::sync::watch::Sender<LiveTarget>, full: bool) {
        let _ = self.store.ensure_globals();
        let mut disk = self.sync_disk();
        if !self.logs_cleaned {
            self.store.clean_logs(disk.verge.auto_log_clean);
            self.logs_cleaned = true;
        }
        let lines = if disk.verge.enable_global_hotkey { disk.verge.hotkeys.clone() } else { Vec::new() };
        let stamp = lines.join("\n");
        if stamp != self.hotkey_stamp {
            self.hotkey_stamp = stamp;
            let _ = self.hotkeys.send(lines);
        }
        if !self.bootstrapped {
            self.bootstrapped = true;
            seed_geo_assets(&self.store.home);
            let cached_unlocks = crate::store::load_unlock_cache();
            if !cached_unlocks.is_empty() {
                let _ = tx.send(Event::Unlocks(cached_unlocks));
            }
            publish_pac(&disk.verge);
            let _ = ensure_pac_server();
            launch_script(&disk.verge.startup_script);
            if disk.verge.silent_start && disk.verge.enable_tray_icon {
                crate::tray::enter_lightweight();
            }
            if !disk.verge.system_proxy && !original_app_running() {
                reset_os_proxy_sync();
            }
        }
        self.roll_guard(&disk.verge);
        if full {
            self.roll_backup(&disk.verge);
            if let Some((ok, text)) = self.roll_profile().await {
                let _ = tx.send(Event::Notice { ok, text });
                disk = self.sync_disk();
            }
        }
        let (service_installed, service_running) = service_state();
        let mut snap = Snapshot {
            verge: disk.verge.clone(),
            profiles: disk.profiles,
            chain: disk.chain,
            backups: disk.backups,
            script_logs: self.store.script_logs(),
            service_installed,
            service_running,
            core_message: "代理服务未运行".into(),
            last_check: self.store.last_check_text(),
            ..Snapshot::default()
        };
        let (os_on, os_server, os_pac) = os_proxy_view();
        snap.os_proxy_on = os_on;
        snap.os_proxy_server = os_server;
        snap.os_proxy_pac = os_pac;
        let mut applied = false;
        if !full && !self.pipe.is_empty() {
            if let Some(live) = self.read_status_cache().await {
                apply_live(&mut snap, live, service_running && self.core.is_none());
                applied = true;
            }
        }
        if !applied {
            // Standalone GPUI owns the service session directly (just like Tauri) so staging,
            // TUN config, node restoration, and clean exit stop work reliably. Only attach to
            // an existing pipe without claiming ownership when the original Tauri app is open.
            let should_claim_service = service_running
                && !self.prefer_sidecar
                && self.service_session.is_none()
                && !original_app_running();
            if should_claim_service {
                self.pipe.clear();
                self.boot_core(&mut snap, &disk.verge, service_running).await;
            } else {
                if self.pipe.is_empty() {
                    if let Some(pipe) = discover_pipe(&self.secret).await {
                        self.pipe = pipe;
                    }
                }
                if self.pipe.is_empty() && !self.tcp_controller_reachable().await {
                    self.boot_core(&mut snap, &disk.verge, service_running).await;
                } else {
                    match self.pull_live(&disk.verge, false).await {
                        Ok(live) => {
                            self.live_cache = Some(live.clone());
                            apply_live(&mut snap, live, service_running && self.core.is_none());
                        }
                        Err(error) if core_unreachable(&error) => {
                            self.pipe.clear();
                            if let Some(pipe) = discover_pipe(&self.secret).await {
                                self.pipe = pipe;
                            }
                            if !self.pipe.is_empty() || self.tcp_controller_reachable().await {
                                match self.pull_live(&disk.verge, false).await {
                                    Ok(live) => {
                                        self.live_cache = Some(live.clone());
                                        apply_live(&mut snap, live, service_running && self.core.is_none());
                                    }
                                    Err(error) if core_unreachable(&error) => {
                                        self.pipe.clear();
                                        self.boot_core(&mut snap, &disk.verge, service_running).await;
                                    }
                                    Err(error) => {
                                        snap.core_ok = false;
                                        snap.core_message = friendly(&error);
                                    }
                                }
                            } else {
                                self.boot_core(&mut snap, &disk.verge, service_running).await;
                            }
                        }
                        Err(error) => {
                            snap.core_ok = false;
                            snap.core_message = friendly(&error);
                        }
                    }
                }
            }
        }
        if snap.core_ok && !self.os_proxy_synced {
            self.os_proxy_synced = true;
            if disk.verge.system_proxy {
                if let Err(error) = apply_os_proxy(&disk.verge) {
                    let _ = tx.send(Event::Notice { ok: false, text: friendly(&error) });
                } else {
                    let (os_on, os_server, os_pac) = os_proxy_view();
                    snap.os_proxy_on = os_on;
                    snap.os_proxy_server = os_server;
                    snap.os_proxy_pac = os_pac;
                }
            }
        }
        if snap.verge.auto_check_update && !self.update_checked {
            self.update_checked = true;
            self.store.touch_last_check();
            let tx = tx.clone();
            let client = self.direct.clone();
            tokio::spawn(async move {
                if let Ok(Some(found)) = newer_release(&client).await {
                    let _ = tx.send(Event::UpdateAvailable { url: found.page, asset: found.asset });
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
                socks: snap.verge.socks_port.to_string(),
                http: snap.verge.http_port.to_string(),
                host: snap.verge.proxy_host.clone(),
                redir: snap.verge.redir_port.to_string(),
                tproxy: snap.verge.tproxy_port.to_string(),
                controller: snap.verge.controller.clone(),
                secret: snap.verge.secret.clone(),
            }));
        }
        queue_group_icons(&self.direct, &snap.groups);
        let test_icons = snap.verge.test_list.iter().map(|item| item.icon.clone()).collect::<Vec<_>>();
        queue_icon_list(&self.direct, &test_icons);
        let _ = self.tray.send(crate::tray::from_snapshot(&snap));
        let _ = tx.send(Event::Snapshot(snap));
    }

    fn roll_guard(&mut self, verge: &VergeView) {
        if !(verge.enable_proxy_guard && verge.system_proxy) {
            self.guard_tick = Instant::now();
            return;
        }
        let wait = verge.proxy_guard_duration.clamp(10, 3600);
        if self.guard_tick.elapsed() < Duration::from_secs(wait) {
            return;
        }
        self.guard_tick = Instant::now();
        let _ = apply_os_proxy(verge);
    }

    fn roll_backup(&mut self, verge: &VergeView) {
        if !verge.auto_backup {
            return;
        }
        let hours = verge.auto_backup_hours.clamp(1, 168);
        if self.backup_tick.elapsed() < Duration::from_secs(hours.saturating_mul(3600)) {
            return;
        }
        self.backup_tick = Instant::now();
        let _ = self.store.create_auto_backup("scheduled");
    }

    async fn roll_profile(&mut self) -> Option<(bool, String)> {
        if self.profile_tick.elapsed() < Duration::from_secs(15) {
            return None;
        }
        self.profile_tick = Instant::now();
        let now = unix_now();
        let due = self.store.load().profiles.into_iter().find(|card| {
            profile_due(card, now, self.profile_attempts.get(&card.uid).copied())
        });
        let Some(card) = due else { return None };
        self.profile_attempts.insert(card.uid.clone(), now);
        match self.update_profile(&card.uid, "saved", false).await {
            Ok(_) => Some((true, format!("已自动更新 {}", card.name))),
            Err(error) => Some((false, friendly(&error))),
        }
    }


    async fn read_status_cache(&mut self) -> Option<LiveDump> {
        let mut live = self.live_cache.clone()?;
        let configs = self.get_json("/configs").await.ok()?;
        if let Some(mode) = configs["mode"].as_str() {
            live.mode = mode.to_string();
        }
        if let Some(port) = configs["mixed-port"].as_u64() {
            live.mixed_port = port as u16;
        }
        if let Some(on) = configs["allow-lan"].as_bool() {
            live.allow_lan = on;
        }
        if let Some(on) = configs["ipv6"].as_bool() {
            live.ipv6 = on;
        }
        if let Some(level) = configs["log-level"].as_str() {
            live.log_level = level.to_string();
        }
        if let Some(on) = configs["tun"]["enable"].as_bool() {
            live.tun = on;
        }
        self.live_cache = Some(live.clone());
        Some(live)
    }

    async fn tcp_controller_reachable(&self) -> bool {
        let host = connect_controller(&self.controller);
        if host.is_empty() {
            return false;
        }
        tokio::time::timeout(Duration::from_millis(350), tokio::net::TcpStream::connect(&host))
            .await
            .is_ok_and(|res| res.is_ok())
    }

    async fn pull_live(&mut self, verge: &VergeView, force_rules: bool) -> Result<LiveDump> {
        let version = self.get_json("/version").await.context("代理服务未运行")?;
        let configs = self.get_json("/configs").await.context("读取内核配置失败")?;
        let proxies = self.get_json("/proxies").await.unwrap_or_else(|_| json!({}));
        let need_rules = force_rules
            || self.live_cache.is_none()
            || self.rules_tick.is_none_or(|at| at.elapsed() >= Duration::from_secs(30));
        let rules = if need_rules {
            self.rules_tick = Some(Instant::now());
            parse_rules(&self.get_json("/rules").await.unwrap_or_else(|_| json!({})))
        } else {
            self.live_cache.as_ref().map(|cache| cache.rules.clone()).unwrap_or_default()
        };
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
            rules,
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

    async fn core_has_node(&self, names: &[String]) -> bool {
        if names.is_empty() {
            return true;
        }
        let Ok(body) = self.get_json("/proxies").await else { return false };
        let Some(map) = body.get("proxies").and_then(|value| value.as_object()) else { return false };
        names.iter().any(|name| map.contains_key(name))
    }

    async fn reload_path(&mut self, path: &Path) -> Result<()> {
        self.rules_tick = None;
        if let Some(session) = self.service_session.as_ref() {
            let verge = self.store.load().verge;
            if let Some(core) = trusted_core_binary(&verge.clash_core).or_else(|| find_core_binary(&verge.clash_core)) {
                let controller = normalize_controller(&verge.controller);
                match crate::elevate::stage_runtime_bundle(
                    &self.store.home,
                    session,
                    path,
                    &core,
                    verge.enable_external_controller,
                    &controller,
                    &verge.secret,
                    verge.tun,
                )
                .await
                {
                    Ok(crate::elevate::StageOutcome::Staged(staged_path)) => {
                        let (status, _) = self
                            .call("PUT", "/configs?force=true", Some(json!({"path": staged_path})))
                            .await
                            .context("代理服务未运行")?;
                        if (200..300).contains(&status) {
                            return Ok(());
                        }
                    }
                    Ok(crate::elevate::StageOutcome::RefusedBundle(reason)) => {
                        anyhow::bail!("服务拒绝了运行配置: {reason}");
                    }
                    Ok(crate::elevate::StageOutcome::RestartRequired) | Err(_) => {}
                }
                let mut snap = Snapshot::default();
                self.start_service_core_with_path(&mut snap, &verge, path).await;
                if snap.core_ok {
                    return Ok(());
                }
                anyhow::bail!("{}", snap.core_message);
            }
        }
        let target = if self.core.is_some() {
            let verge = self.store.load().verge;
            self.store.launch_config(&verge, is_admin()).unwrap_or_else(|_| path.to_path_buf())
        } else {
            path.to_path_buf()
        };
        let (status, _) = self
            .call("PUT", "/configs?force=true", Some(json!({"path": target.to_string_lossy()})))
            .await
            .context("代理服务未运行")?;
        if !(200..300).contains(&status) {
            anyhow::bail!("重载配置失败");
        }
        Ok(())
    }

    async fn restore_current_selected(&self) {
        if let Some(uid) = self.store.current_uid() {
            self.restore_selected(&uid).await;
        }
    }

    fn proxied_client(&self) -> Result<Client> {
        let port = self.store.load().verge.mixed_port;
        Client::builder()
            .proxy(Proxy::all(format!("http://127.0.0.1:{port}")).context("创建代理失败")?)
            .timeout(Duration::from_secs(20))
            .build()
            .context("创建代理客户端失败")
    }

    async fn apply_tun(&mut self, on: bool) -> Result<Effect> {
        let previous = self.store.load().verge.tun;
        let (_, service_running) = service_state();
        if on && !service_running && !is_admin() && !original_app_running() {
            anyhow::bail!("开启虚拟网卡需要安装并启动服务模式（或以管理员身份运行）");
        }
        self.store.patch_verge("enable_tun_mode", serde_yaml_ng::Value::Bool(on))?;
        self.store.set_tun(on)?;
        let verge = self.store.load().verge;
        if on && let Some(uid) = self.store.current_uid() {
            let _ = self.store.write_runtime_from_profile(&uid, &verge);
        }
        let applied: Result<()> = async {
            // If currently running in Sidecar without admin, hand over to Service Mode to bring up TUN.
            if on && self.core.is_some() && !is_admin() && service_running && !original_app_running() {
                self.prefer_sidecar = false;
                if let Some(mut child) = self.core.take() {
                    let _ = child.kill();
                    let _ = child.wait();
                }
                self.pipe.clear();
                self.core_attempt = None;
                let mut snap = Snapshot::default();
                self.start_service_core(&mut snap, &verge).await;
                if !snap.core_ok {
                    anyhow::bail!("{}", snap.core_message);
                }
            } else if !self.core_up().await {
                self.revive(&verge).await?;
            } else if on && self.store.runtime_path().is_file() {
                let path = self.store.runtime_path();
                if self.reload_path(&path).await.is_ok() {
                    self.restore_current_selected().await;
                } else {
                    self.patch_live(json!({"tun": {"enable": true, "dns-hijack": ["any:53"]}, "dns": {"enable": true}}))
                        .await?;
                }
            } else {
                self.patch_live(json!({"tun": {"enable": on}})).await?;
            }
            if let Ok(configs) = self.get_json("/configs").await {
                let enabled = configs["tun"]["enable"].as_bool().unwrap_or(false);
                if enabled != on {
                    anyhow::bail!(if on {
                        "虚拟网卡没有打开，当前内核没有权限创建网卡（请安装并启动服务）"
                    } else {
                        "虚拟网卡没有关闭"
                    });
                }
            }
            if on && !self.tun_is_up().await {
                anyhow::bail!("虚拟网卡已请求开启，但系统未检测到虚拟网卡适配器，请检查服务模式状态");
            }
            Ok(())
        }
        .await;
        if let Err(error) = applied {
            let _ = self.store.patch_verge("enable_tun_mode", serde_yaml_ng::Value::Bool(previous));
            let _ = self.store.set_tun(previous);
            return Err(error);
        }
        Ok(Effect::notice(if on { "虚拟网卡模式已开启" } else { "虚拟网卡模式已关闭" }))
    }

    async fn core_up(&self) -> bool {
        self.get_json("/version").await.is_ok()
    }

    async fn tun_is_up(&self) -> bool {
        for _ in 0..6 {
            let Ok(configs) = self.get_json("/configs").await else {
                return false;
            };
            if configs["tun"]["enable"].as_bool() != Some(true) {
                return false;
            }
            let device = configs["tun"]["device"].as_str().unwrap_or("").trim().to_string();
            if tun_adapter_present(&device) {
                return true;
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        false
    }

async fn dispatch(&mut self, cmd: Cmd) -> Result<Effect> {
        self.sync_disk();
        match cmd {
            Cmd::Refresh => Ok(Effect::none()),
            Cmd::SetMode(mode) => {
                self.patch_live(json!({"mode": mode})).await?;
                self.store.patch_file("config.yaml", "mode", serde_yaml_ng::Value::String(mode.clone()))?;
                self.store.patch_file("clash-verge.yaml", "mode", serde_yaml_ng::Value::String(mode))?;
                self.rules_tick = None;
                Ok(Effect::notice("代理模式已切换"))
            }
            Cmd::SelectProxy { group, name } => {
                let previous = self.group_now(&group).await;
                let (status, _) = self.call("PUT", &format!("/proxies/{}", encode(&group)), Some(json!({"name": name}))).await.context("切换节点失败")?;
                if !(200..300).contains(&status) { anyhow::bail!("切换节点失败"); }
                if self.store.load().verge.auto_close_connection && !previous.is_empty() && previous != name {
                    self.close_matching(&previous).await;
                }
                let _ = self.store.record_selected(&group, &name);
                Ok(Effect::notice("节点已切换"))
            }
            Cmd::UnfixProxy { group } => {
                let previous = self.group_now(&group).await;
                let (status, _) = self.call("DELETE", &format!("/proxies/{}", encode(&group)), None).await.context("取消固定失败")?;
                if !(200..300).contains(&status) { anyhow::bail!("取消固定失败"); }
                if self.store.load().verge.auto_close_connection && !previous.is_empty() {
                    self.close_matching(&previous).await;
                }
                let _ = self.store.forget_selected(&group);
                Ok(Effect::notice("已取消固定"))
            }
            Cmd::DelayOne { name, url } => {
                let url = self.latency_target(&url);
                let ms = self.delay_of_url(&name, &url).await;
                let mut effect = Effect::none();
                effect.delays.insert(name, ms);
                Ok(effect)
            }
            Cmd::DelayGroup { group, url } => {
                let names = self.group_nodes(&group).await?;
                let verge = self.store.load().verge;
                let url = if url.trim().is_empty() { self.store.group_latency_url(&group) } else { url };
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
                    let url = url.clone();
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
                if on {
                    let verge = self.store.load().verge;
                    self.revive(&verge).await?;
                }
                self.store.patch_verge("enable_system_proxy", serde_yaml_ng::Value::Bool(on))?;
                apply_os_proxy(&self.store.load().verge)?;
                Ok(Effect::notice(if on { "系统代理已开启" } else { "系统代理已关闭" }))
            }
            Cmd::SetTun(on) => self.apply_tun(on).await,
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
                if verge.system_proxy { apply_os_proxy(&verge)?; }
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
                let current = self.store.load().verge;
                if current.enable_bypass_check && !current.proxy_auto_config && !bypass_ok(&text) {
                    anyhow::bail!("无效的代理绕过格式");
                }
                self.store.patch_verge("system_proxy_bypass", serde_yaml_ng::Value::String(text))?;
                self.store.patch_verge("use_default_bypass", serde_yaml_ng::Value::Bool(false))?;
                let verge = self.store.load().verge;
                if verge.system_proxy {
                    apply_os_proxy(&verge)?;
                }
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
            Cmd::UpdateProfile { uid, via } => self.update_profile(&uid, &via, true).await,
            Cmd::UpdateAllProfiles => self.update_all().await,
            Cmd::ActivateProfile(uid) => self.activate_profile(&uid).await,
            Cmd::ReorderProfile { uid, up } => { self.store.reorder(&uid, up)?; Ok(Effect::none()) }
            Cmd::ReloadRuntime => {
                let path = self.store.runtime_path();
                self.reload_path(&path).await?;
                self.restore_current_selected().await;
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
            Cmd::SaveProfileFile { uid, body } => {
                self.store.save_profile_file(&uid, &body)?;
                if self.store.affects_runtime(&uid) {
                    if let Some(current) = self.store.load().profiles.into_iter().find(|card| card.current).map(|card| card.uid) {
                        let verge = self.store.load().verge;
                        let path = self.store.write_runtime_from_profile(&current, &verge)
                            .map_err(|error| anyhow::anyhow!("订阅文件已保存，但生成运行配置失败: {}", friendly(&error)))?;
                        self.reload_path(&path).await
                            .map_err(|error| anyhow::anyhow!("订阅文件已保存，但内核重载失败: {}", friendly(&error)))?;
                        self.restore_selected(&current).await;
                    }
                }
                let saved = self.join_notes(Some("订阅文件已保存".into())).unwrap_or_else(|| "订阅文件已保存".into());
                Ok(Effect::notice(saved))
            }
            Cmd::PatchVergeBool { key, on } => {
                self.store.patch_verge(&key, serde_yaml_ng::Value::Bool(on))?;
                if matches!(key.as_str(), "proxy_auto_config" | "use_default_bypass") && self.store.load().verge.system_proxy {
                    apply_os_proxy(&self.store.load().verge)?;
                }
                Ok(Effect::notice("设置已保存"))
            }
            Cmd::PatchVergeText { key, value } => {
                self.store.patch_verge(&key, serde_yaml_ng::Value::String(value.clone()))?;
                if key == "clash_core" {
                    self.restart_core().await?;
                    Ok(Effect::notice("内核已切换"))
                } else {
                    if key == "proxy_host" && self.store.load().verge.system_proxy {
                        apply_os_proxy(&self.store.load().verge)?;
                    }
                    Ok(Effect::notice("设置已保存"))
                }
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
            Cmd::CreateProfile { kind, name } => {
                let uid = self.store.create_profile(&kind, &name)?;
                if kind == "local" || kind == "remote" {
                    let _ = self.store.ensure_links(&uid);
                }
                Ok(Effect::notice("订阅已创建"))
            }
            Cmd::SetSocks { port, enabled } => {
                self.store.set_listener("verge_socks_port", "verge_socks_enabled", "socks-port", port, enabled)?;
                let live_port = if enabled { port } else { 0 };
                let _ = self.patch_live(json!({"socks-port": live_port})).await;
                Ok(Effect::notice("SOCKS 端口已保存"))
            }
            Cmd::SetHttp { port, enabled } => {
                self.store.set_listener("verge_port", "verge_http_enabled", "port", port, enabled)?;
                let live_port = if enabled { port } else { 0 };
                let _ = self.patch_live(json!({"port": live_port})).await;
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
                let note = self.refresh_runtime().await
                    .map_err(|error| anyhow::anyhow!("DNS 配置已保存，但内核重载失败: {}", friendly(&error)))?;
                Ok(Effect::notice(note.unwrap_or_else(|| "DNS 配置已保存".into())))
            }
            Cmd::SetDnsOverride { enabled, confirmation } => {
                let uid = self.store.current_uid().context("没有正在使用的订阅")?;
                let source = self.store.dns_source_for(&uid);
                if enabled {
                    if let Some(source) = source.as_ref() {
                        if confirmation != *source {
                            let mut effect = Effect::none();
                            effect.dns_prompt = Some(source.clone());
                            return Ok(effect);
                        }
                    }
                }
                self.store.save_profile_dns(&uid, enabled, if enabled { source } else { None })?;
                let note = self.refresh_runtime().await
                    .map_err(|error| anyhow::anyhow!("DNS 覆写设置已保存，但内核重载失败: {}", friendly(&error)))?;
                let mut effect = Effect::notice(note.unwrap_or_else(|| {
                    if enabled { "DNS 覆写已开启".into() } else { "DNS 覆写已关闭".into() }
                }));
                effect.dns_prompt = Some(String::new());
                Ok(effect)
            }
            Cmd::SaveLatencyUrl { group, url } => {
                if !url.trim().is_empty() && !valid_test_url(&url) {
                    anyhow::bail!("延迟测试链接无效");
                }
                self.store.save_latency_url(&group, &url)?;
                Ok(Effect::notice("延迟测试链接已保存"))
            }
            Cmd::SaveTunnels(rows) => {
                self.store.save_tunnels(&rows)?;
                let note = if self.store.current_uid().is_some() {
                    self.refresh_runtime()
                        .await
                        .map_err(|error| anyhow::anyhow!("流量隧道已保存，但内核重载失败: {}", friendly(&error)))?
                } else {
                    let path = self.store.runtime_path();
                    if path.is_file() {
                        self.reload_path(&path)
                            .await
                            .map_err(|error| anyhow::anyhow!("流量隧道已保存，但内核重载失败: {}", friendly(&error)))?;
                    }
                    None
                };
                Ok(Effect::notice(note.unwrap_or_else(|| "流量隧道已保存".into())))
            }
            Cmd::SaveProfileForm(form) => {
                self.store.save_profile_form(&form)?;
                Ok(Effect::notice("订阅信息已保存"))
            }
            Cmd::OpenProfileFile(uid) => {
                open_path(&self.store.profile_path(&uid)?)?;
                Ok(Effect::none())
            }
            Cmd::OpenLinked { parent, kind } => {
                let uid = self.store.ensure_link(&parent, &kind)?;
                let body = self.store.read_profile_text(&uid)?;
                let mut effect = Effect::none();
                effect.viewer = Some((format!("订阅 {uid}"), body, Some(uid)));
                Ok(effect)
            }
            Cmd::UpdateGeo => {
                let (status, _) = self.call("PUT", "/configs/geo", None).await.context("更新地理数据失败")?;
                if !(200..300).contains(&status) { anyhow::bail!("更新地理数据失败"); }
                Ok(Effect::notice("地理数据已更新"))
            }
            Cmd::SaveTun(detail) => {
                let enabled = self.store.load().verge.tun;
                self.store.save_tun(&detail)?;
                let mut dns = split_csv(&detail.dns_hijack);
                if dns.is_empty() {
                    dns.push("any:53".into());
                }
                let exclude = split_csv(&detail.route_exclude);
                let mut tun_obj = serde_json::Map::new();
                tun_obj.insert("enable".into(), json!(enabled));
                let stack = if detail.stack.trim().is_empty() { "gvisor" } else { detail.stack.trim() };
                tun_obj.insert("stack".into(), json!(stack));
                if !detail.device.trim().is_empty() {
                    tun_obj.insert("device".into(), json!(detail.device.trim()));
                }
                tun_obj.insert("auto-route".into(), json!(detail.auto_route));
                if cfg!(target_os = "linux") {
                    tun_obj.insert("auto-redirect".into(), json!(detail.auto_route && detail.auto_redirect));
                }
                tun_obj.insert("auto-detect-interface".into(), json!(detail.auto_detect));
                tun_obj.insert("strict-route".into(), json!(detail.strict_route));
                tun_obj.insert("mtu".into(), json!(detail.mtu.max(576)));
                tun_obj.insert("dns-hijack".into(), json!(dns));
                if !exclude.is_empty() {
                    tun_obj.insert("route-exclude-address".into(), json!(exclude));
                }
                if !detail.dns_mode.trim().is_empty() {
                    tun_obj.insert("dns-mode".into(), json!(detail.dns_mode.trim()));
                }
                if let Err(error) = self.patch_live(json!({ "tun": serde_json::Value::Object(tun_obj) })).await {
                    anyhow::bail!("虚拟网卡设置已保存，但应用到内核失败: {}", friendly(&error));
                }
                Ok(Effect::notice("虚拟网卡设置已保存"))
            }
            Cmd::UploadWebdav => {
                let files = crate::webdav::upload(&self.store).await?;
                let mut effect = Effect::notice("已上传到 WebDAV");
                effect.webdav = Some(files);
                Ok(effect)
            }
            Cmd::ListWebdav => {
                let files = crate::webdav::list(&self.store).await?;
                let mut effect = Effect::none();
                effect.webdav = Some(files);
                Ok(effect)
            }
            Cmd::DeleteWebdav(name) => {
                let files = crate::webdav::delete(&self.store, &name).await?;
                let mut effect = Effect::notice("WebDAV 备份已删除");
                effect.webdav = Some(files);
                Ok(effect)
            }
            Cmd::RestoreWebdav(name) => {
                crate::webdav::restore(&self.store, &name).await?;
                self.sync_disk();
                let path = self.store.runtime_path();
                if path.is_file() {
                    self.reload_path(&path).await
                        .map_err(|error| anyhow::anyhow!("WebDAV 备份已恢复，但内核重载失败: {}", friendly(&error)))?;
                    self.restore_current_selected().await;
                }
                Ok(Effect::notice("WebDAV 备份已恢复"))
            }
            Cmd::RunHotkey(func) => self.run_hotkey(func).await,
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
                let row = unlock_row(&item);
                let mut cached = crate::store::load_unlock_cache();
                if let Some(slot) = cached.iter_mut().find(|existing| existing.name.eq_ignore_ascii_case(&row.name)) {
                    *slot = row.clone();
                } else {
                    cached.push(row.clone());
                }
                crate::store::save_unlock_cache(&cached);
                let mut effect = Effect::none();
                effect.unlock_item = Some(row);
                Ok(effect)
            }
            Cmd::SaveConnectionRule { rule_type, rule_value, policy } => {
                let updated = self.store.upsert_connection_rule(&rule_type, &rule_value, &policy)?;
                let note = self.refresh_runtime().await
                    .map_err(|error| anyhow::anyhow!("规则已保存，但内核重载失败: {}", friendly(&error)))?;
                let fallback = if updated { "规则已更新并生效" } else { "规则已添加并生效" };
                Ok(Effect::notice(note.unwrap_or_else(|| fallback.into())))
            }
            Cmd::CreateBackup => { self.store.create_backup()?; Ok(Effect::notice("本地备份已创建")) }
            Cmd::RestoreBackup(name) => {
                self.store.restore_backup(&name)?;
                self.sync_disk();
                let path = self.store.runtime_path();
                if path.is_file() {
                    self.reload_path(&path).await
                        .map_err(|error| anyhow::anyhow!("备份已恢复，但内核重载失败: {}", friendly(&error)))?;
                    self.restore_current_selected().await;
                }
                Ok(Effect::notice("备份已恢复"))
            }
            Cmd::DeleteBackup(name) => { self.store.delete_backup(&name)?; Ok(Effect::notice("备份已删除")) }
            Cmd::OpenDir(kind) => {
                let path = match kind {
                    DirKind::App => self.store.home.clone(),
                    DirKind::Core => {
                        let verge = self.store.load().verge;
                        find_core_binary(&verge.clash_core)
                            .and_then(|p| p.parent().map(Path::to_path_buf))
                            .unwrap_or_else(|| self.store.home.clone())
                    }
                    DirKind::Logs => self.store.home.join("logs"),
                };
                let _ = std::fs::create_dir_all(&path);
                open_path(&path)?;
                Ok(Effect::none())
            }
            Cmd::InstallService => {
                run_service_tool(true)?;
                if let Some(mut child) = self.core.take() {
                    let _ = child.kill();
                    let _ = child.wait();
                }
                self.pipe.clear();
                self.prefer_sidecar = false;
                self.core_attempt = None;
                Ok(Effect::notice("服务已安装，正在切换至服务模式"))
            }
            Cmd::UninstallService => {
                self.stop_owned_core().await;
                self.pipe.clear();
                run_service_tool(false)?;
                Ok(Effect::notice("已请求卸载服务，请在系统提示中确认"))
            }
            Cmd::ApplyChain { nodes, group } => {
                let clearing = nodes.is_empty();
                let exit = nodes.last().cloned();
                let path = self.store.apply_chain(&nodes)?;
                let reloaded = self.reload_path(&path).await.is_ok();
                if !group.is_empty() {
                    if let Some(name) = exit {
                        let _ = self.call("PUT", &format!("/proxies/{}", encode(&group)), Some(json!({"name": name}))).await;
                        let _ = self.store.record_selected(&group, &name);
                    } else if clearing {
                        let _ = self.call("PUT", &format!("/proxies/{}", encode(&group)), Some(json!({"name": "DIRECT"}))).await;
                        let _ = self.store.record_selected(&group, "DIRECT");
                        let _ = self.call("DELETE", "/connections", None).await;
                    }
                }
                let text = if clearing {
                    if reloaded { "链式代理已断开" } else { "链式代理已断开，但内核没有响应" }
                } else if reloaded {
                    "链式代理已写入并重载"
                } else {
                    "链式代理已写入，但内核没有响应"
                };
                Ok(Effect::notice(text))
            }
            Cmd::UpdateProvider { rules, name } => {
                let kind = if rules { "rules" } else { "proxies" };
                let (status, _) = self.call("PUT", &format!("/providers/{kind}/{}", encode(&name)), None).await.context("更新集合失败")?;
                if !(200..300).contains(&status) { anyhow::bail!("更新集合失败"); }
                self.rules_tick = None;
                Ok(Effect::notice(format!("{name} 更新成功")))
            }
            Cmd::SetRedir { port, enabled } => {
                self.store.set_listener("verge_redir_port", "verge_redir_enabled", "redir-port", port, enabled)?;
                self.restart_core().await?;
                Ok(Effect::notice("Redir 端口已保存"))
            }
            Cmd::SetTproxy { port, enabled } => {
                self.store.set_listener("verge_tproxy_port", "verge_tproxy_enabled", "tproxy-port", port, enabled)?;
                self.restart_core().await?;
                Ok(Effect::notice("Tproxy 端口已保存"))
            }
            Cmd::SetController { address, secret, enabled } => {
                if enabled && address.trim().is_empty() { anyhow::bail!("控制器地址不能为空"); }
                if enabled && secret.trim().is_empty() { anyhow::bail!("访问密钥不能为空"); }
                self.store.set_controller(enabled, &address, &secret)?;
                self.restart_core().await?;
                Ok(Effect::notice("外部控制器已保存"))
            }
            Cmd::SaveCors { private_network, origins } => {
                self.store.save_cors(private_network, &origins)?;
                self.restart_core().await?;
                Ok(Effect::notice("跨域设置已保存"))
            }
            Cmd::RestartCore => {
                self.restart_core().await?;
                Ok(Effect::notice("内核已重启"))
            }
            Cmd::OpenUwp => {
                open_uwp()?;
                Ok(Effect::notice("已打开 UWP 工具"))
            }
            Cmd::ListIfaces => {
                let mut effect = Effect::none();
                effect.ifaces = Some(list_ifaces());
                Ok(effect)
            }
            Cmd::SaveTests(tests) => {
                self.store.save_tests(&tests)?;
                Ok(Effect::notice("测试项已保存"))
            }
            Cmd::SaveTheme(theme) => {
                self.store.save_theme(&theme)?;
                Ok(Effect::notice("主题已保存"))
            }
            Cmd::UpgradeCore => self.upgrade_core().await,
            Cmd::ImportBackup(path) => {
                self.store.import_backup(&path)?;
                Ok(Effect::notice("备份已导入"))
            }
            Cmd::ExportBackup { name, dest } => {
                self.store.export_backup(&name, &dest)?;
                Ok(Effect::notice("备份已导出"))
            }
            Cmd::SavePac(text) => {
                self.store.patch_verge("pac_file_content", serde_yaml_ng::Value::String(text))?;
                let verge = self.store.load().verge;
                if verge.system_proxy {
                    apply_os_proxy(&verge)?;
                } else {
                    publish_pac(&verge);
                }
                Ok(Effect::notice("PAC 已保存"))
            }
            Cmd::CheckUpdate => {
                self.store.touch_last_check();
                match newer_release(&self.direct).await? {
                    Some(found) => {
                        self.update_asset = found.asset.clone();
                        let mut effect = Effect::notice("有新版本可用");
                        effect.update = Some(found.page);
                        effect.update_asset = Some(found.asset);
                        Ok(effect)
                    }
                    None => {
                        self.update_asset.clear();
                        let mut effect = Effect::notice("当前已是最新版本");
                        effect.update_asset = Some(String::new());
                        Ok(effect)
                    }
                }
            }
            Cmd::DownloadUpdate => {
                if self.update_asset.is_empty() {
                    anyhow::bail!("没有可下载的安装包");
                }
                Ok(Effect::notice("开始下载更新"))
            }
            Cmd::CancelUpdate => {
                self.update_cancel.store(true, std::sync::atomic::Ordering::Relaxed);
                Ok(Effect::notice("正在取消下载"))
            }
            Cmd::RepairService => {
                run_service_tool(true)?;
                if let Some(mut child) = self.core.take() {
                    let _ = child.kill();
                    let _ = child.wait();
                }
                self.pipe.clear();
                self.prefer_sidecar = false;
                self.core_attempt = None;
                Ok(Effect::notice("服务已修复，正在切换至服务模式"))
            }
            Cmd::ReinstallService => {
                run_service_tool(true)?;
                if let Some(mut child) = self.core.take() {
                    let _ = child.kill();
                    let _ = child.wait();
                }
                self.pipe.clear();
                self.prefer_sidecar = false;
                self.core_attempt = None;
                Ok(Effect::notice("服务已重新安装，正在切换至服务模式"))
            }
            Cmd::ContinueSidecar => {
                if self.service_session.is_some() && !original_app_running() {
                    self.stop_owned_core().await;
                }
                self.pipe.clear();
                self.core_attempt = None;
                self.prefer_sidecar = true;
                Ok(Effect::notice("本次改为 Sidecar 运行"))
            }
            Cmd::Quit => {
                self.shutdown_for_exit().await;
                std::process::exit(0);
            }
            Cmd::RestartApp => {
                let exe = std::env::current_exe().context("找不到当前程序")?;
                self.shutdown_for_exit().await;
                crate::release_single_instance();
                std::process::Command::new(exe).spawn().context("无法重启应用")?;
                std::process::exit(0);
            }
            _ => Ok(Effect::none()),
        }
    }

    async fn shutdown_for_exit(&mut self) {
        crate::tray::shutdown();
        reset_os_proxy_sync();
        // Only a core this process asked the service to start, and never while the original app is open.
        self.stop_owned_core().await;
        if let Some(mut child) = self.core.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    async fn run_hotkey(&mut self, func: String) -> Result<Effect> {
        let verge = self.store.load().verge;
        let name = crate::hotkey::canonical_hotkey(&func);
        match name {
            Some("clash_mode_rule" | "clash_mode_global" | "clash_mode_direct") => {
                let mode = match name {
                    Some("clash_mode_global") => "global",
                    Some("clash_mode_direct") => "direct",
                    _ => "rule",
                };
                self.patch_live(json!({"mode": mode})).await?;
                let value = serde_yaml_ng::Value::String(mode.into());
                let _ = self.store.patch_file("config.yaml", "mode", value.clone());
                let _ = self.store.patch_file("clash-verge.yaml", "mode", value);
                Ok(Effect::notice("代理模式已切换"))
            }
            Some("toggle_system_proxy") => {
                let on = !verge.system_proxy;
                self.store.patch_verge("enable_system_proxy", serde_yaml_ng::Value::Bool(on))?;
                apply_os_proxy(&self.store.load().verge)?;
                Ok(Effect::notice(if on { "系统代理已开启" } else { "系统代理已关闭" }))
            }
            Some("toggle_tun_mode") => {
                let on = !verge.tun;
                self.apply_tun(on).await
            }
            Some("reactivate_profiles") => {
                let Some(uid) = self.store.load().profiles.into_iter().find(|card| card.current).map(|card| card.uid) else {
                    anyhow::bail!("没有正在使用的订阅");
                };
                let verge = self.store.load().verge;
                let path = self.store.write_runtime_from_profile(&uid, &verge)?;
                let dns = self.store.take_dns_notice();
                let enhance = self.store.take_enhance_notice();
                let ok_note = Self::decorate_note("订阅已重新加载", dns.as_deref(), enhance.as_deref());
                let fail_note = Self::decorate_note("订阅已重新生成，但内核没有响应", dns.as_deref(), enhance.as_deref());
                match self.reload_path(&path).await {
                    Ok(()) => {
                        self.restore_selected(&uid).await;
                        Ok(Effect::notice(ok_note))
                    }
                    Err(_) => Ok(Effect::notice(fail_note)),
                }
            }
            Some("entry_lightweight_mode") => {
                crate::tray::enter_lightweight();
                Ok(Effect::none())
            }
            Some("open_or_close_dashboard") => {
                crate::tray::toggle_main();
                Ok(Effect::none())
            }
            _ => Ok(Effect::none()),
        }
    }

    async fn upgrade_core(&mut self) -> Result<Effect> {
        let verge = self.store.load().verge;
        let Some(target) = find_core_binary(&verge.clash_core) else { anyhow::bail!("没有找到可用的内核"); };
        let alpha = verge.clash_core.contains("alpha");
        let latest = latest_core_version(alpha, verge.mixed_port).await?;
        let installed = core_version_text(&target).unwrap_or_default();
        if !installed.is_empty() && version_same(&installed, &latest) {
            return Ok(Effect::notice("已经是最新内核版本"));
        }
        let url = core_package_url(alpha, &latest)?;
        let bytes = download_bytes(&url, verge.mixed_port).await?;
        let binary = unpack_core(&bytes)?;
        if self.service_session.is_some() && !original_app_running() {
            self.stop_owned_core().await;
        }
        if let Some(mut child) = self.core.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        self.pipe.clear();
        self.core_since = None;
        self.core_attempt = None;
        self.core_note.clear();
        tokio::time::sleep(Duration::from_millis(200)).await;
        replace_core(&target, &binary)?;
        Ok(Effect::notice("内核版本已更新"))
    }

    async fn restart_core(&mut self) -> Result<()> {
        // Stop our own service-managed core when the original app is not open.
        if self.service_session.is_some() && !original_app_running() {
            self.stop_owned_core().await;
        }
        if let Some(mut child) = self.core.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        self.pipe.clear();
        self.core_since = None;
        self.core_attempt = None;
        self.core_note.clear();
        self.rules_tick = None;
        Ok(())
    }


    fn spawn_update_download(&self, tx: &std::sync::mpsc::Sender<Event>) {
        let url = self.update_asset.clone();
        if url.is_empty() || !is_safe_http_url(&url) {
            let _ = tx.send(Event::Notice { ok: false, text: "没有可下载的安装包".into() });
            return;
        }
        self.update_cancel.store(false, std::sync::atomic::Ordering::Relaxed);
        let cancel = self.update_cancel.clone();
        let tx = tx.clone();
        let _ = tx.send(Event::UpdateBusy(true));
        tokio::spawn(async move {
            const MAX_UPDATE_BYTES: u64 = 300 * 1024 * 1024;
            let result = async {
                let client = Client::builder()
                    .connect_timeout(Duration::from_secs(20))
                    .timeout(Duration::from_secs(120))
                    .build()
                    .context("创建下载客户端失败")?;
                let mut response = client
                    .get(&url)
                    .header("User-Agent", concat!("clash-verge/", env!("CARGO_PKG_VERSION")))
                    .send()
                    .await
                    .context("下载更新失败")?;
                if !response.status().is_success() {
                    anyhow::bail!("下载更新失败 {}", response.status());
                }
                if response.content_length().is_some_and(|len| len > MAX_UPDATE_BYTES) {
                    anyhow::bail!("安装包体积超过 300 MiB 限制");
                }
                let raw_name = url
                    .split(['?', '#'])
                    .next()
                    .unwrap_or("")
                    .rsplit('/')
                    .next()
                    .unwrap_or("");
                let name = sanitize_download_filename(raw_name);
                let path = std::env::temp_dir().join(&name);
                let part = std::env::temp_dir().join(format!(".{name}.{}.part", std::process::id()));
                let stream_res = async {
                    let mut file = std::fs::File::create(&part).context("无法创建安装包文件")?;
                    let mut total: u64 = 0;
                    while let Some(chunk) = response.chunk().await.context("下载更新失败")? {
                        if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                            anyhow::bail!("已取消下载");
                        }
                        total = total.saturating_add(chunk.len() as u64);
                        if total > MAX_UPDATE_BYTES {
                            anyhow::bail!("安装包体积超过 300 MiB 限制");
                        }
                        file.write_all(&chunk).context("无法保存安装包")?;
                    }
                    if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                        anyhow::bail!("已取消下载");
                    }
                    file.sync_all().context("无法保存安装包")?;
                    drop(file);
                    let _ = std::fs::remove_file(&path);
                    std::fs::rename(&part, &path).context("无法保存安装包")?;
                    Ok::<(), anyhow::Error>(())
                }
                .await;
                if let Err(error) = stream_res {
                    let _ = std::fs::remove_file(&part);
                    return Err(error);
                }
                launch_local_file(&path)?;
                Ok::<(), anyhow::Error>(())
            }.await;
            match result {
                Ok(()) => { let _ = tx.send(Event::Notice { ok: true, text: "安装程序已启动".into() }); }
                Err(error) => { let _ = tx.send(Event::Notice { ok: false, text: friendly(&error) }); }
            }
            let _ = tx.send(Event::UpdateBusy(false));
        });
    }

    fn latency_target(&self, url: &str) -> String {
        if url.trim().is_empty() { self.store.load().verge.latency_url } else { url.to_string() }
    }

    async fn delay_of_url(&self, name: &str, url: &str) -> i64 {
        let timeout = self.store.load().verge.latency_timeout;
        delay_request(&self.direct, &self.pipe, &self.controller, &self.secret, name, url, timeout).await
    }

    fn decorate_note(fallback: &str, dns: Option<&str>, enhance: Option<&str>) -> String {
    match (dns, enhance) {
        (Some(dns), Some(enhance)) => format!("{dns}\n{enhance}"),
        (Some(dns), None) => dns.to_string(),
        (None, Some(enhance)) => format!("{fallback}\n{enhance}"),
        (None, None) => fallback.to_string(),
    }
}

fn join_notes(&self, fallback: Option<String>) -> Option<String> {
        let dns = self.store.take_dns_notice();
        let enhance = self.store.take_enhance_notice();
        match (fallback, dns, enhance) {
            (_, Some(dns), Some(enhance)) => Some(format!("{dns}\n{enhance}")),
            (_, Some(dns), None) => Some(dns),
            (Some(fallback), None, Some(enhance)) => Some(format!("{fallback}\n{enhance}")),
            (None, None, Some(enhance)) => Some(enhance),
            (Some(fallback), None, None) => Some(fallback),
            (None, None, None) => None,
        }
    }

    async fn refresh_runtime(&mut self) -> Result<Option<String>> {
        let state = self.store.load();
        let Some(uid) = state.profiles.into_iter().find(|card| card.current).map(|card| card.uid) else {
            return Ok(None);
        };
        let verge = state.verge.clone();
        let path = self.store.write_runtime_from_profile(&uid, &verge)?;
        self.reload_path(&path).await?;
        self.restore_selected(&uid).await;
        Ok(self.join_notes(None))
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
            let (body, info, note) = self.download_profile(&source, &ProfileOption::default(), "direct").await?;
            let uid = self.store.import_local(&source, body, Some(source.clone()), info)?;
            let _ = self.store.ensure_links(&uid);
            let _ = self.store.note_profile_headers(&uid, note.home.as_deref(), note.interval);
            let current = self.store.load().profiles.into_iter().any(|item| item.uid == uid && item.current);
            if current { return self.activate_profile(&uid).await; }
            Ok(Effect::notice("订阅已导入"))
        } else {
            let path = std::path::PathBuf::from(&source);
            if !path.is_file() { anyhow::bail!("找不到订阅文件"); }
            let body = std::fs::read_to_string(&path).context("读取订阅文件失败")?;
            let uid = self.store.import_local(&source, body, None, TrafficInfo::default())?;
            let _ = self.store.ensure_links(&uid);
            Ok(Effect::notice("订阅已导入"))
        }
    }

    async fn download_profile(&self, url: &str, option: &ProfileOption, via: &str) -> Result<(String, TrafficInfo, FetchNote)> {
        let client = self.fetch_client(option, via)?;
        let agent = if option.user_agent.trim().is_empty() {
            concat!("clash-verge/", env!("CARGO_PKG_VERSION"))
        } else {
            option.user_agent.trim()
        };
        let response = client.get(url).header("user-agent", agent).send().await.context("导入订阅失败")?;
        if !response.status().is_success() { anyhow::bail!("导入订阅失败"); }
        let mut info = TrafficInfo::default();
        let mut note = FetchNote::default();
        for (key, value) in response.headers() {
            let key = key.as_str().to_ascii_lowercase();
            let Ok(text) = value.to_str() else { continue; };
            if key == "subscription-userinfo" || key.ends_with("-subscription-userinfo") {
                info = parse_subscription_info(text);
            } else if key == "profile-web-page-url" {
                let candidate = text.trim();
                if is_safe_http_url(candidate) {
                    note.home = Some(candidate.to_string());
                }
            } else if key == "profile-update-interval" {
                note.interval = text.parse::<u64>().ok().map(|hours| hours.saturating_mul(60));
            }
        }
        let body = response.text().await.context("读取订阅失败")?;
        let body = body.trim_start_matches('\u{feff}').to_string();
        let parsed = serde_yaml_ng::from_str::<serde_yaml_ng::Mapping>(&body).context("订阅内容不是有效的配置")?;
        let has_proxies = parsed.contains_key(serde_yaml_ng::Value::String("proxies".into()))
            || parsed.contains_key(serde_yaml_ng::Value::String("proxy-providers".into()));
        if !has_proxies { anyhow::bail!("订阅里没有节点或节点集合"); }
        Ok((body, info, note))
    }

    fn fetch_client(&self, option: &ProfileOption, via: &str) -> Result<Client> {
        let (clash, system) = match via {
            "direct" => (false, false),
            "proxy" if option.self_proxy => (true, false),
            "proxy" => (false, true),
            _ if option.self_proxy => (true, false),
            _ => (false, option.with_proxy),
        };
        let timeout = if option.timeout_seconds == 0 { 20 } else { option.timeout_seconds };
        let mut builder = Client::builder().timeout(Duration::from_secs(timeout)).danger_accept_invalid_certs(option.invalid_certs);
        if clash {
            let port = self.store.load().verge.mixed_port;
            builder = builder.proxy(Proxy::all(format!("http://127.0.0.1:{port}")).context("创建代理失败")?);
        } else if !system {
            builder = builder.no_proxy();
        }
        builder.build().context("创建下载客户端失败")
    }

    async fn update_profile(&mut self, uid: &str, via: &str, manual: bool) -> Result<Effect> {
        let card = self.store.profile_by_uid(uid)?;
        if card.url.is_empty() { anyhow::bail!("这个订阅没有更新地址"); }
        if !manual && !card.option.allow_auto {
            return Ok(Effect::notice("已跳过禁止自动更新的订阅"));
        }
        let (body, info, note) = self.download_profile(&card.url, &card.option, via).await?;
        self.store.save_profile_file(uid, &body)?;
        self.store.update_profile_meta(uid, &info)?;
        let _ = self.store.note_profile_headers(uid, note.home.as_deref(), note.interval);
        if card.current { let _ = self.activate_profile(uid).await; }
        Ok(Effect::notice("订阅已更新"))
    }

    async fn update_all(&mut self) -> Result<Effect> {
        let targets = self
            .store
            .load()
            .profiles
            .into_iter()
            .filter(|item| item.kind == "remote" && !item.url.is_empty() && item.option.allow_auto)
            .map(|item| (item.uid, item.name))
            .collect::<Vec<_>>();
        if targets.is_empty() {
            anyhow::bail!("没有可更新的远程订阅");
        }
        let mut ok_count = 0usize;
        let mut failures = Vec::new();
        for (uid, name) in targets {
            match self.update_profile(&uid, "saved", false).await {
                Ok(_) => ok_count += 1,
                Err(error) => failures.push(format!("{name}: {}", friendly(&error))),
            }
        }
        if failures.is_empty() {
            Ok(Effect::notice("订阅已全部更新"))
        } else {
            let summary = failures.join("；");
            if ok_count == 0 {
                anyhow::bail!("订阅更新全部失败（{} 个）：{summary}", failures.len());
            }
            anyhow::bail!("已更新 {ok_count} 个订阅，{} 个失败：{summary}", failures.len());
        }
    }

    async fn activate_profile(&mut self, uid: &str) -> Result<Effect> {
        self.store.set_current(uid)?;
        let verge = self.store.load().verge;
        let path = self.store.write_runtime_from_profile(uid, &verge)?;
        let dns = self.store.take_dns_notice();
        let enhance = self.store.take_enhance_notice();
        let ok_note = Self::decorate_note("订阅已切换", dns.as_deref(), enhance.as_deref());
        let fail_note = Self::decorate_note("订阅已切换，但内核没有响应", dns.as_deref(), enhance.as_deref());
        let names = runtime_node_names(&path);
        let reloaded = self.reload_path(&path).await.is_ok() && self.core_has_node(&names).await;
        if reloaded {
            self.restore_selected(uid).await;
            return Ok(Effect::notice(ok_note));
        }
        if original_app_running() {
            return Ok(Effect::notice("原版还在运行，订阅没有切到内核上"));
        }
        let mut snap = Snapshot::default();
        let (_, service_running) = service_state();
        if service_running && !self.prefer_sidecar {
            if let Some(mut child) = self.core.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
            self.pipe.clear();
            self.start_service_core_with_path(&mut snap, &verge, &path).await;
            if snap.core_ok && self.core_has_node(&names).await {
                self.restore_selected(uid).await;
                return Ok(Effect::notice(ok_note));
            }
            if !snap.core_message.is_empty() {
                return Ok(Effect::notice(snap.core_message));
            }
        }
        Ok(Effect::notice(fail_note))
    }

    async fn restore_selected(&self, uid: &str) {
        let Ok(card) = self.store.profile_by_uid(uid) else { return; };
        for (group, node) in card.selected {
            let _ = self.call("PUT", &format!("/proxies/{}", encode(&group)), Some(json!({"name": node}))).await;
        }
    }

    async fn group_now(&self, group: &str) -> String {
        self.get_json("/proxies")
            .await
            .ok()
            .and_then(|body| body["proxies"][group]["now"].as_str().map(str::to_string))
            .unwrap_or_default()
    }

    async fn close_matching(&self, previous: &str) {
        let Ok(body) = self.get_json("/connections").await else { return; };
        let Some(list) = body.get("connections").and_then(|value| value.as_array()) else { return; };
        for item in list {
            let id = item.get("id").and_then(|value| value.as_str()).unwrap_or("");
            let hit = item.get("chains").and_then(|value| value.as_array()).is_some_and(|chains| chains.iter().any(|chain| chain.as_str() == Some(previous)));
            if hit && !id.is_empty() {
                let _ = self.call("DELETE", &format!("/connections/{}", encode(id)), None).await;
            }
        }
    }

    async fn fetch_ip(&self) -> Result<IpInfo> {
        let client = self.proxied_client()?;
        let ua = concat!("clash-verge/", env!("CARGO_PKG_VERSION"));
        if let Ok(response) = client.get("https://api.ip.sb/geoip").header("user-agent", ua).send().await {
            if response.status().is_success() {
                if let Ok(body) = response.json::<Json>().await {
                    let ip = json_text(&body, "ip");
                    if !ip.is_empty() {
                        return Ok(IpInfo {
                            ip,
                            country: json_text(&body, "country"),
                            country_code: json_text(&body, "country_code"),
                            region: json_text(&body, "region"),
                            city: json_text(&body, "city"),
                            isp: json_text(&body, "isp"),
                            org: json_text(&body, "organization"),
                            asn: body["asn"].as_u64().map(|n| n.to_string()).unwrap_or_else(|| json_text(&body, "asn")),
                            timezone: json_text(&body, "timezone"),
                            longitude: body["longitude"].as_f64(),
                            latitude: body["latitude"].as_f64(),
                        });
                    }
                }
            }
        }
        let response = client
            .get("https://ipapi.co/json")
            .header("user-agent", ua)
            .send()
            .await
            .context("获取 IP 信息失败")?;
        let body: Json = response.json().await.context("获取 IP 信息失败")?;
        Ok(IpInfo {
            ip: json_text(&body, "ip"),
            country: json_text(&body, "country_name"),
            country_code: json_text(&body, "country_code"),
            region: json_text(&body, "region"),
            city: json_text(&body, "city"),
            isp: json_text(&body, "org"),
            org: json_text(&body, "org"),
            asn: json_text(&body, "asn"),
            timezone: json_text(&body, "timezone"),
            longitude: body["longitude"].as_f64(),
            latitude: body["latitude"].as_f64(),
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
#[derive(Clone)]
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
    if let Some(files) = effect.webdav { let _ = tx.send(Event::Webdav(files)); }
    if let Some(action) = effect.window { let _ = tx.send(Event::Window(action)); }
    let update_asset = effect.update_asset.clone();
    if let Some(url) = effect.update { let _ = tx.send(Event::UpdateAvailable { url, asset: update_asset.clone().unwrap_or_default() }); }
    else if update_asset.is_some() { let _ = tx.send(Event::UpdateAvailable { url: String::new(), asset: update_asset.unwrap_or_default() }); }
    if let Some(source) = effect.dns_prompt { let _ = tx.send(Event::DnsPrompt(source)); }
    if let Some(rows) = effect.ifaces { let _ = tx.send(Event::Ifaces(rows)); }
}

async fn delay_request_once(client: &Client, pipe: &str, controller: &str, secret: &str, name: &str, url: &str, timeout: u64) -> i64 {
    let path = format!("/proxies/{}/delay?timeout={timeout}&url={}", encode(name), encode(url));
    let Ok((status, body)) = api_call(client, pipe, controller, secret, "GET", &path, None).await else { return 0; };
    if !(200..300).contains(&status) { return 0; }
    serde_json::from_slice::<Json>(&body).ok().and_then(|item| item["delay"].as_i64()).unwrap_or(0)
}

async fn delay_request(client: &Client, pipe: &str, controller: &str, secret: &str, name: &str, url: &str, timeout: u64) -> i64 {
    let first = delay_request_once(client, pipe, controller, secret, name, url, timeout).await;
    if first > 0 {
        return first;
    }
    // Retry once on transient timeout/failure to match upstream delay resilience.
    tokio::time::sleep(Duration::from_millis(120)).await;
    delay_request_once(client, pipe, controller, secret, name, url, timeout).await
}

const MAX_PIPE_BUF: usize = 16 * 1024 * 1024;

fn connect_controller(controller: &str) -> String {
    let trimmed = controller.trim();
    if let Some(port) = trimmed.strip_prefix("0.0.0.0:") {
        return format!("127.0.0.1:{port}");
    }
    if let Some(port) = trimmed.strip_prefix("[::]:") {
        return format!("127.0.0.1:{port}");
    }
    if let Some(port) = trimmed.strip_prefix("[0:0:0:0:0:0:0:0]:") {
        return format!("127.0.0.1:{port}");
    }
    if let Some(port) = trimmed.strip_prefix(':') {
        return format!("127.0.0.1:{port}");
    }
    if trimmed == "0.0.0.0" || trimmed == "[::]" || trimmed == "::" {
        return "127.0.0.1:9097".into();
    }
    trimmed.to_string()
}

async fn api_call(client: &Client, pipe: &str, controller: &str, secret: &str, method: &str, path: &str, body: Option<Vec<u8>>) -> Result<(u16, Vec<u8>)> {
    if !pipe.is_empty() {
        return pipe_http(pipe, secret, method, path, body).await;
    }
    let method = reqwest::Method::from_bytes(method.as_bytes()).context("无效请求")?;
    let host = connect_controller(controller);
    let mut request = client.request(method, format!("http://{host}{path}"));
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
    let mut candidates = Vec::new();
    if let Ok(pipe) = crate::elevate::service_mihomo_pipe() {
        candidates.push(pipe);
    }
    if let Ok(pipe) = crate::elevate::sidecar_mihomo_pipe()
        && !candidates.contains(&pipe)
    {
        candidates.push(pipe);
    }
    for pipe in mihomo_pipes() {
        if !candidates.contains(&pipe) {
            candidates.push(pipe);
        }
    }
    for pipe in &candidates {
        if let Ok((status, _)) = pipe_http(pipe, secret, "GET", "/version", None).await
            && (200..300).contains(&status)
        {
            return Some(pipe.clone());
        }
    }
    None
}

fn is_pipe_busy_os_error(code: Option<i32>) -> bool {
    // Windows ERROR_PIPE_BUSY (231): pipe exists, all server instances are momentarily busy.
    code == Some(231)
}

#[cfg(windows)]
async fn open_pipe_async(pipe: &str) -> Result<tokio::net::windows::named_pipe::NamedPipeClient> {
    use tokio::net::windows::named_pipe::ClientOptions;

    const DELAYS_MS: [u64; 16] = [15, 25, 40, 60, 80, 100, 120, 150, 150, 150, 150, 150, 150, 150, 150, 150];
    let mut attempt = 0;
    loop {
        match ClientOptions::new().open(pipe) {
            Ok(client) => return Ok(client),
            Err(error) if is_pipe_busy_os_error(error.raw_os_error()) && attempt < DELAYS_MS.len() => {
                tokio::time::sleep(Duration::from_millis(DELAYS_MS[attempt])).await;
                attempt += 1;
            }
            Err(error) => return Err(error).with_context(|| format!("无法连接内核 {pipe}")),
        }
    }
}

#[cfg(windows)]
fn open_pipe_blocking(pipe: &str) -> std::io::Result<std::fs::File> {
    const DELAYS_MS: [u64; 15] = [20, 40, 60, 80, 100, 120, 150, 150, 150, 150, 150, 150, 150, 150, 150];
    let mut attempt = 0;
    loop {
        match std::fs::OpenOptions::new().read(true).write(true).open(pipe) {
            Ok(file) => return Ok(file),
            Err(error) if is_pipe_busy_os_error(error.raw_os_error()) && attempt < DELAYS_MS.len() => {
                std::thread::sleep(Duration::from_millis(DELAYS_MS[attempt]));
                attempt += 1;
            }
            Err(error) => return Err(error),
        }
    }
}

fn mihomo_pipes() -> Vec<String> {
    #[cfg(windows)]
    {
        let mut names = Vec::new();
        let root = r"\\.\pipe\";
        if let Ok(entries) = std::fs::read_dir(root) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.starts_with("verge-mihomo") {
                    names.push(format!(r"\\.\pipe\{name}"));
                }
            }
        }
        names.sort_by_key(|pipe| if pipe.contains("production") { 0 } else { 1 });
        return names;
    }
    #[cfg(not(windows))]
    Vec::new()
}

async fn pipe_http(pipe: &str, secret: &str, method: &str, path: &str, body: Option<Vec<u8>>) -> Result<(u16, Vec<u8>)> {
    #[cfg(windows)]
    {
        use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
        let mut client = open_pipe_async(pipe).await?;
        let request = http_bytes(method, path, secret, body.as_deref());
        let outcome = tokio::time::timeout(Duration::from_secs(5), async {
            client.write_all(&request).await.context("写入内核请求失败")?;
            let mut buf = Vec::new();
            let mut tmp = [0u8; 8192];
            loop {
                if let Some(parsed) = complete_http(&buf) {
                    return Ok(parsed);
                }
                let read = client.read(&mut tmp).await.context("读取内核响应失败")?;
                if read == 0 {
                    return try_parse_http(&buf).context("内核不完整响应");
                }
                if buf.len().saturating_add(read) > MAX_PIPE_BUF {
                    anyhow::bail!("内核响应过大");
                }
                buf.extend_from_slice(&tmp[..read]);
            }
        })
        .await;
        return match outcome {
            Ok(parsed) => parsed,
            Err(_) => anyhow::bail!("内核没有响应"),
        };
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


fn complete_http(buf: &[u8]) -> Option<(u16, Vec<u8>)> {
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
        return (rest.len() >= length).then(|| (status, rest[..length].to_vec()));
    }
    if matches!(status, 204 | 304) {
        return Some((status, Vec::new()));
    }
    None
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
    // 204 No Content is a finished response: headers, then a closed empty body.
    if rest.is_empty() {
        return Some((status, Vec::new()));
    }
    Some((status, rest.to_vec()))
}

fn decode_chunks(mut input: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    loop {
        let line_end = input.windows(2).position(|item| item == b"\r\n")?;
        let size_text = std::str::from_utf8(input.get(..line_end)?).ok()?.split(';').next()?.trim();
        let size = usize::from_str_radix(size_text, 16).ok()?;
        let body_start = line_end.checked_add(2)?;
        input = input.get(body_start..)?;
        if size == 0 {
            return Some(out);
        }
        let need = size.checked_add(2)?;
        if out.len().checked_add(size)? > MAX_PIPE_BUF || input.len() < need {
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
                tfo: node.and_then(|item| item["tfo"].as_bool()).unwrap_or(false),
                xudp: node.and_then(|item| item["xudp"].as_bool()).unwrap_or(false),
                mptcp: node.and_then(|item| item["mptcp"].as_bool()).unwrap_or(false),
                smux: node.and_then(|item| item["smux"].as_bool()).unwrap_or(false),
                delay: node.and_then(|item| item["history"].as_array()).and_then(|history| history.last()).and_then(|entry| entry["delay"].as_i64()),
            }
        }).collect()).unwrap_or_default();
        ProxyGroup {
            kind: item["type"].as_str().unwrap_or("").to_string(),
            now: item["now"].as_str().unwrap_or("").to_string(),
            fixed: item["fixed"].as_str().unwrap_or("").to_string(),
            icon: item["icon"].as_str().unwrap_or("").to_string(),
            hidden: item["hidden"].as_bool().unwrap_or(false),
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
        let dest_port = json_scalar(&meta["destinationPort"]);
        let raw_host = meta["host"].as_str().unwrap_or("").to_string();
        let dest_ip = meta["destinationIP"].as_str().unwrap_or("").to_string();
        let remote_dest = meta["remoteDestination"].as_str().unwrap_or("").to_string();
        let src_ip = json_scalar(&meta["sourceIP"]);
        let src_port = json_scalar(&meta["sourcePort"]);
        let process_name = meta["process"].as_str().unwrap_or("").to_string();
        let process_path = meta["processPath"].as_str().unwrap_or("").to_string();
        let host_name = if !raw_host.is_empty() {
            raw_host.as_str()
        } else if !dest_ip.is_empty() {
            dest_ip.as_str()
        } else {
            remote_dest.as_str()
        };
        let destination = if !dest_ip.is_empty() {
            join_host(&dest_ip, &dest_port)
        } else {
            join_host(&remote_dest, &dest_port)
        };
        let chains = item["chains"].as_array().map(|list| list.iter().filter_map(|entry| entry.as_str()).collect::<Vec<_>>().join(" -> ")).unwrap_or_default();
        let rule_name = item["rule"].as_str().unwrap_or("");
        let rule_payload = item["rulePayload"].as_str().unwrap_or("").to_string();
        let rule = if rule_name.is_empty() {
            String::new()
        } else if rule_payload.is_empty() {
            rule_name.to_string()
        } else {
            format!("{rule_name}({rule_payload})")
        };
        ConnectionRow {
            id: item["id"].as_str().unwrap_or("").to_string(),
            host: join_host(host_name, &dest_port),
            raw_host,
            process: if !process_name.is_empty() { process_name } else { process_path.clone() },
            process_path,
            network: meta["network"].as_str().unwrap_or("").to_string(),
            kind: meta["type"].as_str().unwrap_or("").to_string(),
            rule,
            rule_payload,
            chains,
            upload: item["upload"].as_u64().unwrap_or(0),
            download: item["download"].as_u64().unwrap_or(0),
            upload_speed: 0,
            download_speed: 0,
            source: join_host(&src_ip, &src_port),
            source_ip: src_ip,
            source_port: src_port,
            destination,
            destination_ip: dest_ip,
            destination_port: dest_port,
            remote_destination: remote_dest,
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
        let Ok(mut file) = open_pipe_blocking(pipe) else { return };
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
            if buf.len().saturating_add(read) > MAX_PIPE_BUF {
                break;
            }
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
        if buf.len() > 4096 {
            return Chunk::Done;
        }
        return Chunk::NeedMore;
    };
    let Ok(size_line) = std::str::from_utf8(&buf[..line_end]) else {
        return Chunk::Done;
    };
    let Some(size_text) = size_line.split(';').next() else {
        return Chunk::Done;
    };
    let Ok(size) = usize::from_str_radix(size_text.trim(), 16) else {
        return Chunk::Done;
    };
    if size > MAX_PIPE_BUF {
        return Chunk::Done;
    }
    let Some(start) = line_end.checked_add(2) else {
        return Chunk::Done;
    };
    let Some(data_end) = start.checked_add(size) else {
        return Chunk::Done;
    };
    let Some(total) = data_end.checked_add(2) else {
        return Chunk::Done;
    };
    if buf.len() < total {
        return Chunk::NeedMore;
    }
    if &buf[data_end..total] != b"\r\n" {
        return Chunk::Done;
    }
    let data = buf[start..data_end].to_vec();
    buf.drain(..total);
    if size == 0 { Chunk::Done } else { Chunk::Data(data) }
}

async fn stream_traffic(watch: tokio::sync::watch::Receiver<LiveTarget>, tx: std::sync::mpsc::Sender<Event>) {
    stream_socket(watch, tx, "traffic", |text, tx| {
        if let Ok(body) = serde_json::from_str::<Json>(text) {
            let up = body["up"].as_u64().unwrap_or(0);
            let down = body["down"].as_u64().unwrap_or(0);
            crate::tray::note_speed(up, down);
            let _ = tx.send(Event::Traffic { up, down });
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
    const MIN_BACKOFF: Duration = Duration::from_millis(500);
    const MAX_BACKOFF: Duration = Duration::from_secs(5);
    const STABLE_AFTER: Duration = Duration::from_secs(5);
    let mut backoff = MIN_BACKOFF;

    loop {
        let target = watch.borrow().clone();
        if target.controller.is_empty() && target.pipe.is_empty() {
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_secs(1)) => {}
                changed = watch.changed() => { if changed.is_err() { return; } }
            }
            continue;
        }
        if !target.pipe.is_empty() {
            let path = if kind == "logs" {
                format!("/logs?level={}", encode(&target.log_level))
            } else {
                format!("/{kind}")
            };
            let started = Instant::now();
            let mut target_changed = false;
            tokio::select! {
                _ = stream_pipe(&target.pipe, &target.secret, &path, &tx, &mut on_text) => {}
                changed = watch.changed() => {
                    if changed.is_err() { return; }
                    target_changed = true;
                }
            }
            if target_changed {
                backoff = MIN_BACKOFF;
                continue;
            }
            if started.elapsed() >= STABLE_AFTER {
                backoff = MIN_BACKOFF;
            }
            tokio::select! {
                _ = tokio::time::sleep(backoff) => {}
                changed = watch.changed() => {
                    if changed.is_err() { return; }
                    backoff = MIN_BACKOFF;
                    continue;
                }
            }
            backoff = (backoff * 2).min(MAX_BACKOFF);
            continue;
        }
        let host = connect_controller(&target.controller);
        let level = if kind == "logs" { format!("&level={}", encode(&target.log_level)) } else { String::new() };
        let url = format!("ws://{}/{}?token={}{}", host, kind, encode(&target.secret), level);
        let mut target_changed = false;
        if let Ok((mut socket, _)) = connect_async(&url).await {
            let connected_at = Instant::now();
            loop {
                tokio::select! {
                    changed = watch.changed() => {
                        if changed.is_err() { return; }
                        target_changed = true;
                        break;
                    }
                    message = socket.next() => {
                        match message {
                            Some(Ok(message)) => {
                                if connected_at.elapsed() >= STABLE_AFTER {
                                    backoff = MIN_BACKOFF;
                                }
                                if let Ok(text) = message.into_text() {
                                    on_text(&text.to_string(), &tx);
                                }
                            }
                            _ => break,
                        }
                    }
                }
            }
            if connected_at.elapsed() >= STABLE_AFTER {
                backoff = MIN_BACKOFF;
            }
        }
        if target_changed {
            backoff = MIN_BACKOFF;
            continue;
        }
        tokio::select! {
            _ = tokio::time::sleep(backoff) => {}
            changed = watch.changed() => {
                if changed.is_err() { return; }
                backoff = MIN_BACKOFF;
                continue;
            }
        }
        backoff = (backoff * 2).min(MAX_BACKOFF);
    }
}

fn unix_now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|time| time.as_secs() as i64).unwrap_or(0)
}

fn profile_due(card: &ProfileCard, now: i64, attempted: Option<i64>) -> bool {
    if card.kind != "remote" || card.url.is_empty() || !card.option.allow_auto || card.option.update_interval == 0 {
        return false;
    }
    let interval = (card.option.update_interval as i64).saturating_mul(60);
    let anchor = card.updated.unwrap_or(0).max(attempted.unwrap_or(0));
    now >= anchor.saturating_add(interval)
}

fn bypass_ok(text: &str) -> bool {
    let text = text.trim();
    if text.is_empty() {
        return true;
    }
    let sep = if cfg!(windows) { ';' } else { ',' };
    let mut parts = text.split(sep).map(str::trim).collect::<Vec<_>>();
    if parts.last().is_some_and(|part| part.is_empty()) {
        parts.pop();
    }
    !parts.is_empty() && parts.iter().all(|part| bypass_part(part))
}

fn bypass_part(part: &str) -> bool {
    matches!(part, "localhost" | "<local>" | "localdomain") || is_domain(part) || is_ipv4(part) || is_ipv6(part)
}

fn is_domain(part: &str) -> bool {
    domain_from(part.to_ascii_lowercase().as_bytes(), 0)
}

fn domain_from(bytes: &[u8], index: usize) -> bool {
    if index >= bytes.len() || index > 253 {
        return false;
    }
    if is_tld(bytes, index) {
        return true;
    }
    if bytes[index] == b'*' && domain_from(bytes, index + 1) {
        return true;
    }
    if let Some(next) = label_dot(bytes, index) {
        return domain_from(bytes, next);
    }
    false
}

fn is_tld(bytes: &[u8], index: usize) -> bool {
    let rest = &bytes[index..];
    if rest == b"*" {
        return true;
    }
    let (body, star) = rest.strip_suffix(b"*").map(|body| (body, true)).unwrap_or((rest, false));
    let _ = star;
    (2..=64).contains(&body.len()) && body.iter().all(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
}

fn label_dot(bytes: &[u8], index: usize) -> Option<usize> {
    let mut cursor = index;
    if cursor >= bytes.len() || !is_label_byte(bytes[cursor]) {
        return None;
    }
    while cursor < bytes.len() && is_label_byte(bytes[cursor]) {
        cursor += 1;
    }
    if cursor < bytes.len() && bytes[cursor] == b'.' && cursor > index {
        Some(cursor + 1)
    } else {
        None
    }
}

fn is_label_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'*'
}

fn is_ipv4(part: &str) -> bool {
    let (addr, cidr) = split_cidr(part);
    if cidr.is_some() && cfg!(windows) {
        return false;
    }
    if let Some(cidr) = cidr {
        let Ok(bits) = cidr.parse::<u8>() else { return false };
        if bits > 32 {
            return false;
        }
    }
    let nums = addr.split('.').collect::<Vec<_>>();
    nums.len() == 4 && nums.iter().all(|item| !item.is_empty() && item.len() <= 3 && item.chars().all(|ch| ch.is_ascii_digit()))
}

fn is_ipv6(part: &str) -> bool {
    let (addr, cidr) = split_cidr(part);
    if cidr.is_some() && cfg!(windows) {
        return false;
    }
    if let Some(cidr) = cidr {
        if cidr.is_empty() || cidr.len() > 3 || !cidr.chars().all(|ch| ch.is_ascii_digit()) {
            return false;
        }
    }
    addr.chars().filter(|ch| *ch == ':').count() >= 2 && addr.chars().all(|ch| ch.is_ascii_hexdigit() || ch == ':')
}

fn split_cidr(part: &str) -> (&str, Option<&str>) {
    match part.split_once('/') {
        Some((addr, cidr)) => (addr, Some(cidr)),
        None => (part, None),
    }
}

fn os_proxy_view() -> (bool, String, String) {
    #[cfg(windows)]
    {
        let hkcu = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
        let Ok(key) = hkcu.open_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Internet Settings") else { return (false, String::new(), String::new()) };
        let enabled = key.get_value::<u32, _>("ProxyEnable").unwrap_or(0) != 0;
        let server = key.get_value::<String, _>("ProxyServer").unwrap_or_default();
        let pac = key.get_value::<String, _>("AutoConfigURL").unwrap_or_default();
        return (enabled, server, pac);
    }
    #[cfg(not(windows))]
    { (false, String::new(), String::new()) }
}

fn apply_os_proxy(verge: &VergeView) -> Result<()> {
    publish_pac(verge);
    let pac = verge.system_proxy && verge.proxy_auto_config;
    if pac && !ensure_pac_server() {
        anyhow::bail!("无法启动 PAC 服务");
    }
    let host = proxy_host(verge);
    set_system_proxy(verge.system_proxy, pac, &host, verge.mixed_port, &effective_bypass(verge), "http://127.0.0.1:33331/pac")
}

fn publish_pac(verge: &VergeView) {
    let body = render_pac(&verge.pac_file_content, &proxy_host(verge), verge.mixed_port);
    if let Ok(mut slot) = pac_slot().lock() {
        *slot = body;
    }
}

fn proxy_host(verge: &VergeView) -> String {
    let host = verge.proxy_host.trim();
    if host.is_empty() || host == "0.0.0.0" { "127.0.0.1".into() } else { host.into() }
}

fn effective_bypass(verge: &VergeView) -> String {
    let custom = verge.bypass.trim();
    if !verge.use_default_bypass {
        return if custom.is_empty() { DEFAULT_BYPASS.into() } else { custom.into() };
    }
    if custom.is_empty() || custom == DEFAULT_BYPASS {
        return DEFAULT_BYPASS.into();
    }
    format!("{DEFAULT_BYPASS};{custom}")
}

const DEFAULT_BYPASS: &str = "localhost;127.*;192.168.*;10.*;172.16.*;172.17.*;172.18.*;172.19.*;172.20.*;172.21.*;172.22.*;172.23.*;172.24.*;172.25.*;172.26.*;172.27.*;172.28.*;172.29.*;172.30.*;172.31.*;*.local;<local>";
const PAC_TEMPLATE: &str = "function FindProxyForURL(url, host) {\n  return \"PROXY %proxy_host%:%mixed-port%; SOCKS5 %proxy_host%:%mixed-port%; DIRECT;\";\n}\n";

pub fn pac_source(raw: &str) -> String {
    if raw.trim().is_empty() { PAC_TEMPLATE.to_string() } else { raw.to_string() }
}

fn render_pac(raw: &str, host: &str, port: u16) -> String {
    let raw = if raw.trim().is_empty() { PAC_TEMPLATE } else { raw };
    raw.replace("%mixed-port%", &port.to_string()).replace("%proxy_host%", host)
}

fn pac_slot() -> &'static Mutex<String> {
    static SLOT: OnceLock<Mutex<String>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(String::new()))
}

fn ensure_pac_server() -> bool {
    static STARTED: Mutex<Option<()>> = Mutex::new(None);
    let mut started = STARTED.lock().unwrap_or_else(|err| err.into_inner());
    if started.is_some() {
        return true;
    }
    if let Ok(mut slot) = pac_slot().lock() {
        if slot.is_empty() {
            *slot = render_pac("", "127.0.0.1", 7897);
        }
    }
    match std::net::TcpListener::bind("127.0.0.1:33331") {
        Ok(listener) => {
            std::thread::spawn(move || pac_loop(listener));
            *started = Some(());
            true
        }
        Err(_) => false,
    }
}

fn pac_host_is_loopback(request: &str) -> bool {
    let first_line = request.split("\r\n").next().unwrap_or("");
    let is_http11 = first_line.contains("HTTP/1.1");
    for line in request.split("\r\n").skip(1) {
        if line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':')
            && name.trim().eq_ignore_ascii_case("host")
        {
            let host = value.trim();
            let bare = if let Some(rest) = host.strip_prefix('[') {
                rest.split(']').next().unwrap_or("")
            } else {
                host.split(':').next().unwrap_or("")
            };
            return bare.eq_ignore_ascii_case("localhost") || bare == "127.0.0.1" || bare == "::1";
        }
    }
    // Reject HTTP/1.1 requests missing Host; allow legacy HTTP/1.0 without Host.
    !is_http11
}

fn pac_loop(listener: std::net::TcpListener) {
    for mut stream in listener.incoming().flatten() {
        let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
        let mut buf = [0u8; 2048];
        let n = stream.read(&mut buf).unwrap_or(0);
        if n == 0 {
            continue;
        }
        let request = String::from_utf8_lossy(&buf[..n]);
        if !pac_host_is_loopback(&request) {
            let _ = stream.write_all(
                b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            );
            continue;
        }
        let body = pac_slot().lock().map(|slot| slot.clone()).unwrap_or_default();
        let header = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/x-ns-proxy-autoconfig\r\nCache-Control: no-cache, no-store, must-revalidate\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        let _ = stream.write_all(header.as_bytes());
        let _ = stream.write_all(body.as_bytes());
    }
}

/// Best-effort OS proxy disable used on shutdown, WM_ENDSESSION, and panic without mutating verge.yaml.
pub fn reset_os_proxy_sync() {
    #[cfg(windows)]
    {
        let hkcu = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
        let Ok(key) = hkcu.open_subkey_with_flags(
            "Software\\Microsoft\\Windows\\CurrentVersion\\Internet Settings",
            winreg::enums::KEY_READ | winreg::enums::KEY_WRITE,
        ) else {
            return;
        };
        let enabled = key.get_value::<u32, _>("ProxyEnable").unwrap_or(0) != 0;
        let server = key.get_value::<String, _>("ProxyServer").unwrap_or_default();
        let pac = key.get_value::<String, _>("AutoConfigURL").unwrap_or_default();
        if !enabled && pac.is_empty() {
            return;
        }
        let verge = Store::new().load().verge;
        let expected = format!("{}:{}", proxy_host(&verge), verge.mixed_port);
        let loopback = format!("127.0.0.1:{}", verge.mixed_port);
        let localhost = format!("localhost:{}", verge.mixed_port);
        let is_ours = verge.system_proxy
            || pac.contains("127.0.0.1:33331")
            || (enabled
                && (server.eq_ignore_ascii_case(&expected)
                    || server.eq_ignore_ascii_case(&loopback)
                    || server.eq_ignore_ascii_case(&localhost)));
        if !is_ours {
            return;
        }
        let _ = key.set_value("ProxyEnable", &0u32);
        let _ = key.delete_value("AutoConfigURL");
        refresh_internet_settings();
    }
}

pub fn emergency_clear_os_proxy() {
    reset_os_proxy_sync();
}

fn set_system_proxy(on: bool, pac: bool, host: &str, port: u16, bypass: &str, pac_url: &str) -> Result<()> {
    #[cfg(windows)]
    {
        let hkcu = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
        let (key, _) = hkcu.create_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Internet Settings").context("无法修改系统代理")?;
        if !on {
            key.set_value("ProxyEnable", &0u32).context("无法修改系统代理")?;
            let _ = key.delete_value("AutoConfigURL");
        } else if pac {
            key.set_value("ProxyEnable", &0u32).context("无法修改系统代理")?;
            key.set_value("AutoConfigURL", &pac_url).context("无法修改系统代理")?;
            key.set_value("ProxyOverride", &bypass).context("无法修改系统代理")?;
        } else {
            let _ = key.delete_value("AutoConfigURL");
            key.set_value("ProxyEnable", &1u32).context("无法修改系统代理")?;
            key.set_value("ProxyServer", &format!("{host}:{port}")).context("无法修改系统代理")?;
            key.set_value("ProxyOverride", &bypass).context("无法修改系统代理")?;
        }
        refresh_internet_settings();
        return Ok(());
    }
    #[cfg(not(windows))]
    {
        let _ = (on, pac, host, port, bypass, pac_url);
        anyhow::bail!("请在系统设置中修改代理");
    }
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
            let quoted = format!("\"{}\"", exe.display());
            key.set_value("Clash Verge GPUI", &quoted).context("无法修改开机自启")?;
        } else {
            let _ = key.delete_value("Clash Verge GPUI");
        }
        // Clean up legacy unquoted entry only if it belongs to clash-verge-gpui.exe.
        if let Ok(legacy) = key.get_value::<String, _>("Clash Verge") {
            if legacy.to_ascii_lowercase().contains("clash-verge-gpui.exe") {
                let _ = key.delete_value("Clash Verge");
            }
        }
        return Ok(());
    }
    #[cfg(not(windows))]
    { let _ = on; anyhow::bail!("请在系统设置中修改开机自启"); }
}


fn mihomo_running(preferred: &str) -> bool {
    let mut targets = core_file_names(preferred);
    for extra in ["verge-mihomo.exe", "verge-mihomo-alpha.exe", "mihomo.exe"] {
        if !targets.iter().any(|name| name.eq_ignore_ascii_case(extra)) {
            targets.push(extra.to_string());
        }
    }
    let Ok(output) = command("tasklist").args(["/FO", "CSV", "/NH"]).output() else {
        return false;
    };
    let text = String::from_utf8_lossy(&output.stdout);
    text.lines().any(|line| {
        let image = line.trim().trim_start_matches('"').split('"').next().unwrap_or("");
        targets.iter().any(|target| target.eq_ignore_ascii_case(image))
    })
}

fn tun_adapter_matches(netsh_output: &str, device: &str) -> bool {
    let mut names = vec!["meta".to_string(), "mihomo".to_string(), "wintun".to_string()];
    let device = device.trim().to_ascii_lowercase();
    if !device.is_empty() && !names.contains(&device) {
        names.push(device);
    }
    for line in netsh_output.lines() {
        let lower = line.to_ascii_lowercase();
        let connected = lower.contains("connected") && !lower.contains("disconnected")
            || (line.contains("已连接") && !line.contains("已断开"));
        if !connected {
            continue;
        }
        // Interface name is everything after the first three columns in `netsh interface show interface`.
        let mut parts = lower.split_whitespace();
        let Some(_) = parts.next() else { continue };
        let Some(_) = parts.next() else { continue };
        let Some(_) = parts.next() else { continue };
        let iface = parts.collect::<Vec<_>>().join(" ");
        if iface.is_empty() {
            continue;
        }
        if names.iter().any(|name| iface == *name || iface.contains("wintun") || iface.contains("mihomo")) {
            return true;
        }
    }
    false
}

fn tun_adapter_present(device: &str) -> bool {
    let Ok(output) = command("netsh").args(["interface", "show", "interface"]).output() else {
        return false;
    };
    let text = String::from_utf8_lossy(&output.stdout);
    tun_adapter_matches(&text, device)
}

fn command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut command = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW alone suppresses console window creation (do not combine with DETACHED_PROCESS).
        command.creation_flags(0x08000000);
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
    const SERVICE_RUNNING: u32 = 0x00000004;

    unsafe {
        let scm = OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_CONNECT);
        if scm.is_null() {
            return (false, false);
        }
        let mut installed = false;
        let mut running = false;
        for name in ["clash_verge_service", "clash-verge-service", "ClashVergeService"] {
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
            if QueryServiceStatus(service, &mut status) != 0 && status.current_state == SERVICE_RUNNING {
                running = true;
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

fn seed_geo_assets(home: &Path) {
    let _ = std::fs::create_dir_all(home);
    for name in crate::elevate::GEO_ASSETS {
        let dest = home.join(name);
        if dest.is_file() {
            continue;
        }
        if let Some(src) = find_tool(name) {
            let _ = std::fs::copy(src, dest);
        }
    }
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
            let min_size = std::mem::size_of::<QueryServiceConfig>();
            if (needed as usize) >= min_size {
                // Align backing storage for QueryServiceConfig pointer fields.
                let words = (needed as usize).div_ceil(std::mem::size_of::<usize>());
                let mut buf = vec![0usize; words];
                let byte_len = (buf.len() * std::mem::size_of::<usize>()) as u32;
                let mut actual = 0u32;
                if QueryServiceConfigW(service, buf.as_mut_ptr().cast::<u8>(), byte_len, &mut actual) != 0 {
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

pub fn diagnostic_text(service_running: bool, core_ok: bool, core_message: &str) -> String {
    let (name, version, kernel) = system_facts();
    let mode = if service_running { "Service" } else { "Sidecar" };
    let core = if core_ok { "running" } else if core_message.is_empty() { "not running" } else { core_message };
    format!(
        "System Name: {name}\nSystem Version: {version}\nSystem kernel Version: {kernel}\nSystem Arch: {}\nVerge Version: {}\nRunning Mode: {mode}\nIs Admin: {}\nCore: {core}",
        std::env::consts::ARCH,
        env!("CARGO_PKG_VERSION"),
        is_admin(),
    )
}

fn system_facts() -> (String, String, String) {
    #[cfg(windows)]
    {
        let hive = winreg::RegKey::predef(winreg::enums::HKEY_LOCAL_MACHINE);
        if let Ok(key) = hive.open_subkey("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion") {
            let product = key.get_value::<String, _>("ProductName").unwrap_or_else(|_| "Windows".into());
            let display = key.get_value::<String, _>("DisplayVersion").unwrap_or_default();
            let build = key.get_value::<String, _>("CurrentBuild").unwrap_or_default();
            let version = if display.is_empty() { product.clone() } else { format!("{product} {display}") };
            return ("Windows".into(), version, build);
        }
    }
    (std::env::consts::OS.into(), String::new(), String::new())
}

fn is_admin() -> bool {
    #[cfg(windows)]
    {
        #[link(name = "shell32")]
        unsafe extern "system" {
            fn IsUserAnAdmin() -> i32;
        }
        unsafe { IsUserAnAdmin() != 0 }
    }
    #[cfg(not(windows))]
    {
        false
    }
}


pub fn cached_icon_asset(url: &str) -> Option<String> {
    let hash = icon_hash(url);
    let dir = crate::store::app_home().join("icons").join("cache");
    for ext in ["png", "jpg", "webp", "gif", "ico", "svg"] {
        let name = format!("{hash}.{ext}");
        if dir.join(&name).is_file() {
            return Some(format!("icon-cache/{name}"));
        }
    }
    None
}

pub fn store_inline_svg(markup: &str) -> Option<String> {
    let markup = markup.trim();
    if markup.len() > 256 * 1024 || !markup.to_ascii_lowercase().starts_with("<svg") {
        return None;
    }
    let hash = icon_hash(markup);
    let dir = crate::store::app_home().join("icons").join("cache");
    let name = format!("{hash}.svg");
    let path = dir.join(&name);
    if !path.is_file() {
        crate::store::atomic_write(&path, markup.as_bytes()).ok()?;
    }
    Some(format!("icon-cache/{name}"))
}

fn queue_group_icons(client: &Client, groups: &[ProxyGroup]) {
    let urls = groups.iter().map(|group| group.icon.clone()).collect::<Vec<_>>();
    queue_icon_list(client, &urls);
}

const ICON_FAIL_COOLDOWN: Duration = Duration::from_secs(300);

fn is_public_ipv4(ip: std::net::Ipv4Addr) -> bool {
    let [a, b, ..] = ip.octets();
    !(ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_broadcast()
        || ip.is_documentation()
        || ip.is_unspecified()
        || ip.is_multicast()
        || a == 0
        || (a == 100 && (b & 0xc0) == 64)
        || a >= 240)
}

fn is_public_ip(ip: std::net::IpAddr) -> bool {
    match ip {
        std::net::IpAddr::V4(v4) => is_public_ipv4(v4),
        std::net::IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped().or_else(|| v6.to_ipv4()) {
                return is_public_ipv4(v4);
            }
            let seg = v6.segments();
            !(v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || (seg[0] & 0xfe00) == 0xfc00
                || (seg[0] & 0xffc0) == 0xfe80)
        }
    }
}

fn parse_public_icon_host(url: &str) -> Option<(String, u16)> {
    if !is_safe_http_url(url) {
        return None;
    }
    let parsed = reqwest::Url::parse(url.trim()).ok()?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return None;
    }
    let raw_host = parsed.host_str()?;
    let host = raw_host
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(raw_host)
        .trim_end_matches('.');
    if host.is_empty() {
        return None;
    }
    let lower = host.to_ascii_lowercase();
    if lower == "localhost"
        || lower.ends_with(".localhost")
        || lower.ends_with(".local")
        || lower.ends_with(".internal")
    {
        return None;
    }
    if let Ok(ip) = host.parse::<std::net::IpAddr>()
        && !is_public_ip(ip)
    {
        return None;
    }
    let port = parsed.port_or_known_default()?;
    Some((host.to_string(), port))
}

fn is_public_icon_url(url: &str) -> bool {
    parse_public_icon_host(url).is_some()
}

fn icon_client() -> Option<&'static Client> {
    static CLIENT: OnceLock<Option<Client>> = OnceLock::new();
    CLIENT
        .get_or_init(|| {
            let policy = reqwest::redirect::Policy::custom(|attempt| {
                if attempt.previous().len() > 5 || !is_public_icon_url(attempt.url().as_str()) {
                    attempt.stop()
                } else {
                    attempt.follow()
                }
            });
            Client::builder()
                .no_proxy()
                .timeout(Duration::from_secs(10))
                .redirect(policy)
                .build()
                .ok()
        })
        .as_ref()
}

fn queue_icon_list(client: &Client, urls: &[String]) {
    let mut started = 0;
    for url in urls.iter().take(40) {
        let url = url.trim();
        if !is_public_icon_url(url) {
            continue;
        }
        if cached_icon_asset(url).is_some() || icon_in_cooldown(url) || !mark_icon(url) {
            continue;
        }
        let client = icon_client().cloned().unwrap_or_else(|| client.clone());
        let url = url.to_string();
        tokio::spawn(async move {
            match fetch_icon(&client, &url).await {
                Ok((bytes, ext)) => {
                    if write_icon(&url, &ext, &bytes).is_err() {
                        record_icon_failure(&url);
                    }
                }
                Err(_) => record_icon_failure(&url),
            }
            clear_icon(&url);
        });
        started += 1;
        if started >= 2 {
            break;
        }
    }
}

fn icon_flights() -> &'static std::sync::Mutex<std::collections::HashSet<String>> {
    static FLIGHTS: OnceLock<std::sync::Mutex<std::collections::HashSet<String>>> = OnceLock::new();
    FLIGHTS.get_or_init(|| std::sync::Mutex::new(std::collections::HashSet::new()))
}

fn icon_failures() -> &'static std::sync::Mutex<HashMap<String, Instant>> {
    static FAILURES: OnceLock<std::sync::Mutex<HashMap<String, Instant>>> = OnceLock::new();
    FAILURES.get_or_init(|| std::sync::Mutex::new(HashMap::new()))
}

fn icon_in_cooldown(url: &str) -> bool {
    let Ok(mut slot) = icon_failures().lock() else { return false };
    if let Some(at) = slot.get(url) {
        if at.elapsed() < ICON_FAIL_COOLDOWN {
            return true;
        }
        slot.remove(url);
    }
    false
}

fn record_icon_failure(url: &str) {
    if let Ok(mut slot) = icon_failures().lock() {
        if slot.len() >= 256 {
            slot.retain(|_, at| at.elapsed() < ICON_FAIL_COOLDOWN);
        }
        slot.insert(url.to_string(), Instant::now());
    }
}

fn mark_icon(url: &str) -> bool {
    icon_flights().lock().map(|mut slot| slot.insert(url.to_string())).unwrap_or(false)
}

fn clear_icon(url: &str) {
    if let Ok(mut slot) = icon_flights().lock() {
        slot.remove(url);
    }
}

fn icon_hash(url: &str) -> String {
    let mut hash = 0xcbf29ce484222325u64;
    for byte in url.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}

async fn fetch_icon(client: &Client, url: &str) -> Result<(Vec<u8>, &'static str)> {
    const MAX_ICON_BYTES: usize = 1024 * 1024;
    let (host, port) = parse_public_icon_host(url).context("图标地址不允许")?;
    let mut resolved_any = false;
    for addr in tokio::net::lookup_host((host.as_str(), port))
        .await
        .context("图标地址解析失败")?
    {
        resolved_any = true;
        if !is_public_ip(addr.ip()) {
            anyhow::bail!("图标地址不允许访问内网");
        }
    }
    if !resolved_any {
        anyhow::bail!("图标地址解析失败");
    }
    let mut response = client.get(url).send().await.context("图标下载失败")?;
    if !response.status().is_success() {
        anyhow::bail!("图标下载失败");
    }
    if !is_public_icon_url(response.url().as_str())
        || response.remote_addr().is_some_and(|addr| !is_public_ip(addr.ip()))
    {
        anyhow::bail!("图标地址不允许访问内网");
    }
    if response.content_length().is_some_and(|len| len > MAX_ICON_BYTES as u64) {
        anyhow::bail!("图标过大");
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.context("图标下载失败")? {
        if bytes.len().saturating_add(chunk.len()) > MAX_ICON_BYTES {
            anyhow::bail!("图标过大");
        }
        bytes.extend_from_slice(&chunk);
    }
    let ext = icon_ext(&bytes).context("图标格式不支持")?;
    Ok((bytes, ext))
}

fn icon_ext(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG") {
        Some("png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("jpg")
    } else if bytes.starts_with(b"GIF8") {
        Some("gif")
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        Some("webp")
    } else if bytes.starts_with(&[0x00, 0x00, 0x01, 0x00]) {
        Some("ico")
    } else if is_svg(bytes) {
        Some("svg")
    } else {
        None
    }
}

fn is_svg(bytes: &[u8]) -> bool {
    let Ok(text) = std::str::from_utf8(bytes) else { return false };
    let lower = text.trim_start().to_ascii_lowercase();
    !lower.starts_with("<!doctype html") && !lower.starts_with("<html") && (lower.starts_with("<svg") || lower.contains("<svg"))
}

fn write_icon(url: &str, ext: &str, bytes: &[u8]) -> Result<()> {
    let dir = crate::store::app_home().join("icons").join("cache");
    let path = dir.join(format!("{}.{ext}", icon_hash(url)));
    crate::store::atomic_write(&path, bytes).context("保存图标失败")
}

pub fn pick_file(title: &str) -> Option<String> {
    #[cfg(windows)]
    {
        return pick_file_windows(title, "", false);
    }
    #[cfg(not(windows))]
    {
        let _ = title;
        None
    }
}

pub fn pick_save(title: &str, suggested: &str) -> Option<String> {
    #[cfg(windows)]
    {
        return pick_file_windows(title, suggested, true);
    }
    #[cfg(not(windows))]
    {
        let _ = (title, suggested);
        None
    }
}

fn launch_script(path: &str) {
    let path = path.trim();
    if path.is_empty() || !Path::new(path).is_file() {
        return;
    }
    #[cfg(windows)]
    {
        let file: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
        let op: Vec<u16> = "open".encode_utf16().chain(std::iter::once(0)).collect();
        #[link(name = "shell32")]
        unsafe extern "system" {
            fn ShellExecuteW(hwnd: *mut core::ffi::c_void, operation: *const u16, file: *const u16, params: *const u16, dir: *const u16, show: i32) -> isize;
        }
        unsafe { ShellExecuteW(std::ptr::null_mut(), op.as_ptr(), file.as_ptr(), std::ptr::null(), std::ptr::null(), 0); }
    }
    #[cfg(not(windows))]
    {
        let _ = command(path).spawn();
    }
}

fn is_safe_http_url(url: &str) -> bool {
    let trimmed = url.trim();
    if trimmed.is_empty() || trimmed.chars().any(|ch| ch.is_control()) {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://")
}

fn sanitize_download_filename(raw: &str) -> String {
    let mut clean: String = raw
        .trim()
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '_'))
        .collect();
    while clean.contains("..") {
        clean = clean.replace("..", ".");
    }
    let clean = clean.trim_matches('.').to_string();
    if clean.is_empty() || clean.len() > 128 {
        "Clash.Verge-setup.bin".into()
    } else {
        clean
    }
}

fn launch_local_file(path: &Path) -> Result<()> {
    if !path.is_file() {
        anyhow::bail!("找不到安装包");
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt as _;
        let file: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
        let op: Vec<u16> = "open".encode_utf16().chain(std::iter::once(0)).collect();
        #[link(name = "shell32")]
        unsafe extern "system" {
            fn ShellExecuteW(
                hwnd: *mut core::ffi::c_void,
                operation: *const u16,
                file: *const u16,
                params: *const u16,
                dir: *const u16,
                show: i32,
            ) -> isize;
        }
        let code = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                op.as_ptr(),
                file.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                1,
            )
        };
        if code <= 32 {
            anyhow::bail!("无法启动安装程序");
        }
        return Ok(());
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open").arg(path).spawn().context("无法启动安装程序")?;
        return Ok(());
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open").arg(path).spawn().context("无法启动安装程序")?;
        Ok(())
    }
}

pub fn open_url(url: &str) {
    let url = url.trim();
    if !is_safe_http_url(url) {
        return;
    }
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
        #[cfg(windows)]
        {
            if !is_admin() {
                use std::os::windows::ffi::OsStrExt as _;
                let file: Vec<u16> = tool.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
                let op: Vec<u16> = "runas".encode_utf16().chain(std::iter::once(0)).collect();
                #[link(name = "shell32")]
                unsafe extern "system" {
                    fn ShellExecuteW(
                        hwnd: *mut core::ffi::c_void,
                        operation: *const u16,
                        file: *const u16,
                        params: *const u16,
                        dir: *const u16,
                        show: i32,
                    ) -> isize;
                }
                let code = unsafe {
                    ShellExecuteW(
                        std::ptr::null_mut(),
                        op.as_ptr(),
                        file.as_ptr(),
                        std::ptr::null(),
                        std::ptr::null(),
                        0,
                    )
                };
                if code <= 32 {
                    anyhow::bail!("无法启动服务卸载程序");
                }
                return Ok(());
            }
        }
        command(&tool).spawn().context("无法启动服务程序")?;
        return Ok(());
    }
    let exe_dir = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf));
    let mut cores = Vec::new();
    for base in ["verge-mihomo", "verge-mihomo-alpha"] {
        let filename = format!("{base}{}", std::env::consts::EXE_SUFFIX);
        let sibling = exe_dir.as_ref().map(|d| d.join(&filename)).filter(|p| p.is_file());
        let found = sibling.or_else(|| find_core_binary(base));
        if let Some(path) = found {
            cores.push(clash_verge_service_ipc::management::CoreSource {
                name: filename,
                path,
            });
        }
    }
    if cores.is_empty() {
        anyhow::bail!("没有找到可用的内核");
    }
    crate::elevate::install_service_cores(&tool, &cores)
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
    fn ensure_runtime_ready(&mut self, verge: &VergeView) -> Result<PathBuf> {
        let runtime_path = self.store.runtime_path();
        if (!self.runtime_generated || !runtime_path.is_file())
            && let Some(uid) = self.store.current_uid()
        {
            match self.store.write_runtime_from_profile(&uid, verge) {
                Ok(path) => {
                    self.runtime_generated = true;
                    return Ok(path);
                }
                Err(error) if !runtime_path.is_file() => return Err(error),
                Err(_) => {}
            }
        }
        if runtime_path.is_file() {
            self.runtime_generated = true;
            Ok(runtime_path)
        } else {
            anyhow::bail!("还没有可用的运行配置，请先导入并激活订阅")
        }
    }

    async fn boot_core(&mut self, snap: &mut Snapshot, verge: &VergeView, service_running: bool) {
        let must_claim_service = service_running
            && !self.prefer_sidecar
            && self.service_session.is_none()
            && !original_app_running();
        if !must_claim_service && (!self.pipe.is_empty() || self.tcp_controller_reachable().await) {
            if let Ok(live) = self.pull_live(verge, false).await {
                self.live_cache = Some(live.clone());
                apply_live(snap, live, service_running && self.core.is_none());
                if verge.system_proxy {
                    let _ = apply_os_proxy(verge);
                }
                self.os_proxy_synced = true;
                return;
            }
        }
        // The installed app stops the service core on exit. Do not replace that core while it is still open.
        if original_app_running() {
            snap.core_ok = false;
            snap.core_message = "内核没有响应".into();
            return;
        }
        if service_running && !self.prefer_sidecar {
            if let Some(at) = self.core_attempt
                && at.elapsed() < Duration::from_secs(8)
                && !self.core_note.is_empty()
            {
                snap.core_ok = false;
                snap.core_message = self.core_note.clone();
                return;
            }
            if let Some(mut child) = self.core.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
            self.start_service_core(snap, verge).await;
            return;
        }
        if mihomo_running(&verge.clash_core) && self.core.is_none() {
            snap.core_ok = false;
            snap.core_message = "内核没有响应".into();
            return;
        }
        match self.ensure_core(verge) {
            Ensure::Spawned => {
                for _ in 0..20 {
                    tokio::time::sleep(Duration::from_millis(200)).await;
                    if let Ok(live) = self.pull_live(verge, true).await {
                        self.restore_current_selected().await;
                        let live = self.pull_live(verge, false).await.unwrap_or(live);
                        self.live_cache = Some(live.clone());
                        apply_live(snap, live, false);
                        if !is_admin() && verge.tun && !verge.system_proxy {
                            snap.core_message = "用户模式（未启动服务，无法开启 TUN）".into();
                        }
                        if verge.system_proxy {
                            let _ = apply_os_proxy(verge);
                        }
                        self.os_proxy_synced = true;
                        return;
                    }
                }
                snap.core_ok = false;
                snap.core_message = "正在启动".into();
            }
            Ensure::Pending(message) => {
                snap.core_ok = false;
                snap.core_message = message;
            }
        }
    }

    async fn start_service_core(&mut self, snap: &mut Snapshot, verge: &VergeView) {
        let runtime_path = match self.ensure_runtime_ready(verge) {
            Ok(path) => path,
            Err(error) => {
                self.core_attempt = Some(Instant::now());
                self.core_note = error.to_string();
                snap.core_ok = false;
                snap.core_message = self.core_note.clone();
                return;
            }
        };
        self.start_service_core_with_path(snap, verge, &runtime_path).await;
    }

    async fn start_service_core_with_path(&mut self, snap: &mut Snapshot, verge: &VergeView, runtime_path: &Path) {
        let Some(core) = trusted_core_binary(&verge.clash_core).or_else(|| find_core_binary(&verge.clash_core)) else {
            self.core_attempt = Some(Instant::now());
            self.core_note = "没有找到可用的内核".into();
            snap.core_ok = false;
            snap.core_message = self.core_note.clone();
            return;
        };
        let controller = normalize_controller(&verge.controller);
        let started = match self.ask_service_core(runtime_path, &core, verge, &controller).await {
            Ok(session) => Some(session),
            Err(error) if core_busy(&error) && !original_app_running() => {
                let mut images: Vec<String> = vec!["verge-mihomo.exe".into(), "verge-mihomo-alpha.exe".into()];
                if let Some(name) = core.file_name().and_then(|n| n.to_str())
                    && !images.iter().any(|existing| existing.eq_ignore_ascii_case(name))
                {
                    images.push(name.to_string());
                }
                for image in &images {
                    let _ = command("taskkill").args(["/F", "/IM", image.as_str()]).output();
                }
                tokio::time::sleep(Duration::from_millis(400)).await;
                match self.ask_service_core(runtime_path, &core, verge, &controller).await {
                    Ok(session) => Some(session),
                    Err(error) => {
                        self.core_attempt = Some(Instant::now());
                        self.core_note = error.to_string();
                        snap.core_ok = false;
                        snap.core_message = self.core_note.clone();
                        return;
                    }
                }
            }
            Err(error) => {
                self.core_attempt = Some(Instant::now());
                self.core_note = error.to_string();
                snap.core_ok = false;
                snap.core_message = self.core_note.clone();
                return;
            }
        };
        self.service_session = started;
        self.core_attempt = None;
        self.core_note.clear();
        // Connect straight to the deterministic owner pipe that clash-verge-service binds via `-ext-ctl-pipe`.
        self.pipe = crate::elevate::service_mihomo_pipe().unwrap_or_default();
        for _ in 0..30 {
            if self.pipe.is_empty()
                && let Some(pipe) = discover_pipe(&self.secret).await
            {
                self.pipe = pipe;
            }
            if let Ok(live) = self.pull_live(verge, true).await {
                self.restore_current_selected().await;
                let live = self.pull_live(verge, false).await.unwrap_or(live);
                self.live_cache = Some(live.clone());
                apply_live(snap, live, true);
                if verge.tun && !self.tun_is_up().await {
                    let _ = self.patch_live(json!({"tun": {"enable": true}})).await;
                    if let Ok(live) = self.pull_live(verge, false).await {
                        self.live_cache = Some(live.clone());
                        apply_live(snap, live, true);
                    }
                }
                if verge.system_proxy {
                    let _ = apply_os_proxy(verge);
                }
                self.os_proxy_synced = true;
                return;
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        self.core_attempt = Some(Instant::now());
        self.core_note = "服务没有把内核拉起来".into();
        snap.core_ok = false;
        snap.core_message = self.core_note.clone();
    }

    async fn ask_service_core(
        &self,
        config_path: &Path,
        core: &Path,
        verge: &VergeView,
        controller: &str,
    ) -> Result<crate::elevate::ServiceSession> {
        crate::elevate::start_privileged_core(
            &self.store.home,
            config_path,
            core,
            verge.enable_external_controller,
            controller,
            &verge.secret,
            verge.tun,
        )
        .await
    }

    async fn stop_owned_core(&mut self) {
        let Some(session) = self.service_session.take() else { return };
        if original_app_running() {
            self.service_session = Some(session);
            return;
        }
        let _ = crate::elevate::stop_owned_core(&self.store.home, &session).await;
    }

    async fn revive(&mut self, verge: &VergeView) -> Result<()> {
        if self.core_up().await {
            return Ok(());
        }
        let mut snap = Snapshot::default();
        let (_, running) = service_state();
        self.boot_core(&mut snap, verge, running).await;
        if snap.core_ok {
            Ok(())
        } else {
            anyhow::bail!("{}", snap.core_message)
        }
    }

    fn ensure_core(&mut self, verge: &VergeView) -> Ensure {
        if verge.enable_external_controller && !controller_is_local(&self.controller) {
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
        if let Err(_) = self.ensure_runtime_ready(verge) {
            self.core_note = "还没有可用的配置".into();
            return Ensure::Pending(self.core_note.clone());
        }
        let config = match self.store.launch_config(verge, is_admin()) {
            Ok(path) => path,
            Err(_) => {
                self.core_note = "还没有可用的配置".into();
                return Ensure::Pending(self.core_note.clone());
            }
        };
        let sidecar_pipe = crate::elevate::sidecar_mihomo_pipe().ok();
        let pipe_sddl = crate::elevate::current_user_pipe_sddl().ok();
        match spawn_core(
            &bin,
            &self.store.home,
            &config,
            sidecar_pipe.as_deref(),
            pipe_sddl.as_deref(),
        ) {
            Ok(child) => {
                if let Some(pipe) = sidecar_pipe {
                    self.pipe = pipe;
                }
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
    let trimmed = controller.trim();
    let host = if let Some(rest) = trimmed.strip_prefix('[') {
        rest.split(']').next().unwrap_or("")
    } else {
        trimmed.split(':').next().unwrap_or("")
    };
    matches!(host, "127.0.0.1" | "localhost" | "0.0.0.0" | "::1" | "::" | "")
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
        || text.contains("os error 109")
        || text.contains("os error 232")
        || text.contains("os error 233")
        || text.contains("broken pipe")
        || text.contains("无法连接内核")
        || text.contains("内核没有响应")
        || text.contains("读取内核响应失败")
        || text.contains("内核不完整响应")
}


fn runtime_node_names(path: &Path) -> Vec<String> {
    let Ok(text) = std::fs::read_to_string(path) else { return Vec::new() };
    let Ok(doc) = serde_yaml_ng::from_str::<serde_yaml_ng::Value>(&text) else { return Vec::new() };
    let Some(list) = doc.get("proxies").and_then(|value| value.as_sequence()) else { return Vec::new() };
    list.iter().filter_map(|item| item.get("name").and_then(|value| value.as_str()).filter(|name| !name.is_empty()).map(str::to_string)).collect()
}

fn original_app_running() -> bool {
    let Ok(output) = command("tasklist").args(["/FI", "IMAGENAME eq clash-verge.exe", "/NH"]).output() else {
        return false;
    };
    String::from_utf8_lossy(&output.stdout).to_ascii_lowercase().contains("clash-verge.exe")
}

fn core_busy(error: &anyhow::Error) -> bool {
    let text = error.to_string();
    text.contains("still running") || text.contains("second core") || text.contains("已经有内核")
}

fn trusted_core_binary(preferred: &str) -> Option<PathBuf> {
    let names = core_file_names(preferred);
    for dir in install_dirs() {
        for name in &names {
            let path = dir.join(name);
            if path.is_file() {
                return Some(path);
            }
        }
    }
    None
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

#[cfg(windows)]
fn core_job_object() -> Option<windows_sys::Win32::Foundation::HANDLE> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::JobObjects::{
        CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
        SetInformationJobObject,
    };

    // Keep the job handle alive for process lifetime so the kernel kills sidecar cores on crash/termination.
    static JOB: OnceLock<usize> = OnceLock::new();
    let raw = *JOB.get_or_init(|| unsafe {
        let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if job.is_null() {
            return 0;
        }
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let ok = SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            (&info as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
            std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        );
        if ok == 0 {
            let _ = CloseHandle(job);
            return 0;
        }
        job as usize
    });
    (raw != 0).then_some(raw as windows_sys::Win32::Foundation::HANDLE)
}

#[cfg(windows)]
fn assign_core_to_job(child: &Child) {
    use std::os::windows::io::AsRawHandle as _;
    use windows_sys::Win32::System::JobObjects::AssignProcessToJobObject;

    if let Some(job) = core_job_object() {
        unsafe {
            let _ = AssignProcessToJobObject(job, child.as_raw_handle());
        }
    }
}

fn spawn_core(
    bin: &Path,
    home: &Path,
    config: &Path,
    pipe: Option<&str>,
    pipe_sddl: Option<&str>,
) -> std::io::Result<Child> {
    let mut cmd = command(bin);
    cmd.arg("-d").arg(home).arg("-f").arg(config);
    #[cfg(windows)]
    if let Some(pipe) = pipe
        && !pipe.is_empty()
    {
        cmd.arg("-ext-ctl-pipe").arg(pipe);
        if let Some(sddl) = pipe_sddl
            && !sddl.is_empty()
        {
            cmd.env("LISTEN_NAMEDPIPE_SDDL", sddl);
        }
    }
    #[cfg(not(windows))]
    let _ = (pipe, pipe_sddl);
    let child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    #[cfg(windows)]
    assign_core_to_job(&child);
    Ok(child)
}

struct Release {
    page: String,
    asset: String,
}

async fn newer_release(client: &Client) -> Result<Option<Release>> {
    let response = client
        .get("https://api.github.com/repos/clash-verge-rev/clash-verge-rev/releases/latest")
        .header("User-Agent", "Clash-Verge")
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .context("检查更新失败")?;
    if !response.status().is_success() {
        anyhow::bail!("检查更新失败");
    }
    let body: Json = response.json().await.context("检查更新失败")?;
    let Some(tag) = body["tag_name"].as_str() else { anyhow::bail!("检查更新失败"); };
    let page = body["html_url"].as_str().unwrap_or("https://github.com/clash-verge-rev/clash-verge-rev/releases/latest").to_string();
    let asset = setup_asset(&body["assets"]);
    Ok(version_is_newer(tag, env!("CARGO_PKG_VERSION")).then(|| Release { page, asset }))
}

fn setup_asset(assets: &Json) -> String {
    let Some(list) = assets.as_array() else { return String::new() };
    let arch = if cfg!(target_arch = "aarch64") { "arm64" } else if cfg!(target_arch = "x86") { "x86" } else { "x64" };
    let mut fallback = String::new();
    for asset in list {
        let name = asset["name"].as_str().unwrap_or("").to_ascii_lowercase();
        let url = asset["browser_download_url"].as_str().unwrap_or("");
        if url.is_empty() || !setup_name(&name) { continue; }
        if name.contains(arch) { return url.to_string(); }
        if fallback.is_empty() { fallback = url.to_string(); }
    }
    fallback
}

fn setup_name(name: &str) -> bool {
    #[cfg(windows)]
    { name.ends_with(".exe") && name.contains("setup") }
    #[cfg(target_os = "macos")]
    { name.ends_with(".dmg") }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    { name.ends_with(".appimage") || name.ends_with(".deb") }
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



fn split_csv(text: &str) -> Vec<String> {
    text.split([',', '\n', ';']).map(str::trim).filter(|item| !item.is_empty()).map(str::to_string).collect()
}


fn open_uwp() -> Result<()> {
    #[cfg(windows)]
    {
        let tool = find_tool("enableLoopback.exe").context("没有找到 UWP 工具")?;
        let file: Vec<u16> = tool.to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect();
        let op: Vec<u16> = "runas".encode_utf16().chain(std::iter::once(0)).collect();
        #[link(name = "shell32")]
        unsafe extern "system" {
            fn ShellExecuteW(hwnd: *mut core::ffi::c_void, operation: *const u16, file: *const u16, params: *const u16, dir: *const u16, show: i32) -> isize;
        }
        let code = unsafe { ShellExecuteW(std::ptr::null_mut(), op.as_ptr(), file.as_ptr(), std::ptr::null(), std::ptr::null(), 1) };
        if code <= 32 { anyhow::bail!("无法打开 UWP 工具"); }
        return Ok(());
    }
    #[cfg(not(windows))]
    {
        anyhow::bail!("当前系统没有 UWP 工具")
    }
}

fn list_ifaces() -> Vec<NetIface> {
    #[cfg(windows)]
    {
        return windows_ifaces();
    }
    #[cfg(not(windows))]
    {
        unix_ifaces()
    }
}

#[cfg(windows)]
fn windows_ifaces() -> Vec<NetIface> {
    let script = r#"$adapters = @(Get-NetAdapter -ErrorAction SilentlyContinue | Select-Object Name, MacAddress); $addrs = @(Get-NetIPAddress -ErrorAction SilentlyContinue | Select-Object InterfaceAlias, IPAddress, AddressFamily); @{ adapters = $adapters; addrs = $addrs } | ConvertTo-Json -Depth 4 -Compress"#;
    let output = command("powershell").args(["-NoProfile", "-Command", script]).output();
    let Ok(output) = output else { return Vec::new() };
    if !output.status.success() { return Vec::new(); }
    let text = String::from_utf8_lossy(&output.stdout);
    let Ok(body) = serde_json::from_str::<Json>(text.trim()) else { return Vec::new() };
    let mut rows: Vec<NetIface> = json_rows(&body["adapters"]).into_iter().filter_map(|item| {
        let name = item["Name"].as_str().unwrap_or("").trim().to_string();
        if name.is_empty() { return None; }
        Some(NetIface { name, mac: item["MacAddress"].as_str().unwrap_or("").to_string(), v4: Vec::new(), v6: Vec::new() })
    }).collect();
    for item in json_rows(&body["addrs"]) {
        let name = item["InterfaceAlias"].as_str().unwrap_or("").trim();
        let ip = item["IPAddress"].as_str().unwrap_or("").trim().to_string();
        if name.is_empty() || ip.is_empty() || ip.starts_with("127.") || ip == "::1" { continue; }
        let family = item["AddressFamily"].as_str().unwrap_or("").to_ascii_lowercase();
        let v6 = family.contains("v6") || item["AddressFamily"].as_i64() == Some(23);
        let Some(row) = rows.iter_mut().find(|row| row.name == name) else { continue };
        if v6 { row.v6.push(ip); } else { row.v4.push(ip); }
    }
    rows
}

#[cfg(not(windows))]
fn unix_ifaces() -> Vec<NetIface> {
    let root = std::path::Path::new("/sys/class/net");
    let Ok(entries) = std::fs::read_dir(root) else { return Vec::new() };
    entries.filter_map(|entry| entry.ok()).filter_map(|entry| {
        let name = entry.file_name().to_string_lossy().to_string();
        if name == "lo" { return None; }
        let mac = std::fs::read_to_string(entry.path().join("address")).unwrap_or_default().trim().to_string();
        Some(NetIface { name, mac, v4: Vec::new(), v6: Vec::new() })
    }).collect()
}

fn json_rows(value: &Json) -> Vec<Json> {
    if let Some(rows) = value.as_array() {
        rows.clone()
    } else if value.is_object() {
        vec![value.clone()]
    } else {
        Vec::new()
    }
}

#[cfg(windows)]
fn pick_file_windows(title: &str, suggested: &str, save: bool) -> Option<String> {
    #[link(name = "comdlg32")]
    unsafe extern "system" {
        fn GetOpenFileNameW(ofn: *mut OpenFileName) -> i32;
        fn GetSaveFileNameW(ofn: *mut OpenFileName) -> i32;
    }
    #[repr(C)]
    struct OpenFileName {
        struct_size: u32,
        owner: *mut core::ffi::c_void,
        instance: *mut core::ffi::c_void,
        filter: *const u16,
        custom_filter: *mut u16,
        max_custom: u32,
        filter_index: u32,
        file: *mut u16,
        max_file: u32,
        file_title: *mut u16,
        max_title: u32,
        initial_dir: *const u16,
        title: *const u16,
        flags: u32,
        file_offset: u16,
        file_extension: u16,
        def_ext: *const u16,
        cust_data: isize,
        hook: *mut core::ffi::c_void,
        template: *const u16,
        reserved: *mut core::ffi::c_void,
        reserved_flags: u32,
        flags_ex: u32,
    }
    let mut buffer = vec![0u16; 1024];
    for (index, unit) in suggested.encode_utf16().enumerate() {
        if index + 1 >= buffer.len() { break; }
        buffer[index] = unit;
    }
    let title: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
    let filter: Vec<u16> = if save {
        "备份\0*.zip\0\0".encode_utf16().collect()
    } else {
        "所有文件\0*.*\0\0".encode_utf16().collect()
    };
    const OFN_OVERWRITEPROMPT: u32 = 0x0000_0002;
    const OFN_NOCHANGEDIR: u32 = 0x0000_0008;
    const OFN_PATHMUSTEXIST: u32 = 0x0000_0800;
    const OFN_FILEMUSTEXIST: u32 = 0x0000_1000;
    const OFN_EXPLORER: u32 = 0x0008_0000;
    let mut dialog = OpenFileName {
        struct_size: 0,
        owner: std::ptr::null_mut(),
        instance: std::ptr::null_mut(),
        filter: filter.as_ptr(),
        custom_filter: std::ptr::null_mut(),
        max_custom: 0,
        filter_index: 1,
        file: buffer.as_mut_ptr(),
        max_file: buffer.len() as u32,
        file_title: std::ptr::null_mut(),
        max_title: 0,
        initial_dir: std::ptr::null(),
        title: title.as_ptr(),
        flags: OFN_EXPLORER
            | OFN_PATHMUSTEXIST
            | OFN_NOCHANGEDIR
            | if save { OFN_OVERWRITEPROMPT } else { OFN_FILEMUSTEXIST },
        file_offset: 0,
        file_extension: 0,
        def_ext: std::ptr::null(),
        cust_data: 0,
        hook: std::ptr::null_mut(),
        template: std::ptr::null(),
        reserved: std::ptr::null_mut(),
        reserved_flags: 0,
        flags_ex: 0,
    };
    dialog.struct_size = std::mem::size_of::<OpenFileName>() as u32;
    let ok = unsafe { if save { GetSaveFileNameW(&mut dialog) } else { GetOpenFileNameW(&mut dialog) } };
    if ok == 0 { return None; }
    let end = buffer.iter().position(|ch| *ch == 0).unwrap_or(buffer.len());
    Some(String::from_utf16_lossy(&buffer[..end]))
}


async fn latest_core_version(alpha: bool, port: u16) -> Result<String> {
    let url = if alpha {
        "https://github.com/MetaCubeX/mihomo/releases/download/Prerelease-Alpha/version.txt"
    } else {
        "https://github.com/MetaCubeX/mihomo/releases/latest/download/version.txt"
    };
    let text = download_text(url, port).await?;
    let version = text.trim().to_string();
    if !usable_version(&version) {
        anyhow::bail!("无法读取内核版本");
    }
    Ok(version)
}

fn usable_version(version: &str) -> bool {
    !version.is_empty()
        && version.len() <= 64
        && version.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '_'))
}

fn version_same(installed: &str, latest: &str) -> bool {
    installed.trim().trim_start_matches('v').eq_ignore_ascii_case(latest.trim().trim_start_matches('v'))
}

fn core_package_url(alpha: bool, version: &str) -> Result<String> {
    let asset = match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "x86_64") => "mihomo-windows-amd64-v2",
        ("windows", "x86") => "mihomo-windows-386",
        ("windows", "aarch64") => "mihomo-windows-arm64",
        ("macos", "x86_64") if alpha => "mihomo-darwin-amd64-v1-go122",
        ("macos", "x86_64") => "mihomo-darwin-amd64-v2-go122",
        ("macos", "aarch64") => "mihomo-darwin-arm64-go122",
        ("linux", "x86_64") => "mihomo-linux-amd64-v2",
        ("linux", "x86") => "mihomo-linux-386",
        ("linux", "aarch64") => "mihomo-linux-arm64",
        ("linux", "arm") => "mihomo-linux-armv7",
        ("linux", "riscv64") => "mihomo-linux-riscv64",
        ("linux", "loongarch64") => "mihomo-linux-loong64",
        _ => anyhow::bail!("当前系统没有可下载的内核"),
    };
    let extension = if cfg!(windows) { "zip" } else { "gz" };
    let base = if alpha {
        "https://github.com/MetaCubeX/mihomo/releases/download/Prerelease-Alpha"
    } else {
        "https://github.com/MetaCubeX/mihomo/releases/download"
    };
    if alpha {
        Ok(format!("{base}/{asset}-{version}.{extension}"))
    } else {
        Ok(format!("{base}/{version}/{asset}-{version}.{extension}"))
    }
}

async fn download_text(url: &str, port: u16) -> Result<String> {
    let bytes = download_bytes(url, port).await?;
    String::from_utf8(bytes).context("内核版本内容无效")
}

async fn download_bytes(url: &str, port: u16) -> Result<Vec<u8>> {
    let mut last = None;
    for proxy in [None, Some(format!("http://127.0.0.1:{port}"))] {
        match fetch_bytes(url, proxy.as_deref()).await {
            Ok(bytes) => return Ok(bytes),
            Err(error) => last = Some(error),
        }
    }
    Err(last.unwrap_or_else(|| anyhow::anyhow!("下载内核失败")))
}

async fn fetch_bytes(url: &str, proxy: Option<&str>) -> Result<Vec<u8>> {
    let mut builder = Client::builder().timeout(Duration::from_secs(180));
    builder = if let Some(proxy) = proxy {
        builder.proxy(reqwest::Proxy::all(proxy).context("创建代理失败")?)
    } else {
        builder.no_proxy()
    };
    let response = builder.build().context("创建下载客户端失败")?.get(url).send().await.context("下载内核失败")?;
    if !response.status().is_success() {
        anyhow::bail!("下载内核失败 {}", response.status());
    }
    let bytes = response.bytes().await.context("下载内核失败")?;
    if bytes.len() > 64 * 1024 * 1024 {
        anyhow::bail!("内核安装包过大");
    }
    Ok(bytes.to_vec())
}

fn core_version_text(path: &Path) -> Option<String> {
    let output = command(path).arg("-v").output().ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    let text = if text.trim().is_empty() { String::from_utf8_lossy(&output.stderr).to_string() } else { text.to_string() };
    text.split_whitespace().find(|part| part.chars().next().is_some_and(|ch| ch == 'v' || ch.is_ascii_digit())).map(|part| part.trim_start_matches('v').to_string())
}

fn unpack_core(bytes: &[u8]) -> Result<Vec<u8>> {
    if bytes.len() >= 2 && bytes[0] == 0x1f && bytes[1] == 0x8b {
        return inflate_gzip(bytes);
    }
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).context("内核安装包无效")?;
    let mut best: Option<Vec<u8>> = None;
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).context("读取内核安装包失败")?;
        if file.is_dir() { continue; }
        let Ok(raw_name) = file.name() else { continue };
        let name = raw_name.to_ascii_lowercase();
        if !(name.contains("mihomo") || name.ends_with(".exe")) { continue; }
        let mut data = Vec::new();
        std::io::copy(&mut file, &mut data).context("解压内核失败")?;
        if best.as_ref().map(|current| data.len() > current.len()).unwrap_or(true) {
            best = Some(data);
        }
    }
    best.context("安装包里没有内核文件")
}

fn inflate_gzip(bytes: &[u8]) -> Result<Vec<u8>> {
    let path = std::env::temp_dir().join("clash-verge-core.gz");
    std::fs::write(&path, bytes).context("写入临时文件失败")?;
    let output = command("gzip").arg("-dc").arg(&path).output().context("无法解压内核")?;
    let _ = std::fs::remove_file(&path);
    if !output.status.success() || output.stdout.is_empty() {
        anyhow::bail!("解压内核失败");
    }
    Ok(output.stdout)
}

fn replace_core(target: &Path, bytes: &[u8]) -> Result<()> {
    let parent = target.parent().context("内核路径无效")?;
    let staging = parent.join(format!(".{}.new", target.file_name().and_then(|name| name.to_str()).unwrap_or("core")));
    std::fs::write(&staging, bytes).context("写入内核失败")?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&staging, std::fs::Permissions::from_mode(0o755));
    }
    let backup = target.with_extension("old");
    let _ = std::fs::remove_file(&backup);
    if target.exists() {
        std::fs::rename(target, &backup).context("内核文件正在使用，请先退出占用它的程序")?;
    }
    if let Err(error) = std::fs::rename(&staging, target) {
        let _ = std::fs::rename(&backup, target);
        return Err(error).context("写入内核失败");
    }
    Ok(())
}

pub(crate) fn valid_test_url(url: &str) -> bool {
    let url = url.trim();
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"));
    let Some(rest) = rest else { return false };
    if rest.is_empty() { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = host.rsplit_once('@').map(|(_, host)| host).unwrap_or(host);
    let host = if let Some(stripped) = host.strip_prefix('[') {
        stripped.split(']').next().unwrap_or("")
    } else {
        host.split(':').next().unwrap_or("")
    };
    !host.is_empty()
}

#[cfg(test)]
mod tests {
    use super::{is_pipe_busy_os_error, tun_adapter_matches};

    #[test]
    fn recognizes_pipe_busy_error_code() {
        assert!(is_pipe_busy_os_error(Some(231)));
        assert!(!is_pipe_busy_os_error(Some(2)));
        assert!(!is_pipe_busy_os_error(None));
    }

    #[test]
    fn matches_connected_meta_and_custom_tun_adapters() {
        let output = "\nAdmin State    State          Type             Interface Name\n\
            -------------------------------------------------------------------------\n\
            Enabled        Connected      Dedicated        以太网\n\
            Enabled        Disconnected   Dedicated        Mihomo\n\
            Enabled        Connected      Dedicated        Meta\n";
        assert!(tun_adapter_matches(output, ""));
        assert!(tun_adapter_matches(output, "Mihomo"));

        let disconnected_only = "\nEnabled        Disconnected   Dedicated        Meta\n";
        assert!(!tun_adapter_matches(disconnected_only, ""));

        let custom_zh = "\n已启用        已连接      专用        ClashTun\n";
        assert!(tun_adapter_matches(custom_zh, "ClashTun"));
        assert!(!tun_adapter_matches(custom_zh, ""));
    }
}
