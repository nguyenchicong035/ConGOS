use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=res/app.rc");
    println!("cargo:rerun-if-changed=res/app.manifest");
    println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
    embed_resource::compile("res/app.rc", embed_resource::NONE)
        .manifest_required()
        .expect("failed to compile res/app.rc");

    let manifest_dir = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let root_zip = manifest_dir.join("..").join("..").join("ConGOS-Package.zip");
    println!("cargo:rerun-if-changed={}", root_zip.display());

    let out_dir = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let pkg_copy = out_dir.join("ConGOS-Package.zip");
    if root_zip.is_file() {
        std::fs::copy(&root_zip, &pkg_copy).expect("copy ConGOS-Package.zip");
    } else if !pkg_copy.is_file() {
        std::fs::write(&pkg_copy, []).expect("write placeholder zip");
    }
    println!("cargo:rustc-env=CONGOS_PKG_ZIP={}", pkg_copy.display());
}
