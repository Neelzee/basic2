use super::when::run_in;
use std::{fs, path::Path};

const ROOT: &str = "../assets/imports";

fn sources(dir: &str) -> Vec<(String, &'static str, String)> {
    let mut files: Vec<_> = fs::read_dir(Path::new(ROOT).join(dir))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "b2"))
        .collect();
    files.sort();
    assert!(!files.is_empty(), "no programs in {dir}");
    files
        .into_iter()
        .map(|path| {
            let name = path.file_stem().unwrap().to_string_lossy().to_string();
            let src: &'static str = Box::leak(fs::read_to_string(&path).unwrap().into_boxed_str());
            let expected = fs::read_to_string(path.with_extension("expected")).unwrap();
            (name, src, expected)
        })
        .collect()
}

fn run_program(src: &'static str) -> Result<Vec<String>, String> {
    run_in(src, &[], &format!("{ROOT}/modules"))
}

#[test]
fn every_import_program_prints_what_its_expected_file_says() {
    for (name, src, expected) in sources("programs") {
        let out = run_program(src).unwrap_or_else(|e| panic!("{name}: {e}"));
        let expected: Vec<&str> = expected.lines().collect();
        assert_eq!(out, expected, "{name}");
    }
}

#[test]
fn every_failing_import_program_fails_with_the_expected_error() {
    for (name, src, expected) in sources("failing") {
        let error = run_program(src).expect_err(&format!("{name} should fail"));
        let needle = expected.trim();
        assert!(
            error.contains(needle),
            "{name}: expected {needle:?} in {error}"
        );
    }
}

#[test]
fn every_module_parses_on_its_own() {
    for (name, src, _) in sources_without_expectations("modules") {
        let parsed = parser::pmod::PModule::parse_program(parser::utils::Input::new(src));
        assert!(parsed.is_ok(), "{name}");
    }
}

fn sources_without_expectations(dir: &str) -> Vec<(String, &'static str, ())> {
    let mut files: Vec<_> = fs::read_dir(Path::new(ROOT).join(dir))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    files.sort();
    files
        .into_iter()
        .map(|path| {
            let name = path.file_stem().unwrap().to_string_lossy().to_string();
            let src: &'static str = Box::leak(fs::read_to_string(&path).unwrap().into_boxed_str());
            (name, src, ())
        })
        .collect()
}
