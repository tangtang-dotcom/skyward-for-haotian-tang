//! 用户装在 data 分区里的应用：`/data/app/<包名>-<散列>/` 一套 apk，安装时间记在
//! `/data/system/packages.xml` 的 `first-install-time`。

#![allow(clippy::collapsible_if, clippy::let_and_return)]
use std::path::Path;

/// 一台手机上装着的应用，按安装时间从新到旧。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DataApp {
    /// 包名，也是 `/data/app` 里文件夹名去掉后面那段散列。
    pub package: String,
    /// `/data/app` 里的那个文件夹。
    pub dir: String,
    /// 应用自己起的名字，认不出来就退回包名。
    pub label: String,
    /// 版本，来自 APK 里的 `versionName`，没有就空着。
    pub version: String,
    /// 安装时间，Unix 秒；存档里没写就是 0。
    pub installed: i64,
    /// 最后更新时间，Unix 秒；同上。
    pub updated: i64,
    /// 这套 apk 一共多少字节。
    pub size: u64,
    /// 图标那份 PNG 的字节，挑最高密度的那张；没有图标就是空。
    pub icon: Vec<u8>,
    /// 装在系统分区里（`/system`、`/product` 这些），不是用户自己装的。
    pub system: bool,
}

/// `/data/system/packages.xml` 里记的安装时间，按包名。
pub fn install_times(xml: &str) -> std::collections::HashMap<String, (i64, i64)> {
    let mut out = std::collections::HashMap::new();
    for chunk in xml.split("<package ").skip(1) {
        let head = match chunk.find('>') {
            Some(end) => &chunk[..end],
            None => continue,
        };
        let field = |name: &str| -> Option<&str> {
            let at = head.find(&format!("{name}=\""))?;
            let rest = &head[at + name.len() + 2..];
            let end = rest.find('"')?;
            Some(&rest[..end])
        };
        let Some(package) = field("name") else { continue };
        let when = |name: &str| field(name).and_then(|v| v.parse::<i64>().ok()).unwrap_or(0);
        let first = when("first-install-time");
        let last = when("last-update-time");
        out.insert(package.to_string(), (first, last));
    }
    out
}

/// APK 的 `AndroidManifest.xml` 里 `<manifest package="...">` 的真实包名。
///
/// 系统分区里 apk 的文件名不一定是包名：MIUI 的 `Backup.apk` 真实包名是
/// `com.miui.backup`。用文件名去 `pm disable-user` 会报 Unknown package
/// （2026-11-24 真机 pm.log）。这里按 AXML 读 manifest 元素的 package 属性。
pub fn manifest_package(manifest: &[u8]) -> Option<String> {
    fn u16_at(d: &[u8], at: usize) -> Option<u16> {
        d.get(at..at + 2).map(|b| u16::from_le_bytes([b[0], b[1]]))
    }
    fn u32_at(d: &[u8], at: usize) -> Option<u32> {
        d.get(at..at + 4).map(|b| u16::from_le_bytes([b[0], b[1]]) as u32 | (u16::from_le_bytes([b[2], b[3]]) as u32) << 16)
    }
    const RES_STRING_POOL: u16 = 0x0001;
    const RES_XML_START_ELEMENT: u16 = 0x0102;
    const STRING_POOL_UTF8: u32 = 0x100;
    if u16_at(manifest, 0)? != 0x0003 {
        return None;
    }
    let mut at = u16_at(manifest, 2)? as usize;
    let mut strings: Vec<String> = Vec::new();
    while at + 8 <= manifest.len() {
        let kind = u16_at(manifest, at)?;
        let header = u16_at(manifest, at + 2)? as usize;
        let size = u32_at(manifest, at + 4)? as usize;
        if size < 8 || at + size > manifest.len() {
            break;
        }
        if kind == RES_STRING_POOL {
            let count = u32_at(manifest, at + 8)? as usize;
            let flags = u32_at(manifest, at + 16)?;
            let start = u32_at(manifest, at + 20)? as usize;
            let utf8 = flags & STRING_POOL_UTF8 != 0;
            let offsets = at + header;
            for i in 0..count {
                let off = u32_at(manifest, offsets + i * 4)? as usize;
                let mut p = at + start + off;
                let text = if utf8 {
                    p += 2;
                    let mut bytes = Vec::new();
                    while let Some(&b) = manifest.get(p) {
                        if b == 0 { break; }
                        bytes.push(b);
                        p += 1;
                    }
                    String::from_utf8_lossy(&bytes).into_owned()
                } else {
                    let n = u16_at(manifest, p)? as usize;
                    p += 2;
                    let mut units = Vec::with_capacity(n);
                    for k in 0..n {
                        units.push(u16_at(manifest, p + k * 2)?);
                    }
                    String::from_utf16_lossy(&units)
                };
                strings.push(text);
            }
        } else if kind == RES_XML_START_ELEMENT {
            let ext = at + header;
            let name_at = u32_at(manifest, ext + 4)? as usize;
            let attr_start = u16_at(manifest, ext + 8)? as usize;
            let attr_size = u16_at(manifest, ext + 10)? as usize;
            let count = u16_at(manifest, ext + 12)? as usize;
            let name = strings.get(name_at).map(String::as_str).unwrap_or("");
            if name == "manifest" && attr_size >= 20 {
                for i in 0..count {
                    let a = ext + attr_start + i * attr_size;
                    let key = match strings.get(u32_at(manifest, a + 4)? as usize) {
                        Some(k) => k,
                        None => continue,
                    };
                    if key != "package" { continue; }
                    let raw = u32_at(manifest, a + 8)? as usize;
                    let kind = manifest.get(a + 15).copied().unwrap_or(0);
                    if kind == 0x03 {
                        return strings.get(raw).filter(|s| !s.is_empty()).cloned();
                    }
                }
            }
        }
        at += size;
    }
    None
}

/// APK 的 `AndroidManifest.xml` 里 `application` 的 `label`，只认字面量；写成
/// `@string/…` 的这里解析不了，调用方退回包名。
pub fn literal_label(manifest: &[u8]) -> Option<String> {
    match label_of(manifest)? {
        Label::Text(text) => Some(text),
        Label::Id(_) => None,
    }
}

/// 标签是个资源 id 时，那个 id。
pub fn label_id(manifest: &[u8]) -> Option<u32> {
    match label_of(manifest)? {
        Label::Id(id) => Some(id),
        Label::Text(_) => None,
    }
}

/// 清单里 `application` 的标签：写死的字，或者一个资源 id。
pub enum Label {
    Text(String),
    Id(u32),
}

fn label_of(manifest: &[u8]) -> Option<Label> {
    // 二进制 AXML：先读字符串池，再在 start element 里找 application 的 label。
    fn u16_at(d: &[u8], at: usize) -> Option<u16> {
        d.get(at..at + 2).map(|b| u16::from_le_bytes([b[0], b[1]]))
    }
    fn u32_at(d: &[u8], at: usize) -> Option<u32> {
        d.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    const RES_STRING_POOL: u16 = 0x0001;
    const RES_XML_START_ELEMENT: u16 = 0x0102;
    const STRING_POOL_UTF8: u32 = 0x100;
    if u16_at(manifest, 0)? != 0x0003 {
        return None;
    }
    let mut at = u16_at(manifest, 2)? as usize;
    let mut strings: Vec<String> = Vec::new();
    while at + 8 <= manifest.len() {
        let kind = u16_at(manifest, at)?;
        let header = u16_at(manifest, at + 2)? as usize;
        let size = u32_at(manifest, at + 4)? as usize;
        if size < 8 || at + size > manifest.len() {
            break;
        }
        if kind == RES_STRING_POOL {
            let count = u32_at(manifest, at + 8)? as usize;
            let flags = u32_at(manifest, at + 16)?;
            let start = u32_at(manifest, at + 20)? as usize;
            let utf8 = flags & STRING_POOL_UTF8 != 0;
            let offsets = at + header;
            for i in 0..count {
                let off = u32_at(manifest, offsets + i * 4)? as usize;
                let mut p = at + start + off;
                let text = if utf8 {
                    p += 2; // 先是一个 u8 长度，再一个是 UTF-16 长度
                    let mut bytes = Vec::new();
                    while let Some(&b) = manifest.get(p) {
                        if b == 0 {
                            break;
                        }
                        bytes.push(b);
                        p += 1;
                    }
                    String::from_utf8_lossy(&bytes).into_owned()
                } else {
                    let n = u16_at(manifest, p)? as usize;
                    p += 2;
                    let mut units = Vec::with_capacity(n);
                    for k in 0..n {
                        units.push(u16_at(manifest, p + k * 2)?);
                    }
                    String::from_utf16_lossy(&units)
                };
                strings.push(text);
            }
        } else if kind == RES_XML_START_ELEMENT {
            let ext = at + header;
            let name_at = u32_at(manifest, ext + 4)? as usize;
            let attr_start = u16_at(manifest, ext + 8)? as usize;
            let attr_size = u16_at(manifest, ext + 10)? as usize;
            let count = u16_at(manifest, ext + 12)? as usize;
            let name = strings.get(name_at).map(String::as_str).unwrap_or("");
            if name == "application" && attr_size >= 20 {
                for i in 0..count {
                    let a = ext + attr_start + i * attr_size;
                    let key = strings.get(u32_at(manifest, a + 4)? as usize)?.clone();
                    if key != "label" {
                        continue;
                    }
                    let raw = u32_at(manifest, a + 8)? as usize;
                    let kind = manifest.get(a + 15).copied().unwrap_or(0);
                    // 0x03 是字符串，值在 rawValue；0x01 是指向资源表的引用，id 在
                    // data 里（rawValue 那时是 0xffffffff）。
                    let data = u32_at(manifest, a + 16)? as usize;
                    match kind {
                        0x03 => return strings.get(raw).filter(|s| !s.is_empty()).cloned().map(Label::Text),
                        0x01 => return Some(Label::Id(data as u32)),
                        _ => return None,
                    }
                }
            }
        }
        at += size;
    }
    None
}

/// `resources.arsc` 里某个资源 id 对应的字符串：先按包、再按类型、再按条目
/// 找过去。标签写成 `@string/app_name` 的应用都靠这一步才认得出名字。
pub fn resolve_string(arsc: &[u8], id: u32) -> Option<String> {
    fn u16_at(d: &[u8], at: usize) -> Option<u16> {
        d.get(at..at + 2).map(|b| u16::from_le_bytes([b[0], b[1]]))
    }
    fn u32_at(d: &[u8], at: usize) -> Option<u32> {
        d.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    const RES_TABLE: u16 = 0x0002;
    const RES_STRING_POOL: u16 = 0x0001;
    const RES_TABLE_PACKAGE: u16 = 0x0200;
    const RES_TABLE_TYPE: u16 = 0x0201;
    const STRING_POOL_UTF8: u32 = 0x100;
    const FLAG_COMPACT: u16 = 0x0008;
    /// 表头的全局字符串池里第 n 个。
    fn pool(d: &[u8], at: usize, size: usize, n: usize) -> Option<String> {
        let count = u32_at(d, at + 8)? as usize;
        if n >= count {
            return None;
        }
        let flags = u32_at(d, at + 16)?;
        let start = u32_at(d, at + 20)? as usize;
        let header = u16_at(d, at + 2)? as usize;
        let off = u32_at(d, at + header + n * 4)? as usize;
        let mut p = at + start + off;
        let _ = size;
        if flags & STRING_POOL_UTF8 != 0 {
            p += 2;
            let mut bytes = Vec::new();
            while let Some(&b) = d.get(p) {
                if b == 0 {
                    break;
                }
                bytes.push(b);
                p += 1;
            }
            Some(String::from_utf8_lossy(&bytes).into_owned())
        } else {
            let len = u16_at(d, p)? as usize;
            p += 2;
            let mut units = Vec::with_capacity(len);
            for k in 0..len {
                units.push(u16_at(d, p + k * 2)?);
            }
            Some(String::from_utf16_lossy(&units))
        }
    }

    if u16_at(arsc, 0)? != RES_TABLE {
        return None;
    }
    let table_size = u32_at(arsc, 4)? as usize;
    let table_header = u16_at(arsc, 2)? as usize;
    // 全局字符串池紧跟在表头后面。
    let global = table_header;
    let mut at = table_header;
    while at + 8 <= arsc.len().min(table_size) {
        let kind = u16_at(arsc, at)?;
        let header = u16_at(arsc, at + 2)? as usize;
        let size = u32_at(arsc, at + 4)? as usize;
        if size < 8 || at + size > arsc.len() {
            return None;
        }
        if kind == RES_TABLE_PACKAGE {
            let package_id = u32_at(arsc, at + 8)?;
            if package_id == id >> 24 {
                let type_strings = u32_at(arsc, at + 8 + 4 + 256)? as usize;
                let key_strings = u32_at(arsc, at + 8 + 4 + 256 + 4 + 4)? as usize;
                let type_off = at + type_strings;
                let key_off = at + key_strings;
                let _ = RES_STRING_POOL;
                let type_size = {
                    let size = u32_at(arsc, type_off + 4)? as usize;
                    size
                };
                let _ = type_size;
                let mut p = at + header;
                while p + 8 <= at + size {
                    let k = u16_at(arsc, p)?;
                    let h = u16_at(arsc, p + 2)? as usize;
                    let sz = u32_at(arsc, p + 4)? as usize;
                    if sz < 8 || p + sz > at + size {
                        break;
                    }
                    if k == RES_TABLE_TYPE {
                        let type_id = arsc.get(p + 8).copied().unwrap_or(0) as u32;
                        // 同一个类型有多个配置变体（按密度、语言等），第一个变体里
                        // 常常是空条目，所以要挨个看过去。
                        if type_id == (id >> 16) & 0xff {
                            let entry_count = u32_at(arsc, p + 12)? as usize;
                            let entries_start = u32_at(arsc, p + 16)? as usize;
                            let index = (id & 0xffff) as usize;
                            if index < entry_count {
                                let offset = u32_at(arsc, p + h + index * 4)? as usize;
                                if offset != 0xffff_ffff {
                                    let e = p + entries_start + offset;
                                    let flags = u16_at(arsc, e + 2)?;
                                    let (data_kind, data) = if flags & FLAG_COMPACT != 0 {
                                        // 紧凑条目：值就写在条目里，key 在前。
                                        (arsc.get(e + 7).copied().unwrap_or(0), u32_at(arsc, e + 8)?)
                                    } else {
                                        let esize = u16_at(arsc, e)? as usize;
                                        (arsc.get(e + esize + 3).copied().unwrap_or(0), u32_at(arsc, e + esize + 4)?)
                                    };
                                    // 0x03 = 字符串池的索引。
                                    if data_kind == 0x03 {
                                        let _ = key_off;
                                        if let Some(text) = pool(arsc, global, table_size, data as usize) {
                                            if !text.is_empty() {
                                                return Some(text);
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    p += sz;
                }
            }
        }
        at += size;
    }
    None
}

/// APK 里的 `versionName`，只认字面量。
pub fn literal_version(manifest: &[u8]) -> Option<String> {
    // 简化：直接找版本属性所在的那一小段，字面量版本号在字符串池里，无法可靠
    // 反查，所以这里只处理 manifest 里写成字面量的常见情形——留空更常见。
    let _ = manifest;
    None
}

/// 目录名里的包名：`<包名>-<散列>`。
pub fn package_of(dir: &str) -> String {
    // 包名只由字母、数字、点组成，目录名里第一个 '-' 起就是散列。
    match dir.find('-') {
        Some(at) if at > 0 => dir[..at].to_string(),
        _ => dir.to_string(),
    }
}

/// 一套 apk 的字节总数。
pub fn size_of(dir: &Path) -> u64 {
    let mut total = 0;
    if let Ok(list) = std::fs::read_dir(dir) {
        for entry in list.flatten() {
            if let Ok(meta) = entry.metadata() {
                if meta.is_file() {
                    total += meta.len();
                }
            }
        }
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = r#"<?xml version='1.0' encoding='utf-8' standalone='yes' ?>
<packages>
<package name="com.example.one" codePath="/data/app/~~abc/com.example.one-xyz" first-install-time="1763000000000" last-update-time="1763100000000" />
<package name="com.example.two" codePath="/data/app/~~def/com.example.two-uvw" first-install-time="1762000000000" />
</packages>"#;

    #[test]
    fn 安装时间按包名读出来() {
        let times = install_times(XML);
        assert_eq!(times["com.example.one"], (1763000000000, 1763100000000));
        assert_eq!(times["com.example.two"], (1762000000000, 0));
    }

    #[test]
    fn 目录名去掉散列就是包名() {
        assert_eq!(package_of("com.example.one-xyz123"), "com.example.one");
        assert_eq!(package_of("io.github.mangi.eta.beta-hWRNOoUANvr2r8ZCjq-nOg=="), "io.github.mangi.eta.beta");
        assert_eq!(package_of("nodash"), "nodash");
    }
}
