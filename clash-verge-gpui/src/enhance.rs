use std::time::Duration;

use serde_yaml_ng::{Mapping, Sequence, Value};

/// Profile enhancement used when a subscription becomes the runtime config.
/// Sequences run first. The caller then writes app settings. Extensions run
/// after that, and app-owned fields are restored so a script cannot keep a
/// value that Settings already owns.

pub fn sequences(
    mut config: Mapping,
    rules: Option<Mapping>,
    proxies: Option<Mapping>,
    groups: Option<Mapping>,
) -> Mapping {
    if let Some(seq) = rules {
        config = use_seq(seq, config, "rules");
    }
    if let Some(seq) = proxies {
        config = use_seq(seq, config, "proxies");
    }
    if let Some(seq) = groups {
        config = use_seq(seq, config, "proxy-groups");
    }
    config
}

pub struct DnsLock {
    pub dns: Mapping,
    pub hosts: Option<Value>,
}

#[derive(Default)]
pub struct EnhanceReport {
    pub logs: Vec<(String, Vec<(String, String)>)>,
    pub discarded: Vec<String>,
}

pub fn extensions(
    mut config: Mapping,
    name: &str,
    global_merge: Option<Mapping>,
    global_script: Option<String>,
    merge: Option<Mapping>,
    merge_uid: &str,
    script: Option<String>,
    script_uid: &str,
    builtin: bool,
    dns_lock: Option<&DnsLock>,
) -> (Mapping, EnhanceReport) {
    if builtin {
        config = builtin_hy_alpn(config);
        config = builtin_meta_guard(config);
    }
    let owned = owned_fields(&config, dns_lock);
    let mut report = EnhanceReport::default();
    report.logs.push(("Script".into(), Vec::new()));
    if script.is_some() && !script_uid.is_empty() {
        report.logs.push((script_uid.to_string(), Vec::new()));
    }
    if let Some(merge) = global_merge {
        let before = config.clone();
        config = use_merge(&merge, config);
        note_discarded(&mut report, "Merge", &owned, &before, &config);
    }
    if let Some(script) = global_script {
        let before = config.clone();
        let (next, logs) = apply_script(config, &script, name);
        config = next;
        push_logs(&mut report, "Script", logs);
        note_discarded(&mut report, "Script", &owned, &before, &config);
    }
    if let Some(merge) = merge {
        let before = config.clone();
        config = use_merge(&merge, config);
        let uid = if merge_uid.is_empty() { "merge" } else { merge_uid };
        note_discarded(&mut report, uid, &owned, &before, &config);
    }
    if let Some(script) = script {
        let before = config.clone();
        let (next, logs) = apply_script(config, &script, name);
        config = next;
        let uid = if script_uid.is_empty() { "script" } else { script_uid };
        push_logs(&mut report, uid, logs);
        note_discarded(&mut report, uid, &owned, &before, &config);
    }
    config = restore_owned(config, &owned);
    config = cleanup_groups(config);
    config = ensure_lan(config);
    (config, report)
}

fn use_merge(merge: &Mapping, mut config: Mapping) -> Mapping {
    for (key, value) in merge.clone() {
        let key = lower_key(key);
        match (config.get_mut(&key), value) {
            (Some(Value::Mapping(existing)), Value::Mapping(overlay)) if key.as_str() == Some("dns") => {
                existing.extend(overlay);
            }
            (Some(existing), value) if key.as_str() != Some("hosts") => deep_merge(existing, value),
            (_, value) => {
                config.insert(key, value);
            }
        }
    }
    config
}

fn deep_merge(target: &mut Value, extra: Value) {
    match (target, extra) {
        (Value::Mapping(left), Value::Mapping(right)) => {
            for (key, value) in right {
                if let Some(existing) = left.get_mut(&key) {
                    deep_merge(existing, value);
                } else {
                    left.insert(key, value);
                }
            }
        }
        (target, extra) => *target = extra,
    }
}

fn use_seq(raw: Mapping, mut config: Mapping, field: &str) -> Mapping {
    let text = serde_yaml_ng::to_string(&Value::Mapping(raw)).unwrap_or_default();
    let seq: SeqFile = serde_yaml_ng::from_str(&text).unwrap_or_default();
    let SeqFile { prepend, append, delete } = seq;
    let added = if field == "proxies" {
        let mut names = proxy_names(&prepend);
        names.extend(proxy_names(&append));
        let mut seen = std::collections::HashSet::new();
        names.into_iter().filter(|name| seen.insert(name.clone())).collect::<Vec<_>>()
    } else {
        Vec::new()
    };
    let mut updated = Sequence::new();
    updated.extend(prepend);
    if let Some(Value::Sequence(existing)) = config.remove(Value::String(field.into())) {
        updated.extend(existing.into_iter().filter(|item| !deleted(item, &delete)));
    }
    updated.extend(append);
    config.insert(Value::String(field.into()), Value::Sequence(updated));
    if field != "proxies" || added.is_empty() {
        return if field == "proxies" { drop_deleted_group_members(config, &delete) } else { config };
    }
    let Some(Value::Sequence(groups)) = config.remove(Value::String("proxy-groups".into())) else {
        return config;
    };
    let mut next = Sequence::new();
    let mut inserted = false;
    for group in groups {
        let Value::Mapping(mut map) = group else {
            next.push(group);
            continue;
        };
        let selector = map
            .get(Value::String("type".into()))
            .and_then(Value::as_str)
            .map(|kind| {
                let kind = kind.to_ascii_lowercase();
                kind == "select" || kind == "selector"
            })
            .unwrap_or(false);
        if let Some(Value::Sequence(members)) = map.remove(Value::String("proxies".into())) {
            let mut merged = Sequence::new();
            let mut seen = std::collections::HashSet::new();
            if !inserted && selector {
                for name in &added {
                    if seen.insert(name.clone()) {
                        merged.push(Value::String(name.clone()));
                    }
                }
                inserted = true;
            }
            for value in members {
                if let Value::String(name) = &value {
                    if delete.iter().any(|item| item == name) || !seen.insert(name.clone()) {
                        continue;
                    }
                }
                merged.push(value);
            }
            map.insert(Value::String("proxies".into()), Value::Sequence(merged));
        }
        next.push(Value::Mapping(map));
    }
    config.insert(Value::String("proxy-groups".into()), Value::Sequence(next));
    config
}

fn drop_deleted_group_members(mut config: Mapping, delete: &[String]) -> Mapping {
    if delete.is_empty() {
        return config;
    }
    let Some(Value::Sequence(groups)) = config.remove(Value::String("proxy-groups".into())) else {
        return config;
    };
    let next = groups
        .into_iter()
        .map(|group| {
            let Value::Mapping(mut map) = group else { return group; };
            if let Some(Value::Sequence(members)) = map.remove(Value::String("proxies".into())) {
                let kept = members
                    .into_iter()
                    .filter(|item| match item {
                        Value::String(name) => !delete.iter().any(|item| item == name),
                        _ => true,
                    })
                    .collect();
                map.insert(Value::String("proxies".into()), Value::Sequence(kept));
            }
            Value::Mapping(map)
        })
        .collect();
    config.insert(Value::String("proxy-groups".into()), Value::Sequence(next));
    config
}

fn proxy_names(seq: &Sequence) -> Vec<String> {
    seq.iter()
        .filter_map(|item| match item {
            Value::Mapping(map) => map.get(Value::String("name".into())).and_then(Value::as_str).map(str::to_string),
            Value::String(name) => Some(name.clone()),
            _ => None,
        })
        .collect()
}

fn deleted(item: &Value, delete: &[String]) -> bool {
    match item {
        Value::String(name) => delete.iter().any(|item| item == name),
        Value::Mapping(map) => map
            .get(Value::String("name".into()))
            .and_then(Value::as_str)
            .is_some_and(|name| delete.iter().any(|item| item == name)),
        _ => false,
    }
}

fn builtin_hy_alpn(mut config: Mapping) -> Mapping {
    if let Some(Value::Sequence(proxies)) = config.get_mut(Value::String("proxies".into())) {
        for proxy in proxies.iter_mut() {
            let Some(proxy) = proxy.as_mapping_mut() else { continue };
            let hysteria = proxy.get(Value::String("type".into())).and_then(Value::as_str) == Some("hysteria");
            if hysteria && let Some(Value::String(alpn)) = proxy.get(Value::String("alpn".into())).cloned() {
                proxy.insert(Value::String("alpn".into()), Value::Sequence(vec![Value::String(alpn)]));
            }
        }
    }
    config
}

fn builtin_meta_guard(mut config: Mapping) -> Mapping {
    if config.get(Value::String("mode".into())).and_then(Value::as_str) == Some("script") {
        config.insert(Value::String("mode".into()), Value::String("rule".into()));
    }
    config
}

fn apply_script(config: Mapping, script: &str, name: &str) -> (Mapping, Vec<(String, String)>) {
    if is_identity(script) {
        return (config, Vec::new());
    }
    let fallback = config.clone();
    let script = script.to_string();
    let name = name.to_string();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(eval_script(&script, config, &name));
    });
    match rx.recv_timeout(Duration::from_secs(5)) {
        Ok((Ok(next), logs)) => (next, logs),
        Ok((Err(reason), mut logs)) => {
            logs.push(("exception".into(), reason));
            (fallback, logs)
        }
        Err(_) => (fallback, vec![("exception".into(), "脚本运行超时".into())]),
    }
}

fn is_identity(script: &str) -> bool {
    let mut out = String::new();
    let mut chars = script.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '/' && chars.peek() == Some(&'/') {
            for next in chars.by_ref() {
                if next == '\n' {
                    break;
                }
            }
            continue;
        }
        if !ch.is_whitespace() {
            out.push(ch);
        }
    }
    out == "functionmain(config,profileName){returnconfig;}"
}

fn eval_script(script: &str, config: Mapping, name: &str) -> (Result<Mapping, String>, Vec<(String, String)>) {
    use boa_engine::native_function::NativeFunction;
    use boa_engine::property::Attribute;
    use boa_engine::{Context, JsString, JsValue, Source, js_string};
    use std::sync::{Arc, Mutex};

    let Ok(json) = serde_json::to_string(&Value::Mapping(lower_mapping(config))) else {
        return (Err("script config is not json".into()), Vec::new());
    };
    if json.len() > 10 * 1024 * 1024 {
        return (Err("script config is too large".into()), Vec::new());
    }
    let mut context = Context::default();
    {
        let limits = context.runtime_limits_mut();
        limits.set_loop_iteration_limit(2_000_000);
        limits.set_recursion_limit(256);
        limits.set_stack_size_limit(4096);
    }
    let outputs = Arc::new(Mutex::new(Vec::<(String, String)>::new()));
    let log_outputs = Arc::clone(&outputs);
    let _ = context.register_global_builtin_callable("__verge_log__".into(), 2, unsafe {
        NativeFunction::from_closure(move |_: &JsValue, args: &[JsValue], context: &mut Context| {
            let level = args.first().and_then(|value| value.to_string(context).ok()).and_then(|value| value.to_std_string().ok()).unwrap_or_default();
            let data = args.get(1).and_then(|value| value.to_string(context).ok()).and_then(|value| value.to_std_string().ok()).unwrap_or_default();
            if let Ok(mut slot) = log_outputs.lock() {
                if slot.len() < 200 {
                    slot.push((level, console_line(&data)));
                }
            }
            Ok(JsValue::undefined())
        })
    });
    let _ = context.eval(Source::from_bytes(
        r#"var console = Object.freeze({
            log(data){__verge_log__("log", JSON.stringify(data))},
            info(data){__verge_log__("info", JSON.stringify(data))},
            error(data){__verge_log__("error", JSON.stringify(data))},
            debug(data){__verge_log__("debug", JSON.stringify(data))},
            warn(data){__verge_log__("warn", JSON.stringify(data))}
        });"#,
    ));
    if context
        .register_global_property(js_string!("__verge_config__"), JsValue::from(JsString::from(json)), Attribute::all())
        .is_err()
    {
        return (Err("script config bind failed".into()), take_logs(&outputs));
    }
    if context
        .register_global_property(
            js_string!("__verge_profile_name__"),
            JsValue::from(JsString::from(name.to_string())),
            Attribute::all(),
        )
        .is_err()
    {
        return (Err("script profile name bind failed".into()), take_logs(&outputs));
    }
    // Newline before the invocation prevents a trailing line comment in `script` from swallowing it.
    let code = format!(
        "try{{\n{script}\n;JSON.stringify(main(JSON.parse(globalThis.__verge_config__),globalThis.__verge_profile_name__)||'')}}catch(err){{`__error_flag__ ${{err.toString()}}`}}"
    );
    let Ok(result) = context.eval(Source::from_bytes(code.as_str())) else {
        return (Err("script failed".into()), take_logs(&outputs));
    };
    let Ok(result) = result.to_string(&mut context) else {
        return (Err("script result is not text".into()), take_logs(&outputs));
    };
    let Ok(result) = result.to_std_string() else {
        return (Err("script result is not text".into()), take_logs(&outputs));
    };
    if let Some(reason) = result.strip_prefix("__error_flag__") {
        return (Err(reason.trim().to_string()), take_logs(&outputs));
    }
    let Ok(value) = serde_json::from_str::<Value>(&result) else {
        return (Err("script result is not valid json".into()), take_logs(&outputs));
    };
    (value.as_mapping().cloned().ok_or_else(|| "script did not return an object".into()), take_logs(&outputs))
}

fn lower_mapping(map: Mapping) -> Mapping {
    // Only normalize top-level Clash keys so case-sensitive nested keys
    // (proxy-providers, rule-providers, headers, hosts) remain intact.
    let mut out = Mapping::new();
    for (key, value) in map {
        out.insert(lower_key(key), value);
    }
    out
}

fn lower_key(key: Value) -> Value {
    match key {
        Value::String(text) => Value::String(text.to_ascii_lowercase()),
        other => other,
    }
}

#[derive(Default, serde::Deserialize)]
struct SeqFile {
    #[serde(default)]
    prepend: Sequence,
    #[serde(default)]
    append: Sequence,
    #[serde(default)]
    delete: Vec<String>,
}

fn take_logs(outputs: &std::sync::Mutex<Vec<(String, String)>>) -> Vec<(String, String)> {
    outputs.lock().map(|slot| slot.clone()).unwrap_or_default()
}

fn console_line(data: &str) -> String {
    serde_json::from_str::<String>(data).unwrap_or_else(|_| data.to_string())
}


const CONTROL_KEYS: &[&str] = &[
    "external-controller",
    "external-controller-cors",
    "secret",
    "mixed-port",
    "socks-port",
    "port",
    "redir-port",
    "tproxy-port",
    "mode",
    "allow-lan",
    "log-level",
    "ipv6",
    "unified-delay",
];

const TUN_KEYS: &[&str] = &[
    "enable",
    "stack",
    "device",
    "auto-route",
    "route-exclude-address",
    "auto-detect-interface",
    "strict-route",
    "dns-hijack",
    "mtu",
];

struct Owned {
    plane: Vec<(&'static str, Option<Value>)>,
    tun: Vec<(String, Option<Value>)>,
    dns: Vec<(String, Value)>,
    hosts: Option<Value>,
}

fn owned_fields(config: &Mapping, dns_lock: Option<&DnsLock>) -> Owned {
    #[cfg(target_os = "linux")]
    let mut tun_keys = TUN_KEYS.to_vec();
    #[cfg(target_os = "linux")]
    tun_keys.push("auto-redirect");
    #[cfg(not(target_os = "linux"))]
    let tun_keys = TUN_KEYS.to_vec();
    Owned {
        plane: CONTROL_KEYS.iter().map(|key| (*key, field(config, key))).collect(),
        tun: tun_keys.into_iter().map(|key| (key.to_string(), tun_field(config, key))).collect(),
        dns: dns_lock
            .map(|lock| {
                lock.dns
                    .iter()
                    .filter_map(|(key, value)| Some((key.as_str()?.to_string(), value.clone())))
                    .collect()
            })
            .unwrap_or_default(),
        hosts: dns_lock.and_then(|lock| lock.hosts.clone()),
    }
}

fn field(config: &Mapping, key: &str) -> Option<Value> {
    config.get(Value::String(key.into())).cloned()
}

fn tun_field(config: &Mapping, key: &str) -> Option<Value> {
    config
        .get(Value::String("tun".into()))
        .and_then(Value::as_mapping)
        .and_then(|tun| tun.get(Value::String(key.into())).cloned())
}

fn push_logs(report: &mut EnhanceReport, uid: &str, logs: Vec<(String, String)>) {
    if logs.is_empty() {
        return;
    }
    if let Some((_, slot)) = report.logs.iter_mut().find(|(name, _)| name == uid) {
        slot.extend(logs);
    } else {
        report.logs.push((uid.to_string(), logs));
    }
}

fn note_discarded(report: &mut EnhanceReport, uid: &str, owned: &Owned, before: &Mapping, after: &Mapping) {
    let keys = owned_diff(owned, before, after);
    if keys.is_empty() {
        return;
    }
    let notes = keys
        .iter()
        .map(|key| {
            (
                "warn".into(),
                format!("`{key}` is managed by Settings; the value written here was discarded"),
            )
        })
        .collect();
    push_logs(report, uid, notes);
    for key in keys {
        if !report.discarded.contains(&key) {
            report.discarded.push(key);
        }
    }
}

fn owned_diff(owned: &Owned, before: &Mapping, after: &Mapping) -> Vec<String> {
    let mut keys = Vec::new();
    for (key, expected) in &owned.plane {
        let left = field(before, key);
        let right = field(after, key);
        if left != right && right.as_ref() != expected.as_ref() {
            keys.push((*key).to_string());
        }
    }
    for (key, expected) in &owned.tun {
        let left = tun_field(before, key);
        let right = tun_field(after, key);
        if left != right && right.as_ref() != expected.as_ref() {
            keys.push(format!("tun.{key}"));
        }
    }
    for (key, expected) in &owned.dns {
        let left = dns_field(before, key);
        let right = dns_field(after, key);
        if left != right && right.as_ref() != Some(expected) {
            keys.push(format!("dns.{key}"));
        }
    }
    if owned.hosts.is_some() {
        let left = field(before, "hosts");
        let right = field(after, "hosts");
        if left != right && right.as_ref() != owned.hosts.as_ref() {
            keys.push("hosts".into());
        }
    }
    keys
}

fn dns_field(config: &Mapping, key: &str) -> Option<Value> {
    config
        .get(Value::String("dns".into()))
        .and_then(Value::as_mapping)
        .and_then(|dns| dns.get(Value::String(key.into())).cloned())
}

fn restore_owned(mut config: Mapping, owned: &Owned) -> Mapping {
    for (key, value) in &owned.plane {
        let slot = Value::String((*key).into());
        match value {
            Some(value) => {
                config.insert(slot, value.clone());
            }
            None => {
                config.remove(&slot);
            }
        }
    }
    let mut tun = config
        .get(Value::String("tun".into()))
        .and_then(Value::as_mapping)
        .cloned()
        .unwrap_or_default();
    for (key, value) in &owned.tun {
        let slot = Value::String(key.clone());
        match value {
            Some(value) => {
                tun.insert(slot, value.clone());
            }
            None => {
                tun.remove(&slot);
            }
        }
    }
    if !tun.is_empty() {
        config.insert(Value::String("tun".into()), Value::Mapping(tun));
    }
    if !owned.dns.is_empty() {
        let mut dns = config
            .get(Value::String("dns".into()))
            .and_then(Value::as_mapping)
            .cloned()
            .unwrap_or_default();
        for (key, value) in &owned.dns {
            dns.insert(Value::String(key.clone()), value.clone());
        }
        config.insert(Value::String("dns".into()), Value::Mapping(dns));
    }
    if let Some(hosts) = &owned.hosts {
        config.insert(Value::String("hosts".into()), hosts.clone());
    }
    config
}

fn listed_names(config: &Mapping, key: &str) -> Vec<String> {
    config
        .get(Value::String(key.into()))
        .and_then(Value::as_sequence)
        .map(|seq| {
            seq.iter()
                .filter_map(|item| match item {
                    Value::Mapping(map) => map.get(Value::String("name".into())).and_then(Value::as_str).map(str::to_string),
                    Value::String(name) => Some(name.clone()),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default()
}

fn cleanup_groups(mut config: Mapping) -> Mapping {
    const BUILTIN: &[&str] = &["DIRECT", "REJECT", "REJECT-DROP", "PASS", "PASS-RULE"];
    let mut allowed: std::collections::HashSet<String> = listed_names(&config, "proxies").into_iter().collect();
    allowed.extend(listed_names(&config, "proxy-groups"));
    let providers = config
        .get(Value::String("proxy-providers".into()))
        .and_then(Value::as_mapping)
        .map(|map| map.keys().filter_map(Value::as_str).map(str::to_string).collect::<std::collections::HashSet<_>>())
        .unwrap_or_default();
    allowed.extend(providers.iter().cloned());
    allowed.extend(BUILTIN.iter().map(|name| (*name).to_string()));
    let Some(Value::Sequence(groups)) = config.get_mut(Value::String("proxy-groups".into())) else {
        return config;
    };
    for group in groups {
        let Some(group) = group.as_mapping_mut() else { continue };
        let mut provider_ok = false;
        if let Some(Value::Sequence(uses)) = group.get_mut(Value::String("use".into())) {
            uses.retain(|provider| match provider {
                Value::String(name) => {
                    let exists = providers.contains(name);
                    provider_ok = provider_ok || exists;
                    exists
                }
                _ => false,
            });
        }
        if let Some(Value::Sequence(proxies)) = group.get_mut(Value::String("proxies".into())) {
            proxies.retain(|proxy| match proxy {
                Value::String(name) => allowed.contains(name) || provider_ok,
                _ => true,
            });
        }
    }
    config
}

fn ensure_lan(mut config: Mapping) -> Mapping {
    let allow_lan = config.get(Value::String("allow-lan".into())).and_then(Value::as_bool).unwrap_or(false);
    let loopback = config
        .get(Value::String("bind-address".into()))
        .and_then(Value::as_str)
        .is_some_and(loopback_bind);
    if allow_lan && loopback {
        config.insert(Value::String("bind-address".into()), Value::String("*".into()));
    }
    config
}

fn loopback_bind(addr: &str) -> bool {
    let addr = addr.trim();
    let addr = addr.strip_prefix('[').and_then(|text| text.strip_suffix(']')).unwrap_or(addr);
    addr.eq_ignore_ascii_case("localhost")
        || addr.parse::<std::net::IpAddr>().is_ok_and(|addr| addr.is_loopback())
        || shorthand_loopback(addr)
}

fn shorthand_loopback(addr: &str) -> bool {
    let Ok(parts) = addr.split('.').map(str::parse::<u32>).collect::<Result<Vec<_>, _>>() else {
        return false;
    };
    match parts.as_slice() {
        [first, rest] => *first == 127 && *rest <= 0x00ff_ffff,
        [first, second, rest] => *first == 127 && *second <= 0xff && *rest <= 0xffff,
        [first, second, third, fourth] => *first == 127 && *second <= 0xff && *third <= 0xff && *fourth <= 0xff,
        _ => false,
    }
}
