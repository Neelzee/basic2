use super::when::run;

fn asset(path: &str) -> &'static str {
    let src = std::fs::read_to_string(format!("../assets/{path}")).unwrap();
    Box::leak(src.into_boxed_str())
}

const INCOMPLETE: [&str; 1] = ["SkillExample_2.b2"];

#[test]
fn every_complete_trait_and_generics_example_runs() {
    let mut files: Vec<_> = std::fs::read_dir("../assets/traits-and-generics")
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    files.sort();
    files.retain(|file| !INCOMPLETE.contains(&file.as_str()));
    assert!(!files.is_empty());
    for file in files {
        let result = run(asset(&format!("traits-and-generics/{file}")));
        assert!(result.is_ok(), "{file}: {result:?}");
    }
}

#[test]
fn generic_type_example_prints_the_generic_argument() {
    let out = run(asset("traits-and-generics/GenericType.b2")).unwrap();
    assert_eq!(out, ["10"]);
}

#[test]
fn skill_example_greets() {
    let out = run(asset("traits-and-generics/SkillUsage.b2")).unwrap();
    assert_eq!(out, ["Hello!"]);
}

#[test]
fn struct_example_updates_a_field() {
    let out = run(asset("basic-examples/StructExample.b2")).unwrap();
    assert_eq!(out, ["Nils", "Nils Michael"]);
}

#[test]
fn enum_example_resolves_enum_types_in_signatures() {
    run(asset("basic-examples/EnumExample.b2")).unwrap();
}

#[test]
fn point_example_resolves_its_struct_type() {
    let out = run(asset("valid-examples/Point.b2")).unwrap();
    assert_eq!(out, ["(3, 3)"]);
}

#[test]
fn skill_example_2_resolves_its_skill_types_and_stops_at_the_missing_failure_impl() {
    let err = run(asset("traits-and-generics/SkillExample_2.b2")).unwrap_err();
    assert!(err.contains("TraitErrMissingMethod"), "{err}");
    assert!(err.contains("failure"), "{err}");
    assert!(!err.contains("UnknownType"), "{err}");
}
