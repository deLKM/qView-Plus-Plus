use image::{DynamicImage, ImageDecoder, ImageReader, Limits};
use std::{fs, path::Path, sync::Arc};

// Allow modern high-resolution camera images while bounding full-resolution
// RGBA storage to 512 MB. Larger images need a tiled/reduced-resolution path.
pub const MAX_PIXELS: u64 = 128_000_000;
pub const MAX_FILE_BYTES: u64 = 256 * 1024 * 1024;
const MAX_DECODE_BYTES: u64 = 512 * 1024 * 1024;
const _: () = assert!(MAX_PIXELS * 4 <= MAX_DECODE_BYTES);

#[derive(Debug)]
pub struct DecodedImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub file_bytes: u64,
}

pub fn validate_dimensions(width: u32, height: u32, max_side: u32) -> Result<(), String> {
    if width == 0 || height == 0 {
        return Err("Image has zero dimensions".into());
    }
    if width > max_side || height > max_side {
        return Err(format!(
            "Image {width} x {height} exceeds the current renderer's maximum side length ({max_side} pixels)."
        ));
    }
    if u64::from(width) * u64::from(height) > MAX_PIXELS {
        return Err(format!(
            "Image {width} x {height} exceeds the full-resolution viewing limit of {MAX_PIXELS} pixels."
        ));
    }
    Ok(())
}

pub fn decode(path: &Path, max_side: u32) -> Result<Arc<DecodedImage>, String> {
    let metadata = fs::metadata(path).map_err(|e| format!("Cannot read file: {e}"))?;
    if metadata.len() > MAX_FILE_BYTES {
        return Err("Image file exceeds 256 MiB".into());
    }
    let mut reader = ImageReader::open(path)
        .map_err(|e| format!("Cannot open image: {e}"))?
        .with_guessed_format()
        .map_err(|e| format!("Cannot identify image: {e}"))?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(max_side);
    limits.max_image_height = Some(max_side);
    limits.max_alloc = Some(MAX_DECODE_BYTES);
    reader.limits(limits);
    let mut decoder = reader
        .into_decoder()
        .map_err(|e| format!("Unsupported or invalid image: {e}"))?;
    let (width, height) = decoder.dimensions();
    validate_dimensions(width, height, max_side)?;
    let orientation = decoder
        .orientation()
        .map_err(|e| format!("Cannot read orientation: {e}"))?;
    let mut image =
        DynamicImage::from_decoder(decoder).map_err(|e| format!("Cannot decode image: {e}"))?;
    image.apply_orientation(orientation);
    let rgba = image.into_rgba8();
    Ok(Arc::new(DecodedImage {
        width: rgba.width(),
        height: rgba.height(),
        rgba: rgba.into_raw(),
        file_bytes: metadata.len(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn png_round_trip_preserves_pixels_and_unicode_path() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("测试图片.png");
        let pixels = image::RgbaImage::from_pixel(3, 2, image::Rgba([17, 42, 99, 128]));
        pixels.save(&path).unwrap();
        let decoded = decode(&path, 4096).unwrap();
        assert_eq!((decoded.width, decoded.height), (3, 2));
        assert_eq!(&decoded.rgba[..4], &[17, 42, 99, 128]);
    }
    #[test]
    fn content_detection_works_without_extension() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("no-extension");
        image::RgbImage::new(2, 2)
            .save_with_format(&path, image::ImageFormat::Png)
            .unwrap();
        assert!(decode(&path, 4096).is_ok());
    }
    #[test]
    fn jpeg_exif_orientation_rotates_dimensions() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("oriented.jpg");
        image::RgbImage::new(2, 3).save(&path).unwrap();
        let original = fs::read(&path).unwrap();
        // Minimal EXIF IFD: orientation tag 0x0112, SHORT, value 6 (90 degrees CW).
        let exif = b"Exif\0\0II\x2a\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0";
        let mut jpeg = original[..2].to_vec();
        jpeg.extend_from_slice(&[0xff, 0xe1]);
        jpeg.extend_from_slice(&((exif.len() + 2) as u16).to_be_bytes());
        jpeg.extend_from_slice(exif);
        jpeg.extend_from_slice(&original[2..]);
        fs::write(&path, jpeg).unwrap();
        let decoded = decode(&path, 4096).unwrap();
        assert_eq!((decoded.width, decoded.height), (3, 2));
    }
    #[test]
    fn corrupt_files_and_limits_are_reported() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("broken.png");
        fs::write(&path, b"not a PNG").unwrap();
        assert!(decode(&path, 4096).is_err());
        assert!(validate_dimensions(0, 1, 4096).is_err());
        assert!(validate_dimensions(4097, 2, 4096).is_err());
        assert!(validate_dimensions(8000, 8000, 16384).is_ok());
        assert!(validate_dimensions(8000, 4000, 16384).is_ok());
    }

    #[test]
    fn high_resolution_camera_images_fit_within_bounded_limits() {
        // DJI sample reported by the user: just over the former 32 MP limit.
        assert!(validate_dimensions(7680, 4320, 32768).is_ok());
        assert!(validate_dimensions(11648, 8736, 32768).is_ok());
        assert!(validate_dimensions(16000, 8000, 32768).is_ok());
        assert!(validate_dimensions(16001, 8000, 32768).is_err());
        assert!(validate_dimensions(32769, 1, 32768).is_err());
    }
}
