use std::path::Path;

use anyhow::{Context as _, Result};
use clash_verge_service_ipc::{
    OwnerCredentials, OwnerIdentity, OwnerSessionProof, RuntimeAsset, RuntimeBundle, StartClashRequest, start_clash,
    stop_clash,
};
use serde_yaml_ng::Value;

const GEO_FILES: [&str; 4] = ["Country.mmdb", "ASN.mmdb", "geoip.dat", "geosite.dat"];

/// Asks the installed service to start the core. Does not stop or reinstall that service.
pub async fn start_privileged_core(home: &Path, core: &Path, controller: &str, secret: &str, tun: bool) -> Result<ServiceSession> {
    let credentials = owner_credentials(home)?;
    let token = random_token()?;
    let request = StartClashRequest {
        runtime: RuntimeBundle {
            yaml: service_yaml(home, controller, secret, tun)?,
            assets: geo_assets(home),
            remote_providers: Vec::new(),
            core_path: core.to_string_lossy().into_owned(),
        },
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
    Ok(ServiceSession { generation, token })
}

pub struct ServiceSession {
    pub generation: u64,
    pub token: String,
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

fn service_yaml(home: &Path, controller: &str, secret: &str, tun: bool) -> Result<String> {
    let path = home.join("clash-verge.yaml");
    let text = std::fs::read_to_string(&path).context("没有可用的运行配置")?;
    let mut doc: Value = serde_yaml_ng::from_str(&text).context("运行配置无法解析")?;
    let root = doc.as_mapping_mut().context("运行配置无法解析")?;
    root.insert(
        Value::String("external-controller".into()),
        Value::String("127.0.0.1:9097".into()),
    );
    root.remove(&Value::String("external-controller-pipe".into()));
    let controller = controller.trim();
    let controller = if controller.is_empty() { "127.0.0.1:9097" } else { controller };
    root.insert(Value::String("external-controller".into()), Value::String(controller.into()));
    if secret.is_empty() {
        root.remove(&Value::String("secret".into()));
    } else {
        root.insert(Value::String("secret".into()), Value::String(secret.into()));
    }
    let tun_key = Value::String("tun".into());
    let tun_node = root.entry(tun_key).or_insert_with(|| Value::Mapping(serde_yaml_ng::Mapping::new()));
    if tun_node.as_mapping().is_none() {
        *tun_node = Value::Mapping(serde_yaml_ng::Mapping::new());
    }
    if let Some(map) = tun_node.as_mapping_mut() {
        map.insert(Value::String("enable".into()), Value::Bool(tun));
    }
    serde_yaml_ng::to_string(&doc).context("无法生成服务配置")
}

fn geo_assets(home: &Path) -> Vec<RuntimeAsset> {
    GEO_FILES
        .into_iter()
        .filter_map(|name| {
            let source = home.join(name);
            if !source.is_file() {
                return None;
            }
            let source = std::fs::canonicalize(&source).ok()?;
            Some(RuntimeAsset {
                source: source.to_string_lossy().into_owned(),
                destination: name.to_string(),
            })
        })
        .collect()
}

fn owner_credentials(home: &Path) -> Result<OwnerCredentials> {
    let app_data_dir = std::fs::canonicalize(home)
        .context("无法定位配置目录")?
        .to_string_lossy()
        .into_owned();
    Ok(OwnerCredentials {
        identity: OwnerIdentity::Windows { sid: current_sid()? },
        app_data_dir,
        token: Some(owner_token(home)?),
    })
}

fn owner_token(home: &Path) -> Result<String> {
    let path = home.join(clash_verge_service_ipc::OWNER_TOKEN_FILE_NAME);
    let bytes = std::fs::read(&path).or_else(|_| read_hidden(&path))?;
    if bytes.len() != 32 {
        anyhow::bail!("服务身份无效，请重新安装服务");
    }
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

#[cfg(windows)]
fn random_token() -> Result<String> {
    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn SystemFunction036(buf: *mut u8, len: u32) -> u8;
    }
    let mut bytes = [0_u8; 32];
    let ok = unsafe { SystemFunction036(bytes.as_mut_ptr(), bytes.len() as u32) };
    if ok == 0 {
        anyhow::bail!("无法生成安全会话令牌");
    }
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

#[cfg(not(windows))]
fn random_token() -> Result<String> {
    use std::io::Read as _;
    let mut bytes = [0_u8; 32];
    let mut file = std::fs::File::open("/dev/urandom").context("无法生成安全会话令牌")?;
    file.read_exact(&mut bytes).context("无法生成安全会话令牌")?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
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

#[cfg(not(windows))]
fn current_sid() -> Result<String> {
    anyhow::bail!("当前系统不能通过服务创建虚拟网卡")
}

#[cfg(windows)]
fn read_hidden(path: &Path) -> Result<Vec<u8>> {
    use std::io::Read as _;
    use std::os::windows::ffi::OsStrExt as _;
    use std::os::windows::io::FromRawHandle as _;
    use windows_sys::Win32::Foundation::{GENERIC_READ, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    };

    let mut wide: Vec<u16> = path.as_os_str().encode_wide().collect();
    wide.push(0);
    let handle = unsafe {
        CreateFileW(
            wide.as_ptr(),
            GENERIC_READ,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            std::ptr::null(),
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            std::ptr::null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        anyhow::bail!("无法读取服务身份，请重新安装服务");
    }
    let mut file = unsafe { std::fs::File::from_raw_handle(handle) };
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).context("无法读取服务身份")?;
    Ok(bytes)
}

#[cfg(not(windows))]
fn read_hidden(path: &Path) -> Result<Vec<u8>> {
    let _ = path;
    anyhow::bail!("无法读取服务身份")
}
