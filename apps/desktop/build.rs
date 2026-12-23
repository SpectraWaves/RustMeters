fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    res.set_icon("../../packaging/windows/icons/rustmeters.ico");
    res.set("FileDescription", "RustMeters");
    res.set("ProductName", "RustMeters");
    res.compile().expect("failed to embed Windows resource");
    println!("cargo::rerun-if-changed=../../packaging/windows/icons/rustmeters.ico");
}
