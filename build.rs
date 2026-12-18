fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    #[cfg(windows)]
    winresource::WindowsResource::new()
        .set_icon("assets/icon.ico")
        .set("ProductName", "Collector")
        .set("FileDescription", "Collector")
        .compile()
        .expect("Windows application resources");
}
