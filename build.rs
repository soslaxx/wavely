use std::{env, fs, path::PathBuf};
fn main() {
    println!("cargo:rerun-if-changed=assets");
    #[cfg(windows)]
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winresource::WindowsResource::new()
            .set_icon("assets/logo.ico")
            .set(
                "FileDescription",
                "Wavely — независимый музыкальный клиент для VK Музыки",
            )
            .set("ProductName", "Wavely")
            .set("OriginalFilename", "wavely.exe")
            .set("LegalCopyright", "Wavely contributors")
            .compile()
            .unwrap();
    }
    let mut src = String::new();
    for (dir, name, ext) in [
        ("icons", "ICONS", "svg"),
        ("covers", "COVERS", "jpg"),
        ("moods", "MOODS", "png"),
    ] {
        let mut files: Vec<_> = fs::read_dir(format!("assets/{dir}"))
            .unwrap()
            .flatten()
            .map(|f| f.path())
            .filter(|p| p.extension().and_then(|x| x.to_str()) == Some(ext))
            .collect();
        files.sort();
        src += &format!("pub static {name}: &[(&str,&[u8])] = &[\n");
        for f in files {
            src += &format!(
                "({:?},include_bytes!({:?})),\n",
                f.file_stem().unwrap(),
                f.canonicalize().unwrap()
            );
        }
        src += "];\n";
    }
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("assets.rs"),
        src,
    )
    .unwrap();
}
