fn main() {
    #[cfg(target_os = "macos")]
    link_version_checks();
    tauri_build::build()
}

/// llama.cpp asks which macOS it runs on. The answer comes from a small library that ships with
/// Apple's compiler, which Rust does not link by itself.
#[cfg(target_os = "macos")]
fn link_version_checks() {
    let answer = std::process::Command::new("/usr/bin/clang")
        .arg("-print-resource-dir")
        .output()
        .expect("Apple's compiler is missing. Run: xcode-select --install");
    let folder = String::from_utf8(answer.stdout).expect("a readable path");
    println!("cargo:rustc-link-arg={}/lib/darwin/libclang_rt.osx.a", folder.trim());
}
