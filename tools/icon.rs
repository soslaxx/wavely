use image::{
    RgbaImage,
    imageops::{FilterType, resize},
};
fn main() {
    // Convert the exported black matte into the icon's alpha channel.
    let mut source = image::open("assets/Wavely.png").unwrap().into_rgba8();
    for pixel in source.pixels_mut() {
        let peak = *pixel.0[..3].iter().max().unwrap() as u32;
        pixel[3] = if peak < 30 {
            0
        } else if peak >= 224 {
            255
        } else {
            (peak * 255 / 240) as u8
        };
        if pixel[3] == 0 {
            pixel.0 = [0; 4];
        }
    }
    let sizes = [16u32, 20, 24, 32, 40, 48, 64, 96, 128, 256];
    let mut table = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut data = vec![];
    for size in sizes {
        let mut icon: RgbaImage = resize(&source, size, size, FilterType::Lanczos3);
        for p in icon.pixels_mut() {
            let alpha = p[3] as u32;
            if alpha < 6 {
                p.0 = [0; 4];
                continue;
            }
            for c in &mut p.0[..3] {
                *c = ((*c as u32 * 255 / alpha).min(255)) as u8
            }
        }
        let mut buf = std::io::Cursor::new(Vec::new());
        icon.write_to(&mut buf, image::ImageFormat::Png).unwrap();
        let png = buf.into_inner();
        if size == 256 {
            std::fs::write("assets/logo.png", &png).unwrap();
        }
        table.extend([size as u8, size as u8, 0, 0, 1, 0, 32, 0]);
        table.extend((png.len() as u32).to_le_bytes());
        table.extend(((6 + 16 * sizes.len() + data.len()) as u32).to_le_bytes());
        data.extend(png);
    }
    table.extend(data);
    std::fs::write("assets/logo.ico", table).unwrap();
}
