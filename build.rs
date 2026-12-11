fn main() {
    println!("cargo:rerun-if-changed=assets/parsiterminal.rc");
    println!("cargo:rerun-if-changed=assets/parsiterminal.manifest");
    println!("cargo:rerun-if-changed=assets/parsiterminal.ico");
    let target = std::env::var("TARGET").unwrap_or_default();
    if target.contains("windows") {
        embed_resource::compile("assets/parsiterminal.rc", embed_resource::NONE).manifest_optional().unwrap();
    }
}
