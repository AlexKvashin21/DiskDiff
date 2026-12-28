fn main() {
    println!("cargo:rerun-if-changed=assets/DiskDiff.res");
    let root = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    println!("cargo:rustc-link-arg-bin=DiskDiff={root}/assets/DiskDiff.res");
}
