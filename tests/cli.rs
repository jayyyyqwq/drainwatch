use std::path::PathBuf;
use std::process::Command;

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_drainwatch"))
}

fn temp_csv(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("drainwatch-{}-{name}.csv", std::process::id()))
}

#[test]
fn simulate_then_analyse_finds_the_clog() {
    let file = temp_csv("clog");
    let sim = bin()
        .args(["simulate", "--clog-hours", "3", "--out"])
        .arg(&file)
        .output()
        .unwrap();
    assert!(sim.status.success());

    let out = bin().arg("analyse").arg(&file).output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        text.contains("first BLOCKED"),
        "no BLOCKED alert in:\n{text}"
    );
    std::fs::remove_file(file).ok();
}

#[test]
fn healthy_readings_never_reach_blocked() {
    let file = temp_csv("healthy");
    assert!(bin()
        .args(["simulate", "--clog-hours", "none", "--out"])
        .arg(&file)
        .status()
        .unwrap()
        .success());
    let out = bin().arg("analyse").arg(&file).output().unwrap();
    assert!(String::from_utf8_lossy(&out.stdout).contains("never reached BLOCKED"));
    std::fs::remove_file(file).ok();
}

#[test]
fn bad_input_fails_with_a_message() {
    let out = bin()
        .args(["analyse", "no-such-file.csv"])
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("no-such-file.csv"));

    let out = bin().arg("bogus").output().unwrap();
    assert!(!out.status.success());
}

#[test]
fn absurd_window_values_are_rejected_not_panicked_on() {
    let file = temp_csv("window");
    assert!(bin()
        .args(["simulate", "--out"])
        .arg(&file)
        .status()
        .unwrap()
        .success());
    for window in ["1e30", "12.9", "1000000000000000000", "2"] {
        let out = bin()
            .arg("analyse")
            .arg(&file)
            .args(["--window", window])
            .output()
            .unwrap();
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success(), "--window {window} should fail");
        assert!(
            !err.contains("panicked"),
            "--window {window} panicked: {err}"
        );
    }
    std::fs::remove_file(file).ok();
}

#[test]
fn misspelt_flags_are_errors() {
    let out = bin()
        .args(["analyse", "x.csv", "--windw", "5"])
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("unknown option"));
}
