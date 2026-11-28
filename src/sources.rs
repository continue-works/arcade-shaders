use crate::{Registry, Result, invalid};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Component, Path, PathBuf},
};

pub(crate) fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub(crate) fn relative(path: &str) -> Result<()> {
    if path.is_empty()
        || path.contains('\\')
        || path.contains(':')
        || path
            .split('/')
            .any(|s| s.is_empty() || s == "." || s == ".." || s.chars().any(char::is_control))
        || Path::new(path)
            .components()
            .any(|c| !matches!(c, Component::Normal(_)))
    {
        return Err(invalid(format!("拒绝包外或非规范路径: {path}")));
    }
    Ok(())
}

pub(crate) fn checked_read(root: &Path, path: &str) -> Result<Vec<u8>> {
    relative(path)?;
    let mut cursor = PathBuf::from(root);
    for component in Path::new(path).components() {
        cursor.push(component);
        if fs::symlink_metadata(&cursor)?.file_type().is_symlink() {
            return Err(invalid(format!("拒绝符号链接: {path}")));
        }
    }
    Ok(fs::read(cursor)?)
}

pub(crate) fn family_slug(value: &str) -> Result<()> {
    if value.is_empty()
        || value.len() > 64
        || value.split('-').any(|part| {
            part.is_empty()
                || !part
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        })
    {
        return Err(invalid(
            "家族/变体 ID 必须是小写字母、数字和单连字符组成的 slug",
        ));
    }
    Ok(())
}

fn digest(value: &str, len: usize) -> bool {
    value.len() == len
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

pub(crate) fn validate_registry(r: &Registry) -> Result<()> {
    family_slug(&r.family)?;
    if r.schema != "continue.shader-family.v1"
        || semver::Version::parse(&r.version).is_err()
        || !digest(&r.commit, 40)
        || !r.repository.starts_with("https://github.com/")
        || r.repository.split('/').skip(3).count() != 2
        || r.repository.split('/').skip(3).any(|p| {
            p.is_empty()
                || p == "."
                || p == ".."
                || !p
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
        })
        || r.cart_id != format!("org.continue.shaders.{}", r.family)
        || r.resource_id != format!("org.continue.shader.{}", r.family)
        || r.tag_prefix != format!("{}/", r.family)
        || r.license.trim().is_empty()
    {
        return Err(invalid("登记身份、SemVer、tag 或固定来源无效"));
    }
    relative(&r.source_root)?;
    if !r.source_root.starts_with("upstream/") {
        return Err(invalid("来源根必须位于 upstream/"));
    }
    relative(&r.release_notes)?;
    if r.release_notes != format!("docs/releases/{}-{}.md", r.family, r.version) {
        return Err(invalid("更新说明路径必须匹配家族与版本"));
    }
    let mut ids = BTreeSet::new();
    if r.variants.is_empty() {
        return Err(invalid("家族变体不能为空"));
    }
    for v in &r.variants {
        family_slug(&v.id)?;
        if v.id == "family" {
            return Err(invalid("变体 ID family 是参数摘要的保留名称"));
        }
        relative(&v.entrypoint)?;
        if !v.entrypoint.ends_with(".slangp") || !ids.insert(&v.id) {
            return Err(invalid("入口类型或重复变体无效"));
        }
    }
    for f in &r.files {
        if [
            "continue.toml",
            "cartfile.toml",
            "ui.json",
            "provenance.json",
        ]
        .contains(&f.path.as_str())
            || f.path.starts_with("parameters/")
            || f.path.starts_with("LICENSES/")
        {
            return Err(invalid("来源路径不能占用生成元数据的保留名称"));
        }
    }
    for f in r.files.iter().chain([&r.ui_file]) {
        relative(&f.path)?;
        if !digest(&f.sha256, 64) {
            return Err(invalid("文件 SHA-256 必须是 64 位小写十六进制"));
        }
    }
    relative(&r.license_file.path)?;
    if !r.license_file.path.starts_with("LICENSES/") || !digest(&r.license_file.sha256, 64) {
        return Err(invalid("许可路径或摘要无效"));
    }
    if r.ui_file.path != format!("registry/{}.ui.json", r.family) {
        return Err(invalid("UI 文件必须属于本家族"));
    }
    Ok(())
}

pub(crate) fn load(root: &Path, registry: &Registry) -> Result<BTreeMap<String, Vec<u8>>> {
    let mut payload = BTreeMap::new();
    for file in &registry.files {
        relative(&file.path)?;
        let bytes = checked_read(root, &format!("{}/{}", registry.source_root, file.path))?;
        if sha256(&bytes) != file.sha256 {
            return Err(invalid(format!("来源摘要不符: {}", file.path)));
        }
        if payload.insert(file.path.clone(), bytes).is_some() {
            return Err(invalid("重复来源路径"));
        }
    }
    // 在上游解析器接触磁盘前，核对全部显式文件引用与登记闭包。
    // 上游会推断隐式纹理，不可让该宽容行为绕过来源登记。
    for (path, bytes) in &payload {
        let Some(text) = source_text(path, bytes)? else {
            continue;
        };
        for reference in references(path, &text)? {
            check_reference(path, &reference, &payload)?;
        }
    }
    for variant in &registry.variants {
        if !payload.contains_key(&variant.entrypoint) {
            return Err(invalid("变体入口未登记"));
        }
    }
    let mut closure = BTreeSet::new();
    for variant in &registry.variants {
        closure.extend(payload_closure(&payload, &variant.entrypoint)?);
    }
    if closure != payload.keys().cloned().collect() {
        return Err(invalid(
            "来源登记必须准确覆盖入口依赖闭包，不允许未引用文件",
        ));
    }
    let license = checked_read(root, &registry.license_file.path)?;
    if sha256(&license) != registry.license_file.sha256 {
        return Err(invalid("许可证摘要不符"));
    }
    if payload
        .insert(registry.license_file.path.clone(), license)
        .is_some()
    {
        return Err(invalid("许可路径与来源冲突"));
    }
    Ok(payload)
}

pub(crate) fn check_reference(
    from: &str,
    value: &str,
    files: &BTreeMap<String, Vec<u8>>,
) -> Result<()> {
    let name = resolve_reference(from, value)?;
    if !files.contains_key(&name) {
        return Err(invalid(format!("未登记依赖: {from} -> {value}")));
    }
    Ok(())
}

fn resolve_reference(from: &str, value: &str) -> Result<String> {
    if value.is_empty() || value.starts_with('/') || value.contains('\\') || value.contains(':') {
        return Err(invalid(format!("拒绝包外引用: {value}")));
    }
    let mut parts: Vec<&str> = from.split('/').collect();
    parts.pop();
    for part in value.split('/') {
        match part {
            ".." => {
                if parts.pop().is_none() {
                    return Err(invalid("引用越出包根目录"));
                }
            }
            "." => {}
            "" => return Err(invalid("引用路径包含空组件")),
            part if part.chars().any(char::is_control) => {
                return Err(invalid("引用路径包含控制字符"));
            }
            part => parts.push(part),
        }
    }
    Ok(parts.join("/"))
}

fn source_text<'a>(path: &str, bytes: &'a [u8]) -> Result<Option<std::borrow::Cow<'a, str>>> {
    if ["png", "jpg", "jpeg", "tga", "bmp", "webp"].contains(
        &path
            .rsplit('.')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase()
            .as_str(),
    ) {
        return Ok(None);
    }
    // SMAA.hlsl 的上游注释含 CP1252 字节；这里只扫描 ASCII 指令，载荷保持原字节。
    Ok(Some(String::from_utf8_lossy(bytes)))
}

fn indexed(key: &str, prefix: &str) -> bool {
    key.strip_prefix(prefix)
        .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
}

/// 当前 preset profile 刻意保守，新增语法必须有闭包测试后再开放。
fn references(path: &str, text: &str) -> Result<Vec<String>> {
    let mut result = Vec::new();
    let preset = path.ends_with(".slangp");
    let mut cleaned = String::new();
    let mut rest = text;
    while let Some(start) = if preset { rest.find("/*") } else { None } {
        cleaned.push_str(&rest[..start]);
        let end = rest[start + 2..]
            .find("*/")
            .ok_or_else(|| invalid("未闭合块注释"))?
            + start
            + 4;
        rest = &rest[end..];
    }
    cleaned.push_str(rest);
    let text = cleaned.as_str();
    let texture_ids: BTreeSet<_> = text
        .lines()
        .filter_map(|line| {
            let (key, value) = line.trim().split_once('=')?;
            (key.trim() == "textures").then(|| value.trim().trim_matches('"'))
        })
        .flat_map(|value| value.split(';'))
        .filter(|id| !id.is_empty())
        .collect();
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with("#pragma include_optional") {
            return Err(invalid("当前闭包 profile 不允许 optional include"));
        }
        if let Some(rest) = line.strip_prefix("#include ") {
            result.push(
                rest.split("//")
                    .next()
                    .unwrap_or("")
                    .trim()
                    .trim_matches('"')
                    .to_owned(),
            );
        } else if let Some(rest) = line.strip_prefix("#reference ") {
            result.push(rest.trim().trim_matches('"').to_owned());
        } else if preset {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (key, value) = line
                .split_once('=')
                .ok_or_else(|| invalid("preset 行缺少等号"))?;
            let key = key.trim();
            let value = value
                .split(" #")
                .next()
                .unwrap_or("")
                .split("//")
                .next()
                .unwrap_or("")
                .trim()
                .trim_matches('"');
            // 拒绝同行多条语句、引号逃逸以及上游注释处理差异。
            if key.is_empty()
                || !key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                || value.contains('"')
                || value.contains("//")
            {
                return Err(invalid("preset key/value 词法超出受支持 profile"));
            }
            if texture_ids.contains(key) {
                result.push(value.to_owned());
            } else if key == "textures" {
                if texture_ids
                    .iter()
                    .any(|id| !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'))
                {
                    return Err(invalid("preset 纹理名称无效"));
                }
            } else if texture_ids.iter().any(|id| {
                key.strip_prefix(id)
                    .is_some_and(|suffix| ["_linear", "_mipmap"].contains(&suffix))
            }) {
                if !["true", "false"].contains(&value) {
                    return Err(invalid("纹理布尔值无效"));
                }
            } else if texture_ids
                .iter()
                .any(|id| key == format!("{id}_wrap_mode"))
            {
                if ![
                    "clamp_to_border",
                    "clamp_to_edge",
                    "repeat",
                    "mirrored_repeat",
                ]
                .contains(&value)
                {
                    return Err(invalid("纹理 wrap mode 无效"));
                }
            } else if indexed(key, "shader") {
                result.push(value.to_owned());
            } else if key == "parameters" {
                if value.split(';').any(|id| {
                    id.is_empty() || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                }) {
                    return Err(invalid("preset 参数列表无效"));
                }
            } else if [
                "filter_linear",
                "mipmap_input",
                "float_framebuffer",
                "srgb_framebuffer",
            ]
            .iter()
            .any(|prefix| indexed(key, prefix))
            {
                if !["true", "false"].contains(&value) {
                    return Err(invalid("preset 布尔值无效"));
                }
            } else if ["scale_type", "scale_type_x", "scale_type_y"]
                .iter()
                .any(|prefix| indexed(key, prefix))
            {
                if !["source", "viewport", "absolute"].contains(&value) {
                    return Err(invalid("preset 缩放类型无效"));
                }
            } else if indexed(key, "wrap_mode") {
                if ![
                    "clamp_to_border",
                    "clamp_to_edge",
                    "repeat",
                    "mirrored_repeat",
                ]
                .contains(&value)
                {
                    return Err(invalid("preset wrap mode 无效"));
                }
            } else if indexed(key, "alias") {
                if !value
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_')
                {
                    return Err(invalid("preset alias 无效"));
                }
            } else if value.parse::<f32>().is_err() || key == "textures" {
                return Err(invalid(format!(
                    "preset 不支持的键值（禁止隐式纹理）: {key}"
                )));
            }
        }
    }
    Ok(result)
}

/// 只从已校验的内存字节计算闭包，不重读可变来源目录。
fn payload_closure(payload: &BTreeMap<String, Vec<u8>>, entry: &str) -> Result<BTreeSet<String>> {
    fn visit(
        payload: &BTreeMap<String, Vec<u8>>,
        entry: &str,
        active: &mut BTreeSet<String>,
        done: &mut BTreeSet<String>,
    ) -> Result<()> {
        if done.contains(entry) {
            return Ok(());
        }
        if !active.insert(entry.into()) {
            return Err(invalid(format!("依赖引用形成环: {entry}")));
        }
        let bytes = payload
            .get(entry)
            .ok_or_else(|| invalid(format!("未登记依赖: {entry}")))?;
        if let Some(text) = source_text(entry, bytes)? {
            for value in references(entry, &text)? {
                let path = resolve_reference(entry, &value)?;
                visit(payload, &path, active, done)?;
            }
        }
        active.remove(entry);
        done.insert(entry.into());
        Ok(())
    }
    let mut done = BTreeSet::new();
    visit(payload, entry, &mut BTreeSet::new(), &mut done)?;
    Ok(done)
}

/// 从隔离 snapshot 读取 ShaderSource 的参数位置；该目录只有已校验字节。
pub(crate) fn dependency_closure(root: &Path, entry: &str) -> Result<BTreeSet<String>> {
    fn read(root: &Path, entry: &str, payload: &mut BTreeMap<String, Vec<u8>>) -> Result<()> {
        if payload.contains_key(entry) {
            return Ok(());
        }
        let bytes = checked_read(root, entry)?;
        let refs = references(entry, source_text(entry, &bytes)?.as_deref().unwrap_or(""))?
            .into_iter()
            .collect::<Vec<_>>();
        payload.insert(entry.into(), bytes);
        for value in refs {
            let path = resolve_reference(entry, &value)?;
            read(root, &path, payload)?;
        }
        Ok(())
    }
    let mut payload = BTreeMap::new();
    read(root, entry, &mut payload)?;
    payload_closure(&payload, entry)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closes_referenced_presets_cross_directory_includes_and_binary_textures() {
        let payload = BTreeMap::from([
            ("presets/warm.slangp".into(), b"#reference \"../crt/base.slangp\"\nGAMMA = 2.2\n".to_vec()),
            ("crt/base.slangp".into(), b"shaders = 1\nshader0 = shaders/main.slang\ntextures = LUT\nLUT = ../lut/palette.png\nLUT_linear = true\n".to_vec()),
            ("crt/shaders/main.slang".into(), b"#include \"../../include/shared.inc\"\n".to_vec()),
            ("include/shared.inc".into(), b"// shared\n".to_vec()),
            ("lut/palette.png".into(), vec![137, 80, 78, 71, 255]),
        ]);
        let closure = payload_closure(&payload, "presets/warm.slangp").unwrap();
        assert_eq!(closure, payload.keys().cloned().collect());
    }

    #[test]
    fn package_root_escape_is_rejected_after_resolving_parent_components() {
        let payload = BTreeMap::from([("shader.slang".into(), Vec::new())]);
        assert!(check_reference("crt/base.slangp", "../../shader.slang", &payload).is_err());
    }
}

#[cfg(test)]
mod upstream_syntax_tests {
    use super::*;

    #[test]
    fn preset_comments_and_empty_alias_preserve_references() {
        assert_eq!(references("test.slangp", "/* author */\n#reference \"base.slangp\"\nalias0 = \"\"\nscale0 = 1.0 # scale note\n").unwrap(), ["base.slangp"]);
        assert!(
            references("test.slang", "// geom_radius;//*dot(x,x)\n")
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn non_utf8_shader_comment_does_not_change_dependency_bytes() {
        let mut bytes = b"// upstream comment ".to_vec();
        bytes.push(0x97);
        bytes.extend_from_slice(b"\n#include \"shared.inc\"\n");
        let text = source_text("SMAA.hlsl", &bytes).unwrap().unwrap();
        assert_eq!(references("SMAA.hlsl", &text).unwrap(), ["shared.inc"]);
        assert!(bytes.contains(&0x97));
    }
}
