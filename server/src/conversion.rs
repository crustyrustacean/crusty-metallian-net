// src/conversion.rs

use anyhow::{Context, bail};
use image::{DynamicImage, ImageBuffer, Rgba, RgbaImage};
use std::io::Cursor;

pub fn pixels_to_imagebuffer(
    width: u32,
    height: u32,
    buffer: Vec<u8>,
) -> Option<ImageBuffer<Rgba<u8>, Vec<u8>>> {
    ImageBuffer::from_raw(width, height, buffer)
}

pub fn convert_to_jpg(image: RgbaImage) -> Result<Vec<u8>, anyhow::Error> {
    let mut jpeg_bytes = Vec::new();
    let rgb = DynamicImage::from(image).into_rgb8();
    rgb.write_to(&mut Cursor::new(&mut jpeg_bytes), image::ImageFormat::Jpeg)
        .context("Unable to convert to jpg")?;

    Ok(jpeg_bytes)
}

/// Normalize an uploaded photo to verified JPEG bytes.
///
/// Valid JPEGs are verified by decoding and returned as-is to avoid lossy
/// re-encoding and preserve EXIF orientation. Any other format is rejected
/// with an error: HEIC and other camera-native formats are converted to
/// JPEG off-server (the upload workflow's ImageMagick step), keeping the
/// binary free of HEVC decoding code and its AGPL licensing terms.
pub fn normalize_to_jpeg(image_bytes: &[u8]) -> Result<Vec<u8>, anyhow::Error> {
    if !matches!(
        image::guess_format(image_bytes),
        Ok(image::ImageFormat::Jpeg)
    ) {
        bail!("Unsupported image format (expected JPEG)");
    }

    image::load_from_memory_with_format(image_bytes, image::ImageFormat::Jpeg)
        .context("Failed to decode the JPEG image")?;

    Ok(image_bytes.to_vec())
}

#[cfg(test)]
mod tests {

    use super::*;

    #[test]
    fn convert_to_image_buffer_returns_an_rgba_image() {
        // Arrange
        let width = 2;
        let height = 2;
        let fake_buffer = vec![0u8; (width * height * 4) as usize];

        // Act
        let output = pixels_to_imagebuffer(width, height, fake_buffer).unwrap();

        // Assert
        assert_eq!(output.width(), width);
        assert_eq!(output.height(), height);
    }

    #[test]
    fn convert_to_jpg_returns_a_jpg_image() {
        // Arrange
        let img: RgbaImage = ImageBuffer::from_raw(2, 2, vec![0u8; 16]).unwrap();

        // Act
        let output = convert_to_jpg(img).unwrap();

        // Assert
        assert!(!output.is_empty());
        assert_eq!(output[0], 0xFF);
        assert_eq!(output[1], 0xD8);
    }

    #[test]
    fn normalize_to_jpeg_passes_through_valid_jpeg_unchanged() {
        let img: RgbaImage = ImageBuffer::from_raw(2, 2, vec![128u8; 16]).unwrap();
        let original_jpeg = convert_to_jpg(img).unwrap();

        let output = normalize_to_jpeg(&original_jpeg).unwrap();

        assert_eq!(output, original_jpeg);
    }

    #[test]
    fn normalize_to_jpeg_passes_through_exif_fixture_unchanged() {
        // Arrange — real iPhone EXIF carried over from the original HEIC shot.
        let jpeg_bytes = include_bytes!("../tests/fixtures/IMG_2215.jpg");

        // Act
        let output = normalize_to_jpeg(jpeg_bytes).unwrap();

        // Assert — verified JPEGs pass through byte-for-byte, EXIF intact.
        assert_eq!(output, jpeg_bytes.to_vec());
    }

    #[test]
    fn normalize_to_jpeg_rejects_non_jpeg_formats() {
        // Arrange — a valid 1x1 PNG, encoded in-process.
        let mut png_bytes = Vec::new();
        DynamicImage::new_rgba8(1, 1)
            .write_to(&mut Cursor::new(&mut png_bytes), image::ImageFormat::Png)
            .unwrap();

        // Act
        let result = normalize_to_jpeg(&png_bytes);

        // Assert — anything that is not a JPEG is rejected.
        assert!(result.is_err());
    }

    #[test]
    fn normalize_to_jpeg_rejects_corrupted_jpeg() {
        let truncated_jpeg = &[0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, 0x00];

        let result = normalize_to_jpeg(truncated_jpeg);

        assert!(result.is_err());
    }

    #[test]
    fn normalize_to_jpeg_rejects_garbage_bytes() {
        let result = normalize_to_jpeg(b"definitely not an image");

        assert!(result.is_err());
    }
}
