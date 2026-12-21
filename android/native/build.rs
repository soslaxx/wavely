use std::{fs, path::PathBuf};
fn main() {
    let root = PathBuf::from("../../src");
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    fs::create_dir_all(out.join("vk")).unwrap();
    for name in ["mod", "models", "auth", "client", "service"] {
        let path = root.join(format!("vk/{name}.rs"));
        println!("cargo:rerun-if-changed={}", path.display());
        let mut data = fs::read_to_string(path)
            .unwrap()
            .replace("Wavely Windows", "Wavely Android");
        if name == "models" {
            data = data.replace(
                "#[derive(Clone, Debug, Default)]",
                "#[derive(Clone, Debug, Default, Serialize, Deserialize)]",
            );
        }
        fs::write(out.join(format!("vk/{name}.rs")), data).unwrap();
    }
    let path = root.join("ui/providers.rs");
    println!("cargo:rerun-if-changed={}", path.display());
    let text = fs::read_to_string(path).unwrap();
    let (head, _) = text
        .split_once("impl App {")
        .expect("lyrics provider boundary");
    fs::write(
        out.join("providers.rs"),
        head.replace("use super::*;", "use std::time::Duration;")
            .replace("async fn lookup(", "pub async fn lookup("),
    )
    .unwrap();
    fs::write(out.join("modules.rs"), "pub mod vk; mod providers;").unwrap();
}
