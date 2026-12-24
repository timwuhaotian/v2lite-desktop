#[cfg(windows)]
fn main() -> Result<(), embed_resource::CompilationResult> {
    println!("cargo::rerun-if-changed=v2lite.rc");
    println!("cargo::rerun-if-changed=../../resources/AppIcon.ico");
    embed_resource::compile("v2lite.rc", embed_resource::NONE).manifest_required()
}

#[cfg(not(windows))]
fn main() {
    println!("cargo::rerun-if-changed=build.rs");
}
