use image::{
    ExtendedColorType,
    codecs::ico::{IcoEncoder, IcoFrame},
    imageops::FilterType,
};
use std::{
    env,
    fs::{self, File},
    path::PathBuf,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-changed=assets/avatar.png");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let source = image::open("assets/avatar.png")?;
    let mut frames = Vec::new();
    for size in [16, 24, 32, 48, 64, 128, 256] {
        let pixels = source
            .resize_exact(size, size, FilterType::Lanczos3)
            .into_rgba8();
        if size == 64 {
            fs::write(out.join("avatar.rgba"), pixels.as_raw())?;
        }
        frames.push(IcoFrame::as_png(
            &pixels,
            size,
            size,
            ExtendedColorType::Rgba8,
        )?);
    }
    let icon = out.join("AudioBridge.ico");
    IcoEncoder::new(File::create(&icon)?).encode_images(&frames)?;
    winresource::WindowsResource::new()
        .set("ProductName", "AudioBridge")
        .set("FileDescription", "AudioBridge — Voice & App Mixer")
        .set_icon(icon.to_str().ok_or("Invalid icon path")?)
        .compile()?;
    Ok(())
}
