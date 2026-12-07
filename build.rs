fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        let plist =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("macos/preview/WorkerInfo.plist");
        println!("cargo:rerun-if-changed={}", plist.display());
        println!(
            "cargo:rustc-link-arg-bin=anton_worker=-Wl,-sectcreate,__TEXT,__info_plist,{}",
            plist.display()
        );
    }
    #[cfg(feature = "desktop")]
    slint_build::compile("ui/appwindow.slint").expect("compile desktop UI");
}
