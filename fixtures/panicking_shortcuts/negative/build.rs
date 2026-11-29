// panicking_shortcuts negative: `build.rs` is excluded by default (build scripts report errors by panicking).
// Expected: no findings.

fn main() {
    let out = std::env::var("OUT_DIR").unwrap();
    let target = std::env::var("TARGET").expect("cargo sets TARGET");
    if out.is_empty() || target.is_empty() {
        panic!("missing build environment");
    }
    println!("cargo:rerun-if-changed=build.rs");
}
