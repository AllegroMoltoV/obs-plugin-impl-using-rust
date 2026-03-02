use std::env;
use std::path::PathBuf;

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let deps_lib = manifest_dir
        .join("sample-plugin-using-rust")
        .join(".deps")
        .join("lib");

    println!("cargo:rustc-link-search=native={}", deps_lib.display());
    println!("cargo:rustc-link-lib=obs");
}
