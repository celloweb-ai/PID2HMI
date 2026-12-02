fn main() {
    let target_os = std::env::var("CARGO_CFG_TARGET_OS")
        .expect("Cargo must provide the target operating system");
    assert_eq!(
        target_os, "windows",
        "pid-iced supports Windows targets only; shared crates retain their own platform support"
    );
}
