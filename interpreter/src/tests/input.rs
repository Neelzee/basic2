use super::when::run_with_input;

fn prog(body: &str) -> &'static str {
    let src = format!("BEGIN MODULE T\n{body}\nMODULE T END");
    Box::leak(src.into_boxed_str())
}

const ECHO: &str = r#"
WHEN INPUT("> ") THEN
  Hopefully.Gotcha(line) FOLLOWS INVOKE PRINT(line); END
  Hopefully.Alas FOLLOWS INVOKE PRINT("end of input"); END
END
"#;

#[test]
fn input_gives_the_line_when_there_is_one() {
    let out = run_with_input(prog(ECHO), &["hello"]).unwrap();
    assert_eq!(out, ["hello"]);
}

#[test]
fn input_gives_alas_at_the_end_of_input() {
    let out = run_with_input(prog(&format!("{ECHO}\n{ECHO}")), &["one"]).unwrap();
    assert_eq!(out, ["one", "end of input"]);
}

#[test]
fn empty_line_is_still_a_line() {
    let out = run_with_input(prog(ECHO), &[""]).unwrap();
    assert_eq!(out, [""]);
}

#[test]
fn parse_int_reads_whole_numbers() {
    let mut results = Vec::new();
    for input in ["42", "-7", "abc", "4x", "", "99999999999"] {
        let src = format!(
            r#"WHEN PARSE_INT("{input}") THEN
  Hopefully.Gotcha(n) FOLLOWS INVOKE PRINT(n); END
  Hopefully.Alas FOLLOWS INVOKE PRINT("alas"); END
END"#
        );
        results.push(run_with_input(prog(&src), &[]).unwrap().join(","));
    }
    assert_eq!(results, ["42", "-7", "alas", "alas", "alas", "alas"]);
}

#[test]
fn input_result_is_comparable_and_printable() {
    let out = run_with_input(
        prog(
            r#"LET a = INPUT("");
INVOKE PRINT(a);
INVOKE PRINT(a == Hopefully.Gotcha("x"));
INVOKE PRINT(a != Hopefully.Alas);
INVOKE PRINT(Hopefully.Alas);"#,
        ),
        &["x"],
    )
    .unwrap();
    assert_eq!(
        out,
        ["Hopefully.Gotcha(x)", "TRUE", "TRUE", "Hopefully.Alas"]
    );
}

#[test]
fn fizzbuzz_reads_numbers_until_q() {
    let src = std::fs::read_to_string("../assets/valid-examples/FizzBuzz.b2").unwrap();
    let src: &'static str = Box::leak(src.into_boxed_str());
    let out = run_with_input(src, &["3", "5", "15", "7", "abc", "Q", "9"]).unwrap();
    let prompt = "Input a number, or Q to quit";
    assert_eq!(
        out,
        [
            "==========",
            "Welcome to FIZZBUZZ",
            "==========",
            prompt,
            "Fizz",
            prompt,
            "Buzz",
            prompt,
            "FizzBuzz",
            prompt,
            "",
            prompt,
            "That is not a number",
            prompt,
        ]
    );
}

#[test]
fn fizzbuzz_stops_when_input_runs_out() {
    let src = std::fs::read_to_string("../assets/valid-examples/FizzBuzz.b2").unwrap();
    let src: &'static str = Box::leak(src.into_boxed_str());
    let out = run_with_input(src, &["3"]).unwrap();
    assert_eq!(
        out.last().map(String::as_str),
        Some("Input a number, or Q to quit")
    );
    assert!(out.contains(&"Fizz".to_string()));
}
