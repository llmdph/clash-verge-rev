use std::time::Duration;

use anyhow::{Context as _, Result};
use reqwest::header::{AUTHORIZATION, HeaderMap, HeaderValue};
use reqwest::{Client, Method};

use crate::store::Store;

const DIR: &str = "clash-verge-rev-backup";
const MAX_DOWNLOAD_BYTES: usize = 64 * 1024 * 1024;

pub async fn upload(store: &Store) -> Result<Vec<String>> {
    let (name, bytes) = store.zip_backup()?;
    let client = client()?;
    let (root, user, pass) = creds(store)?;
    mkcol(&client, &root, &user, &pass).await?;
    let url = format!("{root}/{DIR}/{}", encode_segment(&file_name(&name)?));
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
        .delete(format!("{root}/{DIR}/{}", encode_segment(&file_name(name)?)))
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
    let mut response = client
        .get(format!("{root}/{DIR}/{}", encode_segment(&file_name(name)?)))
        .headers(auth(&user, &pass))
        .send()
        .await
        .context("下载 WebDAV 备份失败")?;
    if !response.status().is_success() {
        anyhow::bail!("下载 WebDAV 备份失败 {}", response.status());
    }
    if response.content_length().is_some_and(|len| len > MAX_DOWNLOAD_BYTES as u64) {
        anyhow::bail!("WebDAV 备份体积超过 64 MiB 限制");
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.context("下载 WebDAV 备份失败")? {
        if bytes.len().saturating_add(chunk.len()) > MAX_DOWNLOAD_BYTES {
            anyhow::bail!("WebDAV 备份体积超过 64 MiB 限制");
        }
        bytes.extend_from_slice(&chunk);
    }
    crate::store::extract_backup_zip(&bytes, &store.home)?;
    let _ = store.patch_verge("webdav_url", serde_yaml_ng::Value::String(kept.webdav_url));
    let _ = store.patch_verge("webdav_username", serde_yaml_ng::Value::String(kept.webdav_user));
    let _ = store.patch_verge("webdav_password", serde_yaml_ng::Value::String(kept.webdav_pass));
    Ok(())
}

fn client() -> Result<Client> {
    Client::builder()
        .timeout(Duration::from_secs(120))
        .build()
        .context("创建 WebDAV 客户端失败")
}

fn creds(store: &Store) -> Result<(String, String, String)> {
    let verge = store.load().verge;
    let root = verge.webdav_url.trim().trim_end_matches('/').to_string();
    if root.is_empty() || verge.webdav_user.is_empty() {
        anyhow::bail!("请先保存 WebDAV 地址和账号");
    }
    let lower = root.to_ascii_lowercase();
    if !(lower.starts_with("http://") || lower.starts_with("https://"))
        || root.chars().any(|ch| ch.is_control())
    {
        anyhow::bail!("WebDAV 地址仅支持 http:// 或 https://");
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
    let name = name.trim();
    if !valid_zip_name(name) {
        anyhow::bail!("备份文件名不正确");
    }
    Ok(name.to_string())
}

fn valid_zip_name(name: &str) -> bool {
    !name.is_empty()
        && name.to_ascii_lowercase().ends_with(".zip")
        && !name.contains("..")
        && !name.contains('/')
        && !name.contains('\\')
        && !name.contains('?')
        && !name.contains('#')
        && !name.chars().any(|ch| ch.is_control())
}

fn encode_segment(segment: &str) -> String {
    let mut out = String::new();
    for byte in segment.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(byte as char),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

fn percent_decode(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return None;
            }
            let hi = (bytes[i + 1] as char).to_digit(16)?;
            let lo = (bytes[i + 2] as char).to_digit(16)?;
            out.push(((hi << 4) | lo) as u8);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn is_href_tag(tag: &str) -> bool {
    let local = match tag.rsplit_once(':') {
        Some((prefix, local)) => {
            if prefix.is_empty()
                || !prefix
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
            {
                return false;
            }
            local
        }
        None => tag,
    };
    local.eq_ignore_ascii_case("href")
}

fn zip_names(xml: &str) -> Vec<String> {
    let mut names = Vec::new();
    let bytes = xml.as_bytes();
    let mut pos = 0;
    while let Some(rel_lt) = xml[pos..].find('<') {
        let lt = pos + rel_lt;
        let rest = &xml[lt + 1..];
        if rest.starts_with("!--") {
            if let Some(end) = rest.find("-->") {
                pos = lt + 1 + end + 3;
                continue;
            }
            break;
        }
        if rest.starts_with('?') || rest.starts_with('!') || rest.starts_with('/') {
            pos = lt + 1;
            continue;
        }
        let Some(rel_gt) = rest.find('>') else {
            break;
        };
        let open_inner = &rest[..rel_gt];
        let after_open = lt + 1 + rel_gt + 1;
        if open_inner.trim_end().ends_with('/') {
            pos = after_open;
            continue;
        }
        let tag_end = open_inner
            .find(|ch: char| ch.is_ascii_whitespace())
            .unwrap_or(open_inner.len());
        let open_tag = &open_inner[..tag_end];
        if !is_href_tag(open_tag) {
            pos = after_open;
            continue;
        }
        // Scan forward for the matching closing tag `</open_tag>` (case-insensitive).
        let mut search = after_open;
        let mut found_close = None;
        while let Some(rel_end) = xml[search..].find("</") {
            let close_start = search + rel_end;
            let after_slash = &xml[close_start + 2..];
            let Some(rel_close_gt) = after_slash.find('>') else {
                break;
            };
            let close_tag = after_slash[..rel_close_gt].trim();
            if close_tag.eq_ignore_ascii_case(open_tag) || is_href_tag(close_tag) {
                found_close = Some((close_start, close_start + 2 + rel_close_gt + 1));
                break;
            }
            search = close_start + 2;
        }
        let Some((close_start, next_pos)) = found_close else {
            break;
        };
        let value = xml[after_open..close_start].trim();
        if !value.is_empty() && !value.ends_with('/') && !value.contains('?') && !value.contains('#') {
            if let Some(segment) = value.rsplit('/').next() {
                if let Some(decoded) = percent_decode(segment) {
                    if valid_zip_name(&decoded) && !names.contains(&decoded) {
                        names.push(decoded);
                    }
                }
            }
        }
        pos = next_pos;
        if pos >= bytes.len() {
            break;
        }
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

