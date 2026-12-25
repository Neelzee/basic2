use crate::{
    pmod::PModule,
    utils::{Input, convert_error},
};
use anyhow::{Context, Result};
use rstest::rstest;
use std::{fs::File, io::Read, path::PathBuf};

#[rstest]
fn test_can_parse_empty_program() -> Result<()> {
    let path: PathBuf = "../assets/basic-examples/EmptyExample.b2".into();
    let path = path.canonicalize().with_context(|| format!("{path:?}"))?;
    let mut file = File::open(&path).with_context(|| format!("{path:?}"))?;
    let mut buf = String::new();
    file.read_to_string(&mut buf)?;
    let input = Input::new(&buf);

    let result = PModule::parse_program(input);
    assert!(
        result.is_ok(),
        "{}",
        convert_error(input, result.unwrap_err())
    );
    Ok(())
}

#[rstest]
fn test_can_parse_basic_examples(
    #[base_dir = "../assets/basic-examples/"]
    #[mode = str]
    #[files("*.b2")]
    content: &str,
) {
    let input = Input::new(content);

    let result = PModule::parse_program(input);
    assert!(
        result.is_ok(),
        "{}",
        convert_error(input, result.unwrap_err())
    );
}

#[rstest]
fn test_can_parse_import_modules(
    #[base_dir = "../assets/imports/modules/"]
    #[mode = str]
    #[files("*.b2")]
    content: &str,
) {
    let input = Input::new(content);
    let result = PModule::parse_program(input);

    assert!(
        result.is_ok(),
        "{}",
        convert_error(input, result.unwrap_err())
    );
}

#[rstest]
fn test_can_parse_import_programs(
    #[base_dir = "../assets/imports/programs/"]
    #[mode = str]
    #[files("*.b2")]
    content: &str,
) {
    let input = Input::new(content);
    let result = PModule::parse_program(input);

    assert!(
        result.is_ok(),
        "{}",
        convert_error(input, result.unwrap_err())
    );
}

#[rstest]
fn test_can_parse_import_failing(
    #[base_dir = "../assets/imports/failing/"]
    #[mode = str]
    #[files("*.b2")]
    content: &str,
) {
    let input = Input::new(content);
    let result = PModule::parse_program(input);

    assert!(
        result.is_ok(),
        "{}",
        convert_error(input, result.unwrap_err())
    );
}

#[rstest]
fn test_can_parse_valid_examples(
    #[base_dir = "../assets/valid-examples/"]
    #[mode = str]
    #[files("*.b2")]
    content: &str,
) {
    let input = Input::new(content);
    let result = PModule::parse_program(input);

    assert!(
        result.is_ok(),
        "{}",
        convert_error(input, result.unwrap_err())
    );
}

#[rstest]
fn test_can_parse_trait_and_generics(
    #[base_dir = "../assets/traits-and-generics/"]
    #[mode = str]
    #[files("*.b2")]
    content: &str,
) {
    let input = Input::new(content);
    let result = PModule::parse_program(input);

    assert!(
        result.is_ok(),
        "{}",
        convert_error(input, result.unwrap_err())
    );
}

#[rstest]
fn test_cannot_parse_invalid_examples(
    #[base_dir = "../assets/invalid-examples/"]
    #[mode = str]
    #[files("*.b2")]
    content: &str,
) {
    let input = Input::new(content);
    let result = PModule::parse_program(input);

    assert!(
        result.is_err(),
        "expected this program to fail parsing, but it parsed successfully"
    );
}
