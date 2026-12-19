//! Pure-Rust standard ZIP archive export/import (zero extra crates, uses `flate2`)
//! plus optional WebDAV PUT/GET backup sync.

use std::io::{Read, Write};
use std::path::Path;

use flate2::read::DeflateDecoder;
use flate2::write::DeflateEncoder;
use flate2::Compression;

use crate::theme::storage_dir;

const BACKUP_FILES: &[&str] = &["settings.json", "notes.json", "filter_logs.json"];

/// Creates a standard ZIP backup archive containing settings, timestamped notes, and filter logs.
pub fn export_zip_backup(dest: &Path) -> Result<usize, String> {
    let dir = storage_dir();
    let mut entries: Vec<(String, Vec<u8>)> = Vec::new();
    for &name in BACKUP_FILES {
        let p = dir.join(name);
        if let Ok(bytes) = std::fs::read(&p) {
            entries.push((name.to_string(), bytes));
        }
    }
    if entries.is_empty() {
        return Err("没有找到可备份的本地配置文件".into());
    }
    let zip_bytes = build_zip(&entries)?;
    if let Some(parent) = dest.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    std::fs::write(dest, zip_bytes).map_err(|e| format!("写入备份 ZIP 失败：{e}"))?;
    Ok(entries.len())
}

/// Restores settings, notes, and filter logs from a standard ZIP backup archive.
pub fn import_zip_backup(src: &Path) -> Result<usize, String> {
    let data = std::fs::read(src).map_err(|e| format!("读取备份 ZIP 失败：{e}"))?;
    let files = parse_zip(&data)?;
    let dir = storage_dir();
    let _ = std::fs::create_dir_all(&dir);
    let mut count = 0usize;
    for (name, content) in files {
        let base = Path::new(&name)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("");
        if BACKUP_FILES.contains(&base) {
            std::fs::write(dir.join(base), content)
                .map_err(|e| format!("还原 {base} 失败：{e}"))?;
            count += 1;
        }
    }
    if count == 0 {
        return Err("ZIP 中未找到 settings.json / notes.json / filter_logs.json".into());
    }
    Ok(count)
}

/// Builds a ZIP archive bytes bundle in memory (method 8 Deflate, standard PKZIP format).
pub fn build_zip(entries: &[(String, Vec<u8>)]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut central = Vec::new();

    for (name, raw) in entries {
        let crc = crc32_ieee(raw);
        let mut enc = DeflateEncoder::new(Vec::new(), Compression::default());
        enc.write_all(raw)
            .map_err(|e| format!("ZIP 压缩失败：{e}"))?;
        let comp = enc.finish().map_err(|e| format!("ZIP 结束压缩失败：{e}"))?;
        let name_b = name.as_bytes();
        let local_offset = out.len() as u32;

        // Local file header
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes()); // version needed
        out.extend_from_slice(&0u16.to_le_bytes()); // flags
        out.extend_from_slice(&8u16.to_le_bytes()); // deflate
        out.extend_from_slice(&0u16.to_le_bytes()); // mod time
        out.extend_from_slice(&0u16.to_le_bytes()); // mod date
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&(comp.len() as u32).to_le_bytes());
        out.extend_from_slice(&(raw.len() as u32).to_le_bytes());
        out.extend_from_slice(&(name_b.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // extra len
        out.extend_from_slice(name_b);
        out.extend_from_slice(&comp);

        // Central directory header
        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes()); // version made by
        central.extend_from_slice(&20u16.to_le_bytes()); // version needed
        central.extend_from_slice(&0u16.to_le_bytes()); // flags
        central.extend_from_slice(&8u16.to_le_bytes()); // deflate
        central.extend_from_slice(&0u16.to_le_bytes()); // time
        central.extend_from_slice(&0u16.to_le_bytes()); // date
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&(comp.len() as u32).to_le_bytes());
        central.extend_from_slice(&(raw.len() as u32).to_le_bytes());
        central.extend_from_slice(&(name_b.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes()); // extra
        central.extend_from_slice(&0u16.to_le_bytes()); // comment
        central.extend_from_slice(&0u16.to_le_bytes()); // disk
        central.extend_from_slice(&0u16.to_le_bytes()); // int attrs
        central.extend_from_slice(&0u32.to_le_bytes()); // ext attrs
        central.extend_from_slice(&local_offset.to_le_bytes());
        central.extend_from_slice(name_b);
    }

    let cd_offset = out.len() as u32;
    let cd_size = central.len() as u32;
    let count = entries.len() as u16;
    out.extend_from_slice(&central);

    // End of central directory record
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    Ok(out)
}

/// Parses local file records from a standard ZIP archive (supports Store=0 & Deflate=8).
pub fn parse_zip(data: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    while pos + 30 <= data.len() {
        let sig = u32::from_le_bytes(data[pos..pos + 4].try_into().unwrap());
        if sig != 0x0403_4b50 {
            break;
        }
        let method = u16::from_le_bytes(data[pos + 8..pos + 10].try_into().unwrap());
        let comp_size = u32::from_le_bytes(data[pos + 18..pos + 22].try_into().unwrap()) as usize;
        let name_len = u16::from_le_bytes(data[pos + 26..pos + 28].try_into().unwrap()) as usize;
        let extra_len = u16::from_le_bytes(data[pos + 28..pos + 30].try_into().unwrap()) as usize;
        let name_start = pos + 30;
        let data_start = name_start + name_len + extra_len;
        let data_end = data_start + comp_size;
        if data_end > data.len() {
            return Err("ZIP 文件已损坏（长度越界）".into());
        }
        let name = String::from_utf8_lossy(&data[name_start..name_start + name_len]).into_owned();
        let slice = &data[data_start..data_end];
        let raw = match method {
            0 => slice.to_vec(),
            8 => {
                let mut dec = DeflateDecoder::new(slice);
                let mut buf = Vec::new();
                dec.read_to_end(&mut buf)
                    .map_err(|e| format!("解压 ZIP 条目 {name} 失败：{e}"))?;
                buf
            }
            other => return Err(format!("不支持的 ZIP 压缩算法：{other}")),
        };
        out.push((name, raw));
        pos = data_end;
    }
    Ok(out)
}

fn crc32_ieee(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in bytes {
        crc ^= b as u32;
        for _ in 0..8 {
            if crc & 1 != 0 {
                crc = (crc >> 1) ^ 0xEDB8_8320;
            } else {
                crc >>= 1;
            }
        }
    }
    !crc
}

/// Uploads the ZIP backup bundle to a WebDAV endpoint (`PUT <url>/bilipaw-backup.zip`).
pub fn webdav_upload(bili: &pili_bili::BiliClient, url: &str, user: &str, pass: &str) -> Result<String, String> {
    let base = url.trim().trim_end_matches('/');
    if !base.starts_with("http://") && !base.starts_with("https://") {
        return Err("请输入合法的 WebDAV HTTP/HTTPS 地址".into());
    }
    let target = if base.ends_with(".zip") {
        base.to_string()
    } else {
        format!("{base}/bilipaw-backup.zip")
    };
    let tmp = storage_dir().join("webdav_upload_tmp.zip");
    let count = export_zip_backup(&tmp)?;
    let bytes = std::fs::read(&tmp).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&tmp);
    bili.webdav_put(&target, user, pass, bytes)?;
    Ok(format!("已上传 {count} 个配置文件到 WebDAV"))
}

/// Downloads and restores the ZIP backup bundle from a WebDAV endpoint.
pub fn webdav_download(bili: &pili_bili::BiliClient, url: &str, user: &str, pass: &str) -> Result<String, String> {
    let base = url.trim().trim_end_matches('/');
    if !base.starts_with("http://") && !base.starts_with("https://") {
        return Err("请输入合法的 WebDAV HTTP/HTTPS 地址".into());
    }
    let target = if base.ends_with(".zip") {
        base.to_string()
    } else {
        format!("{base}/bilipaw-backup.zip")
    };
    let bytes = match bili.webdav_get(&target, user, pass) {
        Ok(b) => b,
        Err(e) if !base.ends_with(".zip") => {
            // Backward compatibility with legacy backup filename
            bili.webdav_get(&format!("{base}/pilinara-backup.zip"), user, pass)
                .map_err(|_| e)?
        }
        Err(e) => return Err(e),
    };
    let tmp = storage_dir().join("webdav_download_tmp.zip");
    std::fs::write(&tmp, &bytes).map_err(|e| e.to_string())?;
    let res = import_zip_backup(&tmp);
    let _ = std::fs::remove_file(&tmp);
    let count = res?;
    Ok(format!("已从 WebDAV 恢复 {count} 个配置文件（部分设置重启生效）"))
}
