use image::{
  DynamicImage, ExtendedColorType, Frame, GenericImageView,
  ImageEncoder, ImageFormat, Rgba, RgbaImage,
  codecs::{gif::GifEncoder, webp::WebPEncoder},
};

use super::*;

fn still(format: ImageFormat) -> Vec<u8> {
  let mut data = Cursor::new(Vec::new());
  DynamicImage::ImageRgb8(image::RgbImage::new(4, 3))
    .write_to(&mut data, format)
    .unwrap();
  data.into_inner()
}

#[test]
fn accepted_formats_require_matching_signatures_and_a_complete_decode()
 {
  let formats = [
    (ImageFormat::Png, "image/png"),
    (ImageFormat::Jpeg, "image/jpeg"),
    (ImageFormat::Gif, "image/gif"),
    (ImageFormat::WebP, "image/webp"),
  ];
  for (format, mime) in formats {
    let bytes = still(format);
    assert_eq!(validate(&bytes, mime).unwrap(), (4, 3));
    for prefix in 0..bytes.len() {
      assert!(
        validate(&bytes[..prefix], mime).is_err(),
        "{format:?} at {prefix}"
      );
    }
    for (other_format, wrong_mime) in formats {
      if format != other_format {
        assert!(validate(&bytes, wrong_mime).is_err());
      }
    }
    assert!(validate(&bytes, "image/svg+xml").is_err());
    assert!(
      validate(&bytes, &format!("{mime}; charset=utf-8"))
        .is_err()
    );
  }
}

#[test]
fn dimension_limits_apply_before_decoding() {
  assert!(pixel_count((16_384, 1)).is_ok());
  assert!(pixel_count((8_000, 5_000)).is_ok());
  for size in
    [(0, 1), (1, 0), (16_385, 1), (1, 16_385), (8_001, 5_000)]
  {
    assert!(pixel_count(size).is_err(), "{size:?}");
  }

  let mut gif = still(ImageFormat::Gif);
  gif[6..8].copy_from_slice(&8_001u16.to_le_bytes());
  gif[8..10].copy_from_slice(&5_000u16.to_le_bytes());
  assert!(
    validate(&gif, "image/gif")
      .unwrap_err()
      .to_string()
      .contains("40000000")
  );
}

fn gif_animation(count: u32) -> Vec<u8> {
  let mut data = Vec::new();
  GifEncoder::new(&mut data)
    .encode_frames((0..count).map(|i| {
      Frame::new(RgbaImage::from_pixel(
        2,
        2,
        Rgba([i as u8, 0, 0, 255]),
      ))
    }))
    .unwrap();
  data
}

#[test]
fn gif_checks_frame_count_and_canvas_work() {
  assert_eq!(
    validate(&gif_animation(2), "image/gif").unwrap(),
    (2, 2)
  );
  assert!(
    validate(&gif_animation(MAX_FRAMES + 1), "image/gif")
      .is_err()
  );

  let mut gif = gif_animation(5);
  gif[6..8].copy_from_slice(&8_000u16.to_le_bytes());
  gif[8..10].copy_from_slice(&5_000u16.to_le_bytes());
  assert!(
    validate(&gif, "image/gif")
      .unwrap_err()
      .to_string()
      .contains("animation exceeds")
  );

  assert!(check_animation((8_000, 5_000), 4).is_ok());
  assert!(check_animation((8_000, 5_000), 5).is_err());
}

// Build a two-frame APNG from the IDAT data of a complete static PNG.
fn apng(corrupt_last: bool, has_poster: bool) -> Vec<u8> {
  fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    let mut crc = u32::MAX;
    for &byte in kind.iter().chain(data) {
      crc ^= u32::from(byte);
      for _ in 0..8 {
        crc = (crc >> 1) ^ (0xedb88320 * (crc & 1));
      }
    }
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    out.extend_from_slice(&(!crc).to_be_bytes());
  }

  let png = still(ImageFormat::Png);
  let mut apng = png[..33].to_vec(); // Signature and IHDR
  chunk(&mut apng, b"acTL", &[0, 0, 0, 2, 0, 0, 0, 0]);
  let mut control = [0; 26];
  control[7] = 4; // Width
  control[11] = 3; // Height
  if !has_poster {
    chunk(&mut apng, b"fcTL", &control);
  }
  let mut rest = &png[33..];
  let mut compressed = Vec::new();
  loop {
    let length = u32::from_be_bytes(
      take(&mut rest, 4).unwrap().try_into().unwrap(),
    );
    let kind = take(&mut rest, 4).unwrap();
    let payload = take(&mut rest, length as usize).unwrap();
    take(&mut rest, 4).unwrap();
    match kind {
      b"IDAT" => {
        compressed.extend_from_slice(payload);
        if !has_poster {
          chunk(&mut apng, b"IDAT", payload);
        }
      }
      b"IEND" => break,
      _ => {}
    }
  }
  if has_poster {
    // A red default PNG image, separate from the black animation frames.
    let mut poster = Cursor::new(Vec::new());
    DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
      4,
      3,
      image::Rgb([255, 0, 0]),
    ))
    .write_to(&mut poster, ImageFormat::Png)
    .unwrap();
    let mut rest = &poster.get_ref()[33..];
    loop {
      let length = u32::from_be_bytes(
        take(&mut rest, 4).unwrap().try_into().unwrap(),
      );
      let kind = take(&mut rest, 4).unwrap();
      let payload = take(&mut rest, length as usize).unwrap();
      take(&mut rest, 4).unwrap();
      match kind {
        b"IDAT" => chunk(&mut apng, b"IDAT", payload),
        b"IEND" => break,
        _ => {}
      }
    }
    chunk(&mut apng, b"fcTL", &control);
    let mut first = vec![0, 0, 0, 1];
    first.extend_from_slice(&compressed);
    chunk(&mut apng, b"fdAT", &first);
  }
  control[3] = if has_poster { 2 } else { 1 };
  chunk(&mut apng, b"fcTL", &control);
  let mut second = vec![0, 0, 0, control[3] + 1];
  if corrupt_last {
    compressed[0] = 0;
  }
  second.extend_from_slice(&compressed);
  chunk(&mut apng, b"fdAT", &second);
  chunk(&mut apng, b"IEND", &[]);
  apng
}

#[test]
fn apng_decodes_later_frames() {
  assert_eq!(
    validate(&apng(false, false), "image/png").unwrap(),
    (4, 3)
  );
  assert!(validate(&apng(true, false), "image/png").is_err());
  let vision =
    crate::vision::convert(&apng(false, false), "image/png")
      .unwrap();
  assert_eq!(vision.mime_type, "image/jpeg");
  assert_eq!(
    image::load_from_memory(&vision.bytes)
      .unwrap()
      .dimensions(),
    (4, 3)
  );
}

#[test]
fn apng_vision_uses_animation_frame_instead_of_poster() {
  let bytes = apng(false, true);
  assert_eq!(validate(&bytes, "image/png").unwrap(), (4, 3));
  let result =
    crate::vision::convert(&bytes, "image/png").unwrap();
  let decoded = image::load_from_memory(&result.bytes).unwrap();
  assert_eq!(decoded.dimensions(), (4, 3));
  assert!(decoded.get_pixel(0, 0).0[0] < 10);
}

fn webp_animation(corrupt_last: bool) -> Vec<u8> {
  fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], payload: &[u8]) {
    out.extend_from_slice(kind);
    out
      .extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out.extend_from_slice(payload);
    if !payload.len().is_multiple_of(2) {
      out.push(0);
    }
  }

  let mut static_webp = Vec::new();
  WebPEncoder::new_lossless(&mut static_webp)
    .write_image(&[0; 16], 2, 2, ExtendedColorType::Rgba8)
    .unwrap();
  let mut data = b"RIFF\0\0\0\0WEBP".to_vec();
  chunk(&mut data, b"VP8X", &[0x12, 0, 0, 0, 1, 0, 0, 1, 0, 0]);
  chunk(&mut data, b"ANIM", &[0; 6]);
  let mut frame = vec![0; 16];
  frame[6] = 1; // Width minus one
  frame[9] = 1; // Height minus one
  frame[12] = 10; // Duration in milliseconds
  frame.extend_from_slice(&static_webp[12..]);
  chunk(&mut data, b"ANMF", &frame);
  if corrupt_last {
    frame[24] = 0; // Invalid VP8L bitstream signature in the second frame
  } else {
    let mut opaque = Vec::new();
    WebPEncoder::new_lossless(&mut opaque)
      .write_image(&[255; 16], 2, 2, ExtendedColorType::Rgba8)
      .unwrap();
    frame.truncate(16);
    frame.extend_from_slice(&opaque[12..]);
  }
  chunk(&mut data, b"ANMF", &frame);
  let size = (data.len() as u32 - 8).to_le_bytes();
  data[4..8].copy_from_slice(&size);
  data
}

#[test]
fn webp_decodes_later_frames_and_validates_the_riff_size() {
  assert_eq!(
    validate(&webp_animation(false), "image/webp").unwrap(),
    (2, 2)
  );
  assert!(
    validate(&webp_animation(true), "image/webp").is_err()
  );
  assert!(
    validate(b"RIFF\x01\0\0\0WEBP", "image/webp").is_err()
  );
  let vision = crate::vision::convert(
    &webp_animation(false),
    "image/webp",
  )
  .unwrap();
  assert_eq!(vision.mime_type, "image/png");
  let image = image::load_from_memory(&vision.bytes)
    .unwrap()
    .to_rgba8();
  assert_eq!(image.dimensions(), (2, 2));
  assert_eq!(image.get_pixel(0, 0).0[3], 0);
}
