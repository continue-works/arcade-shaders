use sha2::{Digest, Sha256};
use std::{fs, path::Path};

fn fixture() -> tempfile::TempDir {
    let temp = tempfile::tempdir().unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut registry: toml::Value =
        toml::from_str(&fs::read_to_string(root.join("registry/dot.toml")).unwrap()).unwrap();
    let mut files = vec![
        "registry/dot.ui.json".to_owned(),
        "LICENSES/dot-Public-Domain.txt".to_owned(),
    ];
    for item in registry["files"].as_array().unwrap() {
        files.push(format!(
            "upstream/slang-shaders/{}",
            item["path"].as_str().unwrap()
        ));
    }
    for file in files {
        let dest = temp.path().join(&file);
        fs::create_dir_all(dest.parent().unwrap()).unwrap();
        fs::copy(root.join(file), dest).unwrap();
    }
    let metadata = serde_json::json!({
        "name":{"en":"Dot","zh-CN":"掌机点阵"},
        "summary":{"en":"A dot matrix effect.","zh-CN":"为掌机游戏添加点阵效果。"},
        "tags":["shader","handheld","dot-matrix"],
        "readme":"# 掌机点阵\n\n安装后手动选择。\n"
    });
    let bytes = serde_json::to_vec(&metadata).unwrap();
    fs::write(temp.path().join("registry/dot.metadata.json"), &bytes).unwrap();
    registry["packaging"].as_table_mut().unwrap().insert("metadata_file".into(), toml::Value::try_from(
        serde_json::json!({"path":"registry/dot.metadata.json","sha256":format!("{:x}", Sha256::digest(&bytes))}),
    ).unwrap());
    fs::write(
        temp.path().join("registry/dot.toml"),
        toml::to_string(&registry).unwrap(),
    )
    .unwrap();
    temp
}

#[test]
fn v2_candidate_carries_localized_copy_and_separate_credits() {
    let source = fixture();
    let out = tempfile::tempdir().unwrap();
    continue_shader_carts::build_family(source.path(), "dot", out.path()).unwrap();
    let tree = out.path().join("dot");
    let manifest: toml::Value =
        toml::from_str(&fs::read_to_string(tree.join("cartfile.toml")).unwrap()).unwrap();
    assert_eq!(manifest["schema"].as_str(), Some("continue.cartfile.v2"));
    assert_eq!(manifest["name"]["zh-CN"].as_str(), Some("掌机点阵"));
    assert!(
        manifest["artifact"]["target"]
            .as_table()
            .unwrap()
            .is_empty()
    );
    assert!(tree.join("README.md").exists());
    assert!(
        fs::read_to_string(tree.join("CREDITS.md"))
            .unwrap()
            .contains("Themaister")
    );
}

#[test]
fn rejects_changed_metadata_before_writing_a_candidate() {
    let source = fixture();
    fs::write(source.path().join("registry/dot.metadata.json"), b"{}").unwrap();
    let out = tempfile::tempdir().unwrap();
    let error = continue_shader_carts::build_family(source.path(), "dot", out.path()).unwrap_err();
    assert!(error.to_string().contains("展示资料摘要不符"));
    assert!(!out.path().join("dot").exists());
}
