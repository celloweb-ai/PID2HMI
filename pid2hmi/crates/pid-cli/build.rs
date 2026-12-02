fn main() {
    let target_os = std::env::var("CARGO_CFG_TARGET_OS")
        .expect("Cargo must provide the target operating system");
    assert_eq!(target_os, "windows", "pid-cli supports Windows targets only");
}
