use super::when::run;
use crate::tests::{prog, when::run_with_input};

const DOWN: &str = r#"DECL down(INT) : INT;
  IMPL down(n) DOES
    IF n == 0 THEN
      RETURN 0;
    FI
    RETURN down(n - 1) + 1;
  END"#;

#[test]
fn recursion_up_to_the_limit_succeeds() {
    let max = crate::interpreter::max_call_depth();
    let src: &'static str = Box::leak(
        prog(&format!("{DOWN}\nINVOKE PRINT(down({}));", max - 1))
            .to_string()
            .into_boxed_str(),
    );
    assert_eq!(run(src).unwrap(), [(max - 1).to_string()]);
}

#[test]
fn recursion_past_the_limit_is_a_stack_overflow_error() {
    let max = crate::interpreter::max_call_depth();
    let src: &'static str = Box::leak(
        prog(&format!("{DOWN}\nINVOKE PRINT(down({max}));"))
            .to_string()
            .into_boxed_str(),
    );
    let err = run(src).unwrap_err();
    assert!(err.contains("StackOverflow"), "{err}");
}

#[test]
fn infinite_recursion_is_a_stack_overflow_error() {
    let err = run(prog(
        r#"DECL forever(INT) : INT;
  IMPL forever(n) RETURN forever(n + 1);
  INVOKE PRINT(forever(0));"#,
    ))
    .unwrap_err();
    assert!(err.contains("StackOverflow"), "{err}");
}

#[test]
#[ignore]
fn native_stack_probe() {
    const STACK: usize = 64 * 1024 * 1024;
    std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(|| {
            let mut depth = 1;
            loop {
                let src: &'static str = Box::leak(
                    prog(&format!("{DOWN}\nINVOKE PRINT(down({depth}));"))
                        .to_string()
                        .into_boxed_str(),
                );
                run_with_input(src, &[]).unwrap();
                eprintln!("depth {depth}: ok");
                depth = (depth as f32 * 1.5).ceil() as usize;
            }
        })
        .unwrap()
        .join()
        .unwrap();
}
