//! Compresses PNG textures to BC7 (tools/upscale/bc7.py runs it; built with the feature `encoder` only).
//!   texture_blocks <list> <in-dir> <out-dir>
//! Each line of <list> is a PNG's name; `<out-dir>/<name>.dds` gets its MIP chain, made as the game makes it. One line a file
//! on stdout: name, width, height, whether it is opaque, the top level's error in dB (colour, alpha), the texels
//! that were fully opaque and no longer are.
//!
//! A block that is fully opaque stays so: a texture whose every texel is 255 is drawn without blending.

use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use ee_render::renderer::texture_blocks::{BlockLevel, BlockTexture, BLOCK_BYTES};
use ee_render::renderer::textures::{levels, Image, TextureLoad};
use intel_tex_2::{bc7, RgbaSurface};

/// The level with its last column and row repeated to whole blocks.
fn padded(image: &Image) -> Image {
    let (width, height) = (image.width.next_multiple_of(4), image.height.next_multiple_of(4));
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let at = ((y.min(image.height - 1) * image.width + x.min(image.width - 1)) * 4) as usize;
            rgba.extend_from_slice(&image.rgba[at..at + 4]);
        }
    }
    Image { width, height, rgba }
}

/// Whether each block's 16 texels are all fully opaque.
fn opaque_blocks(image: &Image) -> Vec<bool> {
    let across = (image.width / 4) as usize;
    let mut opaque = vec![true; across * (image.height / 4) as usize];
    for (i, texel) in image.rgba.as_chunks::<4>().0.iter().enumerate() {
        let (x, y) = (i % image.width as usize, i / image.width as usize);
        opaque[y / 4 * across + x / 4] &= texel[3] == 255;
    }
    opaque
}

fn compress(image: &Image) -> BlockLevel {
    let image_blocks = padded(image);
    let surface = RgbaSurface {
        data: &image_blocks.rgba,
        width: image_blocks.width,
        height: image_blocks.height,
        stride: image_blocks.width * 4,
    };
    let opaque = opaque_blocks(&image_blocks);
    let mut blocks = if opaque.contains(&false) {
        bc7::compress_blocks(&bc7::alpha_slow_settings(), &surface)
    } else {
        vec![0; opaque.len() * BLOCK_BYTES]
    };
    // the opaque blocks: the colour modes' best, and where that is not quite opaque (mode 6), the best without it
    let no_mode_6 = {
        let mut settings = bc7::opaque_slow_settings();
        settings.mode_selection = [true, true, false, false];
        settings
    };
    let mut wanted = opaque;
    for settings in [bc7::opaque_slow_settings(), no_mode_6] {
        if !wanted.contains(&true) {
            break;
        }
        let made = bc7::compress_blocks(&settings, &surface);
        for ((wanted, to), from) in wanted.iter_mut().zip(blocks.as_chunks_mut::<16>().0).zip(made.as_chunks::<16>().0)
        {
            if *wanted {
                *to = *from;
                let texels = BlockLevel { width: 4, height: 4, blocks: from.to_vec() }.image();
                *wanted = !is_opaque(&texels);
            }
        }
    }
    assert!(!wanted.contains(&true), "an opaque block that no mode keeps opaque");
    BlockLevel { width: image.width, height: image.height, blocks }
}

fn is_opaque(image: &Image) -> bool {
    image.rgba.as_chunks::<4>().0.iter().all(|t| t[3] == 255)
}

fn decibels(squares: f64, count: usize) -> f64 {
    if squares == 0.0 {
        99.0
    } else {
        10.0 * (255.0 * 255.0 * count as f64 / squares).log10()
    }
}

/// The file's line for stdout.
fn convert(name: &str, from: &str, to: &str) -> Result<String, String> {
    let bytes = std::fs::read(format!("{from}/{name}")).map_err(|e| e.to_string())?;
    let png = ee_base::png::png_to_texture(&[&bytes]).map_err(|e| String::from_utf8_lossy(&e.0).into_owned())?;
    let image = Image::from_png(&png).ok_or("no picture")?;
    let chain = levels(image, TextureLoad { drop_levels: 0, mip_maps: true, opaque: false });
    let opaque = chain.iter().all(is_opaque);
    let texture = BlockTexture { levels: chain.iter().map(compress).collect(), opaque };
    let file = texture.to_dds();
    let read = BlockTexture::from_dds(&file)?;
    if opaque && !read.levels.iter().all(|l| is_opaque(&l.image())) {
        return Err("no longer opaque".into());
    }
    let (before, after) = (&chain[0], read.image());
    let (mut color, mut alpha, mut seen, mut lost) = (0.0, 0.0, 0, 0);
    for (a, b) in before.rgba.as_chunks::<4>().0.iter().zip(after.rgba.as_chunks::<4>().0) {
        let square = |k: usize| f64::from(a[k].abs_diff(b[k])).powi(2);
        alpha += square(3);
        lost += usize::from(a[3] == 255 && b[3] != 255);
        if a[3] != 0 {
            seen += 3;
            color += square(0) + square(1) + square(2);
        }
    }
    let stem = name.strip_suffix(".png").unwrap_or(name);
    std::fs::write(format!("{to}/{stem}.dds"), file).map_err(|e| e.to_string())?;
    let (width, height, texels) = (before.width, before.height, before.rgba.len() / 4);
    let (color, alpha) = (decibels(color, seen), decibels(alpha, texels));
    Ok(format!("{name},{width},{height},{},{color:.2},{alpha:.2},{lost}", u8::from(opaque)))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [list, from, to] = &args[..] else {
        eprintln!("texture_blocks <list> <in-dir> <out-dir>");
        return ExitCode::from(2);
    };
    let names = match std::fs::read_to_string(list) {
        Ok(names) => names,
        Err(e) => {
            eprintln!("{list}: {e}");
            return ExitCode::from(2);
        }
    };
    let names: Vec<&str> = names.lines().filter(|l| !l.is_empty()).collect();
    let (next, failed) = (AtomicUsize::new(0), AtomicBool::new(false));
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get().saturating_sub(2).max(1));
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while let Some(name) = names.get(next.fetch_add(1, Ordering::Relaxed)) {
                    match convert(name, from, to) {
                        Ok(line) => println!("{line}"),
                        Err(problem) => {
                            eprintln!("{name}: {problem}");
                            failed.store(true, Ordering::Relaxed);
                        }
                    }
                }
            });
        }
    });
    ExitCode::from(u8::from(failed.into_inner()))
}
