use crate::{Registry, Result, invalid, json_bytes, sources, sources::sha256};
use serde::Deserialize;
use serde_json::json;
use std::{
    collections::BTreeMap,
    io::{Cursor, Write},
    path::Path,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CartMetadata {
    name: BTreeMap<String, String>,
    summary: BTreeMap<String, String>,
    tags: Vec<String>,
    readme: String,
}

/// 新候选显式登记 v2 展示资料；历史冒烟不重写，保留其已发布字节。
pub(crate) fn add_documents(
    root: &Path,
    registry: &Registry,
    payload: &mut BTreeMap<String, Vec<u8>>,
) -> Result<()> {
    let Some(input) = &registry.packaging.metadata_file else {
        return Ok(());
    };
    let bytes = sources::checked_read(root, &input.path)?;
    if sha256(&bytes) != input.sha256 {
        return Err(invalid("卡带展示资料摘要不符"));
    }
    let metadata: CartMetadata = serde_json::from_slice(&bytes)?;
    for map in [&metadata.name, &metadata.summary] {
        if !map.contains_key("zh-CN")
            || !map.contains_key("en")
            || map
                .values()
                .any(|text| text.trim().is_empty() || text.contains(['\n', '\r']))
        {
            return Err(invalid("卡带名称和简介必须提供非空中英文单行文案"));
        }
    }
    if metadata.readme.trim().is_empty() {
        return Err(invalid("卡带使用说明不能为空"));
    }
    let mut manifest: toml::Value = toml::from_str(&cart_manifest(registry))?;
    manifest["schema"] = "continue.cartfile.v2".into();
    manifest["name"] = toml::Value::try_from(&metadata.name).map_err(|e| invalid(e.to_string()))?;
    let table = manifest
        .as_table_mut()
        .ok_or_else(|| invalid("卡带清单必须是对象"))?;
    table.insert(
        "summary".into(),
        toml::Value::try_from(&metadata.summary).map_err(|e| invalid(e.to_string()))?,
    );
    table.insert("default_locale".into(), "zh-CN".into());
    table.insert(
        "description".into(),
        metadata.summary["zh-CN"].clone().into(),
    );
    table.insert(
        "tags".into(),
        toml::Value::try_from(&metadata.tags).map_err(|e| invalid(e.to_string()))?,
    );
    manifest["artifact"]["target"] = toml::Value::Table(Default::default());
    let paths = manifest["include"]["paths"]
        .as_array_mut()
        .ok_or_else(|| invalid("卡带 include.paths 缺失"))?;
    paths.extend(["README.md", "CREDITS.md"].map(|name| toml::Value::String(name.into())));
    payload.insert(
        "cartfile.toml".into(),
        toml::to_string(&manifest)
            .map_err(|e| invalid(e.to_string()))?
            .into_bytes(),
    );
    payload.insert("README.md".into(), metadata.readme.into_bytes());
    payload.insert("CREDITS.md".into(), format!(
        "# 署名与来源\n\n{}\n\n上游：{}\n\n固定版本：`{}`\n\n{}\n\n许可：`{}`，完整原文见 `LICENSES/` 与源码中的声明。\n\nContinue 负责来源固定、参数整理与卡带封装；不表示上游作者为 Continue 背书。\n",
        registry.copyright, registry.repository, registry.commit,
        registry.license_scope, registry.license,
    ).into_bytes());
    Ok(())
}
use zip::{ZipWriter, write::SimpleFileOptions};

pub(crate) fn cart_manifest(r: &Registry) -> String {
    let cart_id = &r.cart_id;
    let version = &r.version;
    let p = &r.packaging;
    let roots: std::collections::BTreeSet<_> = r
        .files
        .iter()
        .map(|f| {
            f.path
                .split_once('/')
                .map_or_else(|| f.path.clone(), |(dir, _)| format!("{dir}/"))
        })
        .collect();
    let mut paths = vec!["continue.toml".to_owned()];
    paths.extend(roots);
    paths.extend(["parameters/", "ui.json", "provenance.json", "LICENSES/"].map(str::to_owned));
    let paths = paths
        .iter()
        .map(|v| toml::Value::String(v.clone()).to_string())
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        r#"schema = "continue.cartfile.v1"
id = "{cart_id}"
name = {cart_name}
version = "{version}"
author = {author}
publisher = "Continue"
description = {description}

[links]
source = {repository}

[artifact]
format = "cart.zip.v1"
[artifact.target]
runtime = "continue"

[include]
paths = [{paths}]
"#,
        cart_name = quote(&p.cart_name),
        author = quote(&p.author),
        description = quote(&p.cart_description),
        repository = quote(&r.repository),
    )
}

pub(crate) fn resource_manifest(registry: &Registry) -> String {
    let version = &registry.version;
    let mut output = format!(
        r#"schema = "continue.resource.v1"
type = "shader"
id = {resource_id}
name = {resource_name}
version = "{version}"
author = {author}
license = {license}
description = {description}
entrypoint = {entrypoint}

[[targets]]
runtime = "continue"

[shader]
format = "slang"
ui = "ui.json"
"#,
        resource_id = quote(&registry.resource_id),
        resource_name = quote(&registry.packaging.resource_name),
        author = quote(&registry.packaging.author),
        license = quote(&registry.license),
        description = quote(&registry.packaging.resource_description),
        entrypoint = quote(&registry.variants[0].entrypoint),
    );
    for v in &registry.variants {
        output.push_str(&format!(
            "\n[shader.variants.{}]\nentrypoint = {}\nparameters = \"parameters/{}.json\"\n",
            v.id,
            quote(&v.entrypoint),
            v.id
        ));
    }
    output
}

pub(crate) fn add_provenance(
    payload: &mut BTreeMap<String, Vec<u8>>,
    registry: &Registry,
) -> Result<()> {
    let files: BTreeMap<_, _> = payload
        .iter()
        .map(|(name, bytes)| (name, json!({"sha256": sha256(bytes), "size": bytes.len()})))
        .collect();
    let mut provenance = json!({
        "schema": "continue.shader-provenance.v1",
        "family": registry.family,
        "repository": registry.repository,
        "commit": registry.commit,
        "source_files": registry.files,
        "metadata_inputs": {"ui": registry.ui_file},
        "license": registry.license,
        "license_file": registry.license_file,
        "copyright": registry.copyright,
        "contributions": registry.contributions,
        "license_scope": registry.license_scope,
        "parser": {"librashader-presets": "0.12.1", "librashader-preprocess": "0.12.1"},
        "files": files,
        "inventory_scope": "All packaged files except provenance.json itself; the complete archive SHA-256 is in the external build report.",
        "validation": {"preset_parse": true, "include_preprocess": true, "gpu_render": false}
    });
    if let Some(metadata) = &registry.packaging.metadata_file {
        provenance["metadata_inputs"]["cart"] = serde_json::to_value(metadata)?;
    }
    payload.insert("provenance.json".into(), json_bytes(&provenance)?);
    Ok(())
}

pub(crate) fn archive(payload: &BTreeMap<String, Vec<u8>>) -> Result<Vec<u8>> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Stored)
        .last_modified_time(zip::DateTime::default())
        .unix_permissions(0o644);
    for (name, bytes) in payload {
        zip.start_file(name, options)?;
        zip.write_all(bytes)?;
    }
    Ok(zip.finish()?.into_inner())
}

fn quote(value: &str) -> String {
    toml::Value::String(value.into()).to_string()
}
