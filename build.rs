#[path = "src/i18n/build.rs"]
mod catalog;
#[cfg(windows)]
#[path = "scripts/lib/build-uninstall.rs"]
mod uninstaller;
use std::{env, fs, path::PathBuf};
fn rounded(x: f32, y: f32, width: f32, height: f32, r: f32) -> bool {
    let dx = (x.abs() - width / 2. + r).max(0.);
    let dy = (y.abs() - height / 2. + r).max(0.);
    dx * dx + dy * dy <= r * r
}
fn icon(n: u32) -> Vec<u8> {
    render_icon(n, false)
}
pub fn render_icon(n: u32, mask: bool) -> Vec<u8> {
    let mut pixels = Vec::new();
    let steps = if n > 256 { 2 } else { 5 };
    for y in 0..n {
        for x in 0..n {
            let mut value = [0u32; 4];
            for j in 0..steps {
                for i in 0..steps {
                    let x = (x as f32 + (i as f32 + 0.5) / steps as f32) / n as f32 - 0.5;
                    let y = (y as f32 + (j as f32 + 0.5) / steps as f32) / n as f32 - 0.5;
                    if !rounded(x, y, 0.94, 0.94, 0.255) {
                        continue;
                    }
                    // Five rounded bars echo the transport's spectrum mark.
                    let bar = [0.22, 0.45, 0.65, 0.36, 0.18]
                        .into_iter()
                        .enumerate()
                        .any(|(k, h)| rounded(x - (k as f32 - 2.) * 0.131, y, 0.078, h, 0.039));
                    let t = (0.5 - 0.45 * x - 0.55 * y).clamp(0., 1.);
                    let color = if mask {
                        if bar { [255; 3] } else { [0; 3] }
                    } else if bar {
                        [255, 255, 255]
                    } else {
                        [
                            67 + (43. * t) as u32,
                            69 + (85. * t) as u32,
                            198 + (53. * t) as u32,
                        ]
                    };
                    for idx in 0..3 {
                        value[idx] += color[idx];
                    }
                    value[3] += 1;
                }
            }
            for c in &value[..3] {
                pixels.push((c / value[3].max(1)) as u8);
            }
            pixels.push((value[3] * 255 / (steps * steps)) as u8);
        }
    }
    let mut bytes = vec![];
    {
        let mut e = png::Encoder::new(&mut bytes, n, n);
        e.set_color(png::ColorType::Rgba);
        e.set_depth(png::BitDepth::Eight);
        e.write_header().unwrap().write_image_data(&pixels).unwrap();
    }
    bytes
}
// The index needs only the first letter. Keep empty Unicode blocks and
// the full pronunciation dictionary out of the shipped program.
fn package_index(out: &std::path::Path) {
    use pinyin::ToPinyin;
    let mut pages = [0u8; 0x110000 / 1024];
    let mut initials = Vec::new();
    for (i, page) in pages.iter_mut().enumerate() {
        let mut block = [0u8; 1024];
        for (j, letter) in block.iter_mut().enumerate() {
            if let Some(py) = char::from_u32((i * 1024 + j) as u32).and_then(|ch| ch.to_pinyin()) {
                *letter = py.first_letter().as_bytes()[0];
            }
        }
        if block.iter().any(|c| *c != 0) {
            *page = u8::try_from(initials.len() / 1024 + 1).unwrap();
            initials.extend_from_slice(&block);
        }
    }
    fs::write(out.join("index.pages"), pages).unwrap();
    fs::write(out.join("index.initials"), initials).unwrap();
}

// Store the original illustration in the source distribution. Ship one
// high-quality JPEG at the same pixel dimensions in the native program.
fn package_illustration(out: &std::path::Path) {
    println!("cargo:rerun-if-changed=assets/dusk.png");
    let art = image::open("assets/dusk.png").unwrap().into_rgb8();
    let file = fs::File::create(out.join("dusk.jpg")).unwrap();
    let mut writer = std::io::BufWriter::new(file);
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut writer, 94)
        .encode_image(&art)
        .unwrap();
    std::io::Write::flush(&mut writer).unwrap();
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    #[cfg(windows)]
    if uninstaller::resource_job(&out) {
        return;
    }
    println!("cargo:rerun-if-changed=src/i18n/build.rs");
    // Avoid resizing images in the middle of a theme transition.
    for size in [16, 24, 32, 48, 64, 128, 256] {
        fs::write(
            out.join(format!("badge-{size}.png")),
            render_icon(size, true),
        )
        .unwrap();
    }
    fs::write(out.join("tray.png"), icon(32)).unwrap();
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux") {
        fs::write(out.join("app-linux.png"), icon(256)).unwrap();
    }
    catalog::generate(&out);
    package_index(&out);
    package_illustration(&out);
    #[cfg(windows)]
    if env::var("CARGO_CFG_TARGET_OS").unwrap() == "windows" {
        if env::var("PROFILE").as_deref() == Ok("release") {
            // Match the stripped release profile for both MSVC and rust-lld.
            println!("cargo:rustc-link-arg=/DEBUG:NONE");
            println!("cargo:rustc-link-arg=/OPT:REF,ICF");
        }
        // GPUI already supplies the main manifest. The unpacker must also
        // request the caller's token, including on 32-bit Windows.
        if env::var_os("CARGO_FEATURE_PACKED_SETUP").is_some() {
            println!("cargo:rustc-link-arg-bin=waveleaf-setup=/MANIFEST:EMBED");
            println!(
                "cargo:rustc-link-arg-bin=waveleaf-setup=/MANIFESTUAC:level='asInvoker' uiAccess='false'"
            );
        }
        let sizes = [16, 24, 32, 48, 64, 128, 256];
        let mut ico = vec![0, 0, 1, 0, sizes.len() as u8, 0];
        let mut offset = 6 + sizes.len() as u32 * 16;
        let mut images = Vec::new();
        for n in sizes {
            let image = icon(n);
            ico.extend([n as u8, n as u8, 0, 0, 1, 0, 32, 0]);
            ico.extend((image.len() as u32).to_le_bytes());
            ico.extend(offset.to_le_bytes());
            offset += image.len() as u32;
            images.extend(image);
        }
        ico.extend(images);
        let path = out.join("Waveleaf.ico");
        fs::write(&path, ico).unwrap();
        winresource::WindowsResource::new()
            .set_resource_file(out.join("waveleaf.rc").to_str().unwrap())
            .compile()
            .unwrap();
        uninstaller::build(&out, "Waveleaf", "听澜", "听澜卸载向导");
    }
    if env::var("CARGO_CFG_TARGET_OS").unwrap() == "macos" {
        let dir = out.join("Waveleaf.iconset");
        fs::create_dir_all(&dir).unwrap();
        for n in [16, 32, 128, 256, 512] {
            for factor in [1, 2] {
                let variant = if factor == 2 { "@2x" } else { "" };
                fs::write(
                    dir.join(format!("icon_{n}x{n}{variant}.png")),
                    icon(n * factor),
                )
                .unwrap();
            }
        }
    }
}
