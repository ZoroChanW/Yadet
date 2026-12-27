//! Photos are stored as small square JPEGs and drawn as circles.
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use image::{DynamicImage, ImageDecoder, ImageReader};
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};

const SIZE: u32 = 256;

#[cfg(windows)]
pub fn pick() -> Result<Option<String>, String> {
    let file = rfd::FileDialog::new().add_filter("عکس", &["jpg", "jpeg", "png", "webp"]).pick_file();
    file.map(|path| import(&path)).transpose()
}

/// Development builds elsewhere take the path from an environment variable.
#[cfg(not(windows))]
pub fn pick() -> Result<Option<String>, String> {
    std::env::var_os("YADET_PHOTO").map(|p| import(p.as_ref())).transpose()
}

fn import(path: &std::path::Path) -> Result<String, String> {
    let fail = |_| "این عکس باز نشد".to_string();
    let reader = ImageReader::open(path)
        .and_then(|r| r.with_guessed_format())
        .map_err(|_| "این عکس باز نشد".to_string())?;
    let mut decoder = reader.into_decoder().map_err(fail)?;
    // Phone photos are often stored sideways, with the rotation in EXIF.
    let orientation = decoder.orientation().map_err(fail)?;
    let mut img = DynamicImage::from_decoder(decoder).map_err(fail)?;
    img.apply_orientation(orientation);
    let square = img.resize_to_fill(SIZE, SIZE, image::imageops::FilterType::Triangle).to_rgb8();
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 82)
        .encode_image(&square)
        .map_err(fail)?;
    Ok(STANDARD.encode(jpeg))
}

pub fn decode(encoded: &str) -> Option<Image> {
    if encoded.is_empty() {
        return None;
    }
    let bytes = STANDARD.decode(encoded).ok()?;
    // Synced data is untrusted: refuse absurd dimensions.
    let mut reader = ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(2048);
    limits.max_image_height = Some(2048);
    reader.limits(limits);
    let mut img = reader.decode().ok()?.resize_to_fill(SIZE, SIZE, image::imageops::FilterType::Triangle).to_rgba8();
    let r = SIZE as f32 / 2.0;
    for (x, y, px) in img.enumerate_pixels_mut() {
        let d = ((x as f32 + 0.5 - r).powi(2) + (y as f32 + 0.5 - r).powi(2)).sqrt();
        px.0[3] = ((r - d).clamp(0.0, 1.0) * 255.0) as u8;
    }
    let buffer = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(img.as_raw(), SIZE, SIZE);
    Some(Image::from_rgba8(buffer))
}
