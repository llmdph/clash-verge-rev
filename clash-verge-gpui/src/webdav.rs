use std::io::Cursor;
use std::time::Duration;

use anyhow::{Context as _, Result};
use reqwest::header::{AUTHORIZATION, HeaderMap, HeaderValue};
use reqwest::{Client, Method};

use crate::store::Store;

const DIR: &str = "clash-verge-rev-backup";

pub async fn upload(store: &Store) -> Result<Vec<String>> {
    let (name, bytes) = store.zip_backup()?;
    let client = client()?;
    let (root, user, pass) = creds(store)?;
    mkcol(&client, &root, &user, &pass).await?;
    let url = format!("{root}/{DIR}/{name}");
    let response = client
        .put(url)
        .headers(auth(&user, &pass))
        .body(bytes)
        .send()
        .await
        .context("上传 WebDAV 失败")?;
    if !response.status().is_success() {
        anyhow::bail!("上传 WebDAV 失败 {}", response.status());
    }
    list(store).await
}

pub async fn list(store: &Store) -> Result<Vec<String>> {
    let client = client()?;
    let (root, user, pass) = creds(store)?;
    mkcol(&client, &root, &user, &pass).await?;
    let response = client
        .request(Method::from_bytes(b"PROPFIND").unwrap(), format!("{root}/{DIR}/"))
        .headers(auth(&user, &pass))
        .header("Depth", "1")
        .send()
        .await
        .context("读取 WebDAV 失败")?;
    if !response.status().is_success() && response.status().as_u16() != 207 {
        anyhow::bail!("读取 WebDAV 失败 {}", response.status());
    }
    let xml = response.text().await.context("读取 WebDAV 失败")?;
    Ok(zip_names(&xml))
}

pub async fn delete(store: &Store, name: &str) -> Result<Vec<String>> {
    let client = client()?;
    let (root, user, pass) = creds(store)?;
    let response = client
        .delete(format!("{root}/{DIR}/{}", file_name(name)?))
        .headers(auth(&user, &pass))
        .send()
        .await
        .context("删除 WebDAV 备份失败")?;
    if !response.status().is_success() && response.status().as_u16() != 404 {
        anyhow::bail!("删除 WebDAV 备份失败 {}", response.status());
    }
    list(store).await
}

pub async fn restore(store: &Store, name: &str) -> Result<()> {
    let client = client()?;
    let (root, user, pass) = creds(store)?;
    let kept = store.load().verge;
    let response = client
        .get(format!("{root}/{DIR}/{}", file_name(name)?))
        .headers(auth(&user, &pass))
        .send()
        .await
        .context("下载 WebDAV 备份失败")?;
    if !response.status().is_success() {
        anyhow::bail!("下载 WebDAV 备份失败 {}", response.status());
    }
    let bytes = response.bytes().await.context("下载 WebDAV 备份失败")?;
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).context("备份不是有效的压缩包")?;
    archive.extract(&store.home).context("恢复备份失败")?;
    let _ = store.patch_verge("webdav_url", serde_yaml_ng::Value::String(kept.webdav_url));
    let _ = store.patch_verge("webdav_username", serde_yaml_ng::Value::String(kept.webdav_user));
    let _ = store.patch_verge("webdav_password", serde_yaml_ng::Value::String(kept.webdav_pass));
    Ok(())
}

fn client() -> Result<Client> {
    Client::builder()
        .timeout(Duration::from_secs(120))
        .danger_accept_invalid_certs(true)
        .build()
        .context("创建 WebDAV 客户端失败")
}

fn creds(store: &Store) -> Result<(String, String, String)> {
    let verge = store.load().verge;
    let root = verge.webdav_url.trim().trim_end_matches('/').to_string();
    if root.is_empty() || verge.webdav_user.is_empty() {
        anyhow::bail!("请先保存 WebDAV 地址和账号");
    }
    Ok((root, verge.webdav_user, verge.webdav_pass))
}

fn auth(user: &str, pass: &str) -> HeaderMap {
    let mut headers = HeaderMap::new();
    let token = base64(&format!("{user}:{pass}"));
    if let Ok(value) = HeaderValue::from_str(&format!("Basic {token}")) {
        headers.insert(AUTHORIZATION, value);
    }
    headers
}

async fn mkcol(client: &Client, root: &str, user: &str, pass: &str) -> Result<()> {
    let response = client
        .request(Method::from_bytes(b"MKCOL").unwrap(), format!("{root}/{DIR}"))
        .headers(auth(user, pass))
        .send()
        .await
        .context("创建 WebDAV 目录失败")?;
    let status = response.status().as_u16();
    if status == 409 {
        anyhow::bail!("WebDAV 上级目录不存在");
    }
    if !(200..300).contains(&status) && status != 405 && status != 301 && status != 302 {
        anyhow::bail!("创建 WebDAV 目录失败 {status}");
    }
    Ok(())
}

fn file_name(name: &str) -> Result<String> {
    let name = name.trim().trim_matches('/');
    let name = name.rsplit('/').next().unwrap_or(name);
    if name.is_empty() || name.contains("..") || !name.ends_with(".zip") {
        anyhow::bail!("备份文件名不正确");
    }
    Ok(name.to_string())
}

fn zip_names(xml: &str) -> Vec<String> {
    let mut names = Vec::new();
    let lower = xml.to_ascii_lowercase();
    let mut rest = lower.as_str();
    let raw = xml;
    while let Some(start) = rest.find("<d:href>") .or_else(|| rest.find("<href>")) {
        let tag = if rest[start..].starts_with("<d:href>") { "<d:href>" } else { "<href>" };
        let close = if tag == "<d:href>" { "</d:href>" } else { "</href>" };
        let from = start + tag.len();
        let Some(end) = rest[from..].find(close) else { break; };
        let offset = lower.len() - rest.len() + from;
        let value = &raw[offset..offset + end];
        if let Some(name) = value.rsplit('/').find(|item| item.to_ascii_lowercase().ends_with(".zip")) {
            let name = name.to_string();
            if !names.contains(&name) {
                names.push(name);
            }
        }
        rest = &rest[from + end + close.len()..];
    }
    names.sort();
    names.reverse();
    names
}

fn base64(text: &str) -> String {
    const TABLE: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let bytes = text.as_bytes();
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let mut n = (chunk[0] as u32) << 16;
        if chunk.len() > 1 { n |= (chunk[1] as u32) << 8; }
        if chunk.len() > 2 { n |= chunk[2] as u32; }
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 { TABLE[((n >> 6) & 63) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[(n & 63) as usize] as char } else { '=' });
    }
    out
}

