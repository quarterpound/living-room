use resvg::{tiny_skia, usvg};
use std::{env, fs, path::PathBuf};

fn main() {
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    println!("cargo:rerun-if-changed=assets");
    // LLVM-MinGW otherwise imports libunwind.dll from the build toolchain.
    if env::var("TARGET").unwrap().ends_with("-windows-gnullvm") {
        println!("cargo:rustc-link-lib=static=unwind");
    }

    // Keep vector sources editable without shipping an SVG renderer in the launcher.
    for name in [
        "steam",
        "xbox",
        "netflix",
        "plex",
        "youtube-tv",
        "couch",
        "settings",
        "icon",
    ] {
        let svg = fs::read(format!("assets/{name}.svg")).unwrap();
        let tree = usvg::Tree::from_data(&svg, &usvg::Options::default()).unwrap();
        let scale = if name == "icon" { 4 } else { 3 };
        let size = tree.size().to_int_size();
        let mut pixels =
            tiny_skia::Pixmap::new(size.width() * scale, size.height() * scale).unwrap();
        let transform = tiny_skia::Transform::from_scale(scale as f32, scale as f32);
        resvg::render(&tree, transform, &mut pixels.as_mut());
        let path = out.join(format!("{name}.png"));
        pixels.save_png(&path).unwrap();

        if name == "icon" && env::var("CARGO_CFG_TARGET_OS").unwrap() == "windows" {
            let mut icon = ico::IconDir::new(ico::ResourceType::Icon);
            let image = ico::IconImage::read_png(fs::File::open(path).unwrap()).unwrap();
            icon.add_entry(ico::IconDirEntry::encode(&image).unwrap());
            let ico_path = out.join("launcher.ico");
            icon.write(fs::File::create(&ico_path).unwrap()).unwrap();
            let manifest = out.join("living-room.manifest");
            fs::write(
                &manifest,
                include_str!("assets/living-room.manifest")
                    .replace("@VERSION@", env!("CARGO_PKG_VERSION")),
            )
            .unwrap();
            winresource::WindowsResource::new()
                .set_icon(ico_path.to_str().unwrap())
                .set_manifest_file(manifest.to_str().unwrap())
                .set("CompanyName", "quarterpound")
                .set("FileDescription", "Living Room")
                .set("InternalName", "living-room")
                .set("OriginalFilename", "living-room.exe")
                .set("ProductName", "Living Room")
                .set("Comments", env!("CARGO_PKG_REPOSITORY"))
                .compile()
                .unwrap();
        }
    }
}
