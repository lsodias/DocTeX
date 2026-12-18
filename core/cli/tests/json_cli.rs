//! Contrato de automação independente de TeX, Pandoc e Word.
use serde_json::Value;
use std::{
    fs,
    process::{Command, Output},
};
use tex2docx_ooxml_emitter::{StyleProfile, write_reference_template_docx};

fn cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_tex2docx"))
}

fn response(out: &Output, command: &str) -> Value {
    let value: Value =
        serde_json::from_slice(&out.stdout).expect("stdout deve conter um único JSON");
    assert_eq!(value["command"], command);
    assert_eq!(value["ok"], out.status.success());
    if out.status.success() {
        assert!(value["error"].is_null());
    } else {
        assert!(!value["error"].as_str().unwrap().is_empty());
    }
    value
}

#[test]
fn validate_accepts_docx_and_rejects_invalid_opc_and_missing_files() {
    let dir = std::env::temp_dir().join(format!("doctex validate {}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("referência.docx");
    write_reference_template_docx(StyleProfile::DefaultAcademic, &path).unwrap();
    let run = || {
        cli()
            .arg("validate")
            .arg(&path)
            .arg("--json")
            .output()
            .unwrap()
    };
    let valid = run();
    assert_eq!(valid.status.code(), Some(0));
    assert_eq!(response(&valid, "validate")["valid"], true);
    let human = cli().arg("validate").arg(&path).output().unwrap();
    assert!(human.status.success());
    assert!(String::from_utf8(human.stdout).unwrap().contains("Tier 0"));

    // ZIP íntegro sem o manifesto OPC.
    zip::ZipWriter::new(fs::File::create(&path).unwrap())
        .finish()
        .unwrap();
    let invalid = run();
    assert_eq!(invalid.status.code(), Some(1));
    let json = response(&invalid, "validate");
    assert_eq!(json["valid"], false);
    assert!(
        json["error"]
            .as_str()
            .unwrap()
            .contains("[Content_Types].xml")
    );
    let human = cli().arg("validate").arg(&path).output().unwrap();
    assert!(!human.status.success());
    assert!(
        String::from_utf8(human.stderr)
            .unwrap()
            .contains("[Content_Types].xml")
    );
    fs::write(&path, b"ZIP truncado").unwrap();
    assert_eq!(response(&run(), "validate")["valid"], false);
    fs::remove_file(&path).unwrap();
    assert_eq!(response(&run(), "validate")["valid"], false);
    fs::remove_dir(dir).unwrap();
}

#[test]
fn doctor_exposes_missing_and_installed_tools() {
    let out = cli().args(["doctor", "--json"]).output().unwrap();
    let value = response(&out, "doctor");
    let mut all = true;
    for name in ["lualatex", "dvisvgm", "pandoc"] {
        let tool = &value["tools"][name];
        let found = tool["found"].as_bool().unwrap();
        assert_eq!(found, tool["path"].is_string());
        all &= found;
    }
    assert_eq!(all, out.status.success());
    assert_eq!(
        value["distribution"].is_string(),
        value["tools"]["lualatex"]["found"]
    );
    let manager = &value["tools"]["tlmgr"];
    assert_eq!(manager["found"], manager["path"].is_string());
    let text = cli().arg("doctor").output().unwrap();
    let stdout = String::from_utf8(text.stdout).unwrap();
    assert!(stdout.contains("Distribuição TeX") && stdout.contains("tlmgr"));
    assert_eq!(out.status.success(), text.status.success());
}

#[test]
fn invalid_arguments_are_machine_readable() {
    for args in [
        &["validate", "--json"][..],
        &["doctor", "--unknown", "--json"],
        &["compile", "--json"],
        &[
            "compile",
            "x.tex",
            "--no-tex",
            "--install-missing-packages",
            "--json",
        ],
        &["compile", "a.tex", "--report-schema", "v3", "--json"],
        &["compile", "a.tex", "--report-schema", "--json"],
        &["compile", "a.tex", "--report", "--json"],
    ] {
        let out = cli().args(args).output().unwrap();
        assert_eq!(out.status.code(), Some(2));
        response(&out, args[0]);
    }
}

#[test]
fn compile_io_failure_is_machine_readable() {
    let missing = std::env::temp_dir().join(format!("missing-{}.tex", std::process::id()));
    let out = cli()
        .args(["compile", "--json", "--no-tex"])
        .arg(missing)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    response(&out, "compile");
}

#[test]
fn doctor_reports_only_the_active_distributions_manager() {
    let root = std::env::temp_dir().join(format!("doctex discovery {}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let bin = root.join("TinyTeX/bin/mock");
    let other = root.join("texlive/bin/mock");
    fs::create_dir_all(&bin).unwrap();
    fs::create_dir_all(&other).unwrap();
    let suffix = std::env::consts::EXE_SUFFIX;
    let manager = format!("tlmgr{suffix}");
    for name in ["lualatex", "dvisvgm", "pandoc"] {
        fs::copy(
            std::env::current_exe().unwrap(),
            bin.join(format!("{name}{suffix}")),
        )
        .unwrap();
    }
    fs::copy(std::env::current_exe().unwrap(), other.join(&manager)).unwrap();
    let run = || {
        cli()
            .env("PATH", std::env::join_paths([&bin, &other]).unwrap())
            .args(["doctor", "--json"])
            .output()
            .unwrap()
    };
    let out = run();
    let absent = response(&out, "doctor");
    assert!(out.status.success());
    assert_eq!(absent["distribution"], "TinyTeX");
    assert_eq!(absent["tools"]["tlmgr"]["found"], false);
    assert!(absent["tools"]["tlmgr"]["path"].is_null());
    fs::copy(other.join(&manager), bin.join(&manager)).unwrap();
    let present = response(&run(), "doctor");
    assert_eq!(present["tools"]["tlmgr"]["found"], true);
    let path = std::path::Path::new(present["tools"]["tlmgr"]["path"].as_str().unwrap());
    assert_eq!(
        path.canonicalize().unwrap(),
        bin.join(manager).canonicalize().unwrap()
    );
    fs::remove_dir_all(root).unwrap();
}
