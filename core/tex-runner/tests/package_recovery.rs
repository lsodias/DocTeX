//! Integração sem rede. Os dois binários são cópias do simulador criado neste teste.
use std::{env, fs, path::Path, process::Command};
use tex2docx_tex_runner::{RunnerConfig, run_tex_ground_truth};

#[test]
fn installation_requires_opt_in_and_retries_in_a_clean_directory() {
    let tmp = env::temp_dir().join(format!("doctex tinytex mock {}", std::process::id()));
    fs::create_dir(&tmp).unwrap();
    let bin = tmp.join("TinyTeX/bin/mock");
    fs::create_dir_all(&bin).unwrap();
    let engine = bin.join(format!("lualatex{}", env::consts::EXE_SUFFIX));
    let manager = bin.join(format!("tlmgr{}", env::consts::EXE_SUFFIX));
    let status = Command::new("rustc")
        .arg("--edition=2024")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/mock_tex.rs"))
        .arg("-o")
        .arg(&engine)
        .status()
        .unwrap();
    assert!(status.success());
    fs::copy(&engine, manager).unwrap();
    let src = tmp.join("project");
    fs::create_dir(&src).unwrap();
    let main = src.join("main.tex");
    fs::write(&main, "\\documentclass{article}").unwrap();
    let mut config = RunnerConfig {
        passes: 1,
        cache_dir: tmp.join("cache"),
        lualatex_override: Some(engine),
        ..Default::default()
    };
    let error = run_tex_ground_truth(&main, &config).unwrap_err();
    assert!(error.to_string().contains("--install-missing-packages"));
    assert!(!bin.join("queried").exists());
    assert!(!bin.join("installed").exists());
    config.install_missing_packages = true;
    let result = run_tex_ground_truth(&main, &config).unwrap();
    assert_eq!(result.raw_log, "retry succeeded");
    assert!(bin.join("queried").exists());
    assert!(bin.join("installed").exists());
    fs::remove_dir_all(tmp).unwrap();
}
