//! Check the crate boundary in CI and in a normal cargo test run.
use std::{fs, path::Path, process::Command};

#[test]
fn only_the_four_runtime_dependencies_are_declared() {
    let output = Command::new(env!("CARGO"))
        .args(["metadata", "--locked", "--no-deps", "--format-version", "1"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let metadata: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let package = metadata["packages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|pkg| pkg["name"] == env!("CARGO_PKG_NAME"))
        .unwrap();
    let mut names = Vec::new();
    for dep in package["dependencies"].as_array().unwrap() {
        assert!(dep["kind"].is_null(), "dev/build dependency: {dep}");
        names.push(dep["name"].as_str().unwrap());
    }
    names.sort_unstable();
    assert_eq!(names, ["serde", "serde_json", "sha2", "thiserror"]);
}

#[test]
fn product_names_stay_out_of_protocol_sources() {
    check_sources(Path::new("src"));
}

fn check_sources(dir: &Path) {
    const FORBIDDEN: &[&str] = &[
        "ahti", "conduit", "cdevents", "toimija", "sykli", "ohjaa", "vessa", "tapio", "selko",
        "polku", "teko", "kisko", "sauma", "portti",
    ];
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        let kind = entry.file_type().unwrap();
        if kind.is_dir() {
            check_sources(&path);
            continue;
        }
        assert!(kind.is_file(), "expected a source file: {}", path.display());
        let text = fs::read_to_string(&path).unwrap().to_ascii_lowercase();
        for (index, line) in text.lines().enumerate() {
            for name in FORBIDDEN {
                assert!(
                    !line.contains(name),
                    "{}:{}: forbidden name {name}",
                    path.display(),
                    index + 1
                );
            }
        }
    }
}
