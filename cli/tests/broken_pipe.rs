#![cfg(unix)]

use std::process::Stdio;

#[test]
fn a_closed_stdout_ends_the_process_without_a_panic() {
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    let output = crate::common::cmd(env!("CARGO_BIN_EXE_tsk"))
        .args(["guide", "import"])
        .stdin(Stdio::null())
        .stdout(writer)
        .stderr(Stdio::piped())
        .output()
        .unwrap();

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!stderr.contains("panicked"), "{}", stderr);
    assert!(!stderr.contains("Broken pipe"), "{}", stderr);
    assert!(!stderr.contains("failed printing"), "{}", stderr);
    assert_ne!(
        output.status.code(),
        Some(101),
        "exited like a panic: {}",
        stderr
    );
}
