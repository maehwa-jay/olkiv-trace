use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_trace-cli"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn nics_prints_the_inventory_as_json() {
    let output = run(&["nics", "--json"]);
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stderr.is_empty());
    let inventory: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let adapters = inventory["adapters"].as_array().unwrap();
    assert!(adapters.iter().any(|a| a["bsdName"] == "lo0"));
}

#[test]
fn nics_accepts_no_other_arguments() {
    for args in [
        &["nics"][..],
        &["nics", "--json", "en0"],
        &["nics", "--set"],
    ] {
        assert_eq!(run(args).status.code(), Some(2), "{args:?}");
    }
}
