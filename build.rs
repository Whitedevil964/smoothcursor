fn main() {
    println!("cargo:rerun-if-changed=assets/app-icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default() == "windows" {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/app-icon.ico");
        res.set("ProductName", "Smooth Cursor");
        res.set("FileDescription", "Smooth Cursor");
        res.compile().expect("Failed to embed app-icon.ico into executable");
    }
}
