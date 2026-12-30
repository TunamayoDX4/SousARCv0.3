use super::{ImageData, ImageReadError, validate};
use axum::body::Bytes;
use image::{
  DynamicImage, ExtendedColorType, GenericImageView,
  ImageEncoder,
  codecs::{jpeg::JpegEncoder, png::PngEncoder},
  imageops::FilterType,
};
use sousarc_model::external::images::VISION_MAX_BYTES;

const LONG_EDGES: [u32; 7] =
  [1536, 1280, 1024, 768, 512, 384, 256];
const JPEG_QUALITY: u8 = 85;

/// Runs on the blocking pool, with the service's memory permit held.
pub(super) fn convert(
  bytes: &[u8],
  media_type: &str,
) -> Result<ImageData, ImageReadError> {
  let image = validate::first_frame(bytes, media_type)
    .map_err(|error| {
      if error.is::<validate::LimitExceeded>()
        || matches!(
          error.downcast_ref::<image::ImageError>(),
          Some(image::ImageError::Limits(_))
        )
      {
        ImageReadError::TooLarge
      } else {
        ImageReadError::Conversion
      }
    })?;
  let transparent = match &image {
    DynamicImage::ImageRgba16(pixels) => {
      pixels.pixels().any(|p| p.0[3] != u16::MAX)
    }
    DynamicImage::ImageLumaA16(pixels) => {
      pixels.pixels().any(|p| p.0[1] != u16::MAX)
    }
    _ => {
      image.has_alpha()
        && image.pixels().any(|(_, _, p)| p.0[3] != u8::MAX)
    }
  };
  let mut previous = None;
  for edge in LONG_EDGES {
    let size = dimensions(image.width(), image.height(), edge);
    if previous == Some(size) {
      continue;
    }
    previous = Some(size);
    let resized;
    let candidate = if size == image.dimensions() {
      &image
    } else {
      resized = image.resize_exact(
        size.0,
        size.1,
        FilterType::Lanczos3,
      );
      &resized
    };
    let result = encode(candidate, transparent)
      .map_err(|_| ImageReadError::Conversion)?;
    if result.bytes.len() <= VISION_MAX_BYTES {
      return Ok(result);
    }
  }
  Err(ImageReadError::TooLarge)
}

fn dimensions(
  width: u32,
  height: u32,
  edge: u32,
) -> (u32, u32) {
  let long = width.max(height);
  if long <= edge {
    return (width, height);
  }
  let scale = |n| {
    ((u64::from(n) * u64::from(edge) + u64::from(long) / 2)
      / u64::from(long))
    .max(1) as u32
  };
  (scale(width), scale(height))
}

fn encode(
  image: &DynamicImage,
  transparent: bool,
) -> image::ImageResult<ImageData> {
  let mut bytes = Vec::new();
  let mime_type = if transparent {
    let rgba = image.to_rgba8();
    PngEncoder::new(&mut bytes).write_image(
      rgba.as_raw(),
      rgba.width(),
      rgba.height(),
      ExtendedColorType::Rgba8,
    )?;
    "image/png"
  } else {
    let rgb = image.to_rgb8();
    JpegEncoder::new_with_quality(&mut bytes, JPEG_QUALITY)
      .write_image(
        rgb.as_raw(),
        rgb.width(),
        rgb.height(),
        ExtendedColorType::Rgb8,
      )?;
    "image/jpeg"
  };
  Ok(ImageData {
    mime_type: mime_type.into(),
    bytes: Bytes::from(bytes),
  })
}

#[cfg(test)]
mod tests {
  use super::*;
  use image::{
    Frame, ImageFormat, Rgba, RgbaImage,
    codecs::gif::GifEncoder,
  };
  use sousarc_test_assertions::assert_eq_redacted as assert_eq;
  use std::io::Cursor;

  fn png(image: &DynamicImage) -> Vec<u8> {
    let mut bytes = Cursor::new(Vec::new());
    image.write_to(&mut bytes, ImageFormat::Png).unwrap();
    bytes.into_inner()
  }

  #[test]
  fn dimensions_and_transparency() {
    for (size, expected) in [
      ((1536, 1), (1536, 1)),
      ((1, 16384), (1, 1536)),
      ((768, 3072), (384, 1536)),
      ((13, 11), (13, 11)),
    ] {
      let image =
        DynamicImage::ImageRgba8(RgbaImage::from_pixel(
          size.0,
          size.1,
          Rgba([12, 34, 56, 128]),
        ));
      let result = convert(&png(&image), "image/png").unwrap();
      assert_eq!(result.mime_type, "image/png");
      let decoded =
        image::load_from_memory(&result.bytes).unwrap();
      assert_eq!(decoded.dimensions(), expected);
      assert_eq!(decoded.get_pixel(0, 0).0[3], 128);
    }
    let opaque = DynamicImage::ImageRgba8(
      RgbaImage::from_pixel(20, 10, Rgba([255, 0, 0, 255])),
    );
    let result = convert(&png(&opaque), "image/png").unwrap();
    assert_eq!(result.mime_type, "image/jpeg");
    assert_eq!(
      image::load_from_memory(&result.bytes)
        .unwrap()
        .dimensions(),
      (20, 10)
    );
  }

  #[test]
  fn noisy_rgba_is_reduced_to_fit_the_byte_limit() {
    let mut seed = 0x12345678u32;
    let image = DynamicImage::ImageRgba8(RgbaImage::from_fn(
      1536,
      1536,
      |_, _| {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        Rgba(seed.to_le_bytes())
      },
    ));
    let result = convert(&png(&image), "image/png").unwrap();
    assert_eq!(result.mime_type, "image/png");
    assert!(result.bytes.len() <= VISION_MAX_BYTES);
    let decoded =
      image::load_from_memory(&result.bytes).unwrap();
    assert!(decoded.width() < 1536);
    assert_eq!(decoded.width(), decoded.height());
    assert!(decoded.pixels().any(|(_, _, p)| p.0[3] != 255));
  }

  #[test]
  fn orientation_is_applied_before_resize() {
    // Little-endian TIFF IFD0 with EXIF orientation 6 (rotate right).
    let exif = b"II\x2a\x00\x08\x00\x00\x00\x01\x00\x12\x01\x03\x00\x01\x00\x00\x00\x06\x00\x00\x00\x00\x00\x00\x00";
    let mut bytes = Vec::new();
    let mut encoder = JpegEncoder::new(&mut bytes);
    encoder.set_exif_metadata(exif.to_vec()).unwrap();
    encoder
      .write_image(
        &[0; 30 * 20 * 3],
        30,
        20,
        ExtendedColorType::Rgb8,
      )
      .unwrap();
    let result = convert(&bytes, "image/jpeg").unwrap();
    assert_eq!(
      image::load_from_memory(&result.bytes)
        .unwrap()
        .dimensions(),
      (20, 30)
    );
  }

  #[test]
  fn gif_uses_the_first_frame() {
    let mut bytes = Vec::new();
    GifEncoder::new(&mut bytes)
      .encode_frames([
        Frame::new(RgbaImage::from_pixel(
          8,
          6,
          Rgba([255, 0, 0, 255]),
        )),
        Frame::new(RgbaImage::from_pixel(
          8,
          6,
          Rgba([0, 0, 255, 255]),
        )),
      ])
      .unwrap();
    let result = convert(&bytes, "image/gif").unwrap();
    assert_eq!(result.mime_type, "image/jpeg");
    let decoded =
      image::load_from_memory(&result.bytes).unwrap();
    assert_eq!(decoded.dimensions(), (8, 6));
    let [r, _, b, _] = decoded.get_pixel(0, 0).0;
    assert!(r > 230 && b < 25);
  }

  #[test]
  fn oversized_canvas_and_invalid_format_are_distinct() {
    let mut gif = Vec::new();
    GifEncoder::new(&mut gif)
      .encode_frames([Frame::new(RgbaImage::new(2, 2))])
      .unwrap();
    gif[6..8].copy_from_slice(&16385u16.to_le_bytes());
    assert!(matches!(
      convert(&gif, "image/gif"),
      Err(ImageReadError::TooLarge)
    ));
    assert!(matches!(
      convert(&gif, "image/png"),
      Err(ImageReadError::Conversion)
    ));
  }
}
