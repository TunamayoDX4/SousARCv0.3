use std::io::Cursor;

use anyhow::{Context, Result, bail, ensure};
use image::{
  AnimationDecoder, DynamicImage, Frames, ImageDecoder, Limits,
  codecs::{
    gif::GifDecoder, jpeg::JpegDecoder, png::PngDecoder,
    webp::WebPDecoder,
  },
  metadata::Orientation,
};

const MAX_EDGE: u32 = 16_384;
const MAX_PIXELS: u64 = 40_000_000;
const MAX_FRAMES: u32 = 512;
const MAX_ANIMATION_PIXELS: u64 = 160_000_000;

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub(super) struct LimitExceeded(String);

/// Validates the original image and returns the encoded canvas size.
pub fn validate(
  bytes: &[u8],
  media_type: &str,
) -> Result<(u32, u32)> {
  Ok(decode(bytes, media_type, false)?.0)
}

/// Share container and allocation checks with upload validation, but decode
/// only the first displayed frame and apply orientation for a vision read.
pub(super) fn first_frame(
  bytes: &[u8],
  media_type: &str,
) -> Result<DynamicImage> {
  decode(bytes, media_type, true)?
    .1
    .context("missing first frame")
}

fn decode(
  bytes: &[u8],
  media_type: &str,
  first_frame: bool,
) -> Result<((u32, u32), Option<DynamicImage>)> {
  let input = Cursor::new(bytes);
  match media_type {
    "image/jpeg" => {
      ensure!(
        bytes.starts_with(b"\xff\xd8\xff"),
        "invalid JPEG signature"
      );
      check_jpeg_end(&bytes[2..])?;
      decode_still(JpegDecoder::new(input)?, first_frame)
    }
    "image/png" => {
      ensure!(
        bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
        "invalid PNG signature"
      );
      let (frames, has_poster) = png_frames(&bytes[8..])?;
      // The PNG reader also allocates for ancillary chunks during construction.
      let mut header_limits = limits();
      header_limits.max_alloc = Some(32 * 1024 * 1024);
      let mut decoder =
        PngDecoder::with_limits(input, header_limits)?;
      if frames == 0 {
        return decode_still(decoder, first_frame);
      }
      let dimensions = decoder.dimensions();
      check_animation(
        dimensions,
        frames + u32::from(has_poster),
      )?;
      ensure!(
        decoder.is_apng()?,
        "invalid PNG animation control"
      );
      decoder.set_limits(limits())?;
      let orientation = if first_frame {
        decoder.orientation()?
      } else {
        Orientation::NoTransforms
      };
      let image = decode_frames(
        decoder.apng()?.into_frames(),
        frames,
        first_frame,
        orientation,
      )?;
      Ok((dimensions, image))
    }
    "image/gif" => {
      ensure!(
        bytes.starts_with(b"GIF87a")
          || bytes.starts_with(b"GIF89a"),
        "invalid GIF signature"
      );
      let mut decoder = GifDecoder::new(input)?;
      let dimensions = decoder.dimensions();
      let frames = gif_frames(&bytes[6..], dimensions)?;
      decoder.set_limits(limits())?;
      let image = decode_frames(
        decoder.into_frames(),
        frames,
        first_frame,
        Orientation::NoTransforms,
      )?;
      Ok((dimensions, image))
    }
    "image/webp" => {
      ensure!(
        bytes.starts_with(b"RIFF")
          && bytes.get(8..12) == Some(b"WEBP"),
        "invalid WebP signature"
      );
      let size =
        u32::from_le_bytes(bytes[4..8].try_into()?) as usize;
      let riff = bytes
        .get(8..)
        .and_then(|bytes| bytes.get(..size))
        .context("truncated WebP container")?;
      let chunks =
        riff.get(4..).context("invalid WebP container size")?;
      let (frames, extended_size) = webp_frames(chunks)?;
      let mut decoder =
        WebPDecoder::new(Cursor::new(&bytes[..8 + size]))?;
      if frames == 0 {
        ensure!(
          !decoder.has_animation(),
          "WebP animation has no frames"
        );
        return decode_still(decoder, first_frame);
      }
      let dimensions = decoder.dimensions();
      ensure!(
        decoder.has_animation()
          && extended_size == Some(dimensions),
        "invalid WebP animation control"
      );
      check_animation(dimensions, frames)?;
      let orientation = if first_frame {
        decoder.orientation()?
      } else {
        Orientation::NoTransforms
      };
      let image = decode_frames(
        decoder.into_frames(),
        frames,
        first_frame,
        orientation,
      )?;
      Ok((dimensions, image))
    }
    _ => bail!("unsupported image media type"),
  }
}

fn limits() -> Limits {
  let mut limits = Limits::default();
  limits.max_image_width = Some(MAX_EDGE);
  limits.max_image_height = Some(MAX_EDGE);
  limits
}

fn pixel_count((width, height): (u32, u32)) -> Result<u64> {
  ensure!(
    width != 0 && height != 0,
    "image dimensions must be nonzero"
  );
  ensure!(
    width <= MAX_EDGE && height <= MAX_EDGE,
    LimitExceeded(format!(
      "image dimensions must be within 1..={MAX_EDGE}"
    ))
  );
  let pixels = u64::from(width) * u64::from(height);
  ensure!(
    pixels <= MAX_PIXELS,
    LimitExceeded(format!("image exceeds {MAX_PIXELS} pixels"))
  );
  Ok(pixels)
}

fn check_animation(
  dimensions: (u32, u32),
  frames: u32,
) -> Result<()> {
  let pixels = pixel_count(dimensions)?;
  // Even partial frames produce a composited frame the size of the canvas.
  ensure!(
    frames <= MAX_FRAMES
      && pixels * u64::from(frames) <= MAX_ANIMATION_PIXELS,
    LimitExceeded(
      "image animation exceeds the frame or pixel limit".into()
    )
  );
  Ok(())
}

fn decode_still(
  mut decoder: impl ImageDecoder,
  first_frame: bool,
) -> Result<((u32, u32), Option<DynamicImage>)> {
  let dimensions = decoder.dimensions();
  pixel_count(dimensions)?;
  let mut limits = limits();
  limits.reserve(decoder.total_bytes())?;
  decoder.set_limits(limits)?;
  if first_frame {
    let orientation = decoder.orientation()?;
    let mut image = DynamicImage::from_decoder(decoder)?;
    image.apply_orientation(orientation);
    return Ok((dimensions, Some(image)));
  }
  let mut pixels =
    vec![0; usize::try_from(decoder.total_bytes())?];
  decoder.read_image(&mut pixels)?;
  Ok((dimensions, None))
}

fn decode_frames(
  mut frames: Frames<'_>,
  expected: u32,
  first_frame: bool,
  orientation: Orientation,
) -> Result<Option<DynamicImage>> {
  ensure!(expected > 0, "image contains no frames");
  if first_frame {
    let frame =
      frames.next().context("missing first frame")??;
    let mut image =
      DynamicImage::ImageRgba8(frame.into_buffer());
    image.apply_orientation(orientation);
    return Ok(Some(image));
  }
  let mut count = 0;
  for frame in frames {
    frame?;
    count += 1;
    ensure!(
      count <= expected,
      "unexpected image animation frame"
    );
  }
  ensure!(
    count == expected,
    "image animation has missing frames"
  );
  Ok(None)
}

// Some decoders stop after the last pixel or tolerate a missing end marker.
// Check container framing without copying compressed data or decoding pixels.
fn check_jpeg_end(mut data: &[u8]) -> Result<()> {
  let mut in_scan = false;
  loop {
    if in_scan {
      let next = data
        .iter()
        .position(|&byte| byte == 0xff)
        .context("truncated JPEG scan")?;
      data = &data[next..];
    }
    ensure!(data.first() == Some(&0xff), "missing JPEG marker");
    let marker = data
      .iter()
      .position(|&byte| byte != 0xff)
      .context("truncated JPEG marker")?;
    let code = data[marker];
    data = &data[marker + 1..];
    match code {
      0xd9 => return Ok(()),
      0x00 | 0xd0..=0xd7 if in_scan => continue,
      0x01 => continue,
      _ => {}
    }
    let length =
      data.get(..2).context("truncated JPEG segment length")?;
    let length =
      usize::from(u16::from_be_bytes(length.try_into()?));
    ensure!(length >= 2, "invalid JPEG segment length");
    take(&mut data, length)?;
    in_scan = code == 0xda || (in_scan && code == 0xdc);
  }
}

fn png_frames(mut data: &[u8]) -> Result<(u32, bool)> {
  let mut declared = None;
  let mut frame_controls = 0;
  let mut has_poster = false;
  let mut image_data = false;
  loop {
    let length =
      u32::from_be_bytes(take(&mut data, 4)?.try_into()?)
        as usize;
    let kind = take(&mut data, 4)?;
    let payload = take(&mut data, length)?;
    let crc = take(&mut data, 4)?;
    match kind {
      b"acTL" => {
        ensure!(
          declared.is_none() && !image_data && length == 8,
          "invalid PNG animation control"
        );
        let frames =
          u32::from_be_bytes(payload[..4].try_into()?);
        ensure!(
          frames > 0,
          "invalid PNG animation frame count"
        );
        ensure!(
          frames <= MAX_FRAMES,
          LimitExceeded(
            "image animation exceeds the frame limit".into()
          )
        );
        declared = Some(frames);
      }
      b"fcTL" => {
        frame_controls += 1;
        ensure!(
          frame_controls <= declared.unwrap_or(0),
          "unexpected PNG animation frame"
        );
      }
      b"fdAT" => ensure!(
        frame_controls > 0,
        "unexpected PNG animation data"
      ),
      b"IDAT" if !image_data => {
        image_data = true;
        has_poster = declared.is_some() && frame_controls == 0;
      }
      b"IEND" => {
        ensure!(
          length == 0 && crc == b"\xae\x42\x60\x82",
          "invalid PNG end chunk"
        );
        ensure!(
          frame_controls == declared.unwrap_or(0),
          "PNG animation has missing frames"
        );
        return Ok((frame_controls, has_poster));
      }
      _ => {}
    }
  }
}

fn gif_frames(
  mut data: &[u8],
  dimensions: (u32, u32),
) -> Result<u32> {
  pixel_count(dimensions)?;
  let screen = take(&mut data, 7)?;
  skip_gif_palette(&mut data, screen[4])?;
  let mut frames = 0;
  loop {
    match take(&mut data, 1)?[0] {
      0x3b => return Ok(frames),
      0x21 => {
        take(&mut data, 1)?;
      }
      0x2c => {
        frames += 1;
        check_animation(dimensions, frames)?;
        let descriptor = take(&mut data, 9)?;
        let [left, top, width, height] =
          std::array::from_fn(|i| {
            u32::from(u16::from_le_bytes([
              descriptor[i * 2],
              descriptor[i * 2 + 1],
            ]))
          });
        ensure!(
          width > 0
            && height > 0
            && left + width <= dimensions.0
            && top + height <= dimensions.1,
          "GIF frame exceeds the canvas"
        );
        skip_gif_palette(&mut data, descriptor[8])?;
        take(&mut data, 1)?; // LZW minimum code size
      }
      _ => bail!("invalid GIF block"),
    }
    loop {
      let length = usize::from(take(&mut data, 1)?[0]);
      if length == 0 {
        break;
      }
      take(&mut data, length)?;
    }
  }
}

fn skip_gif_palette(data: &mut &[u8], flags: u8) -> Result<()> {
  if flags & 0x80 != 0 {
    take(data, 3 * (2 << (flags & 7)))?;
  }
  Ok(())
}

fn webp_frames(
  mut data: &[u8],
) -> Result<(u32, Option<(u32, u32)>)> {
  let mut canvas = None;
  let mut frames = 0;
  while !data.is_empty() {
    let (kind, payload) = webp_chunk(&mut data)?;
    match kind {
      b"VP8X" => {
        ensure!(
          payload.len() == 10 && canvas.is_none(),
          "invalid WebP extended header"
        );
        let dimensions = (
          webp_u24(&payload[4..]) + 1,
          webp_u24(&payload[7..]) + 1,
        );
        pixel_count(dimensions)?;
        canvas = Some(dimensions);
      }
      b"VP8 " => check_webp_lossy_size(payload, canvas)?,
      b"ANMF" => {
        let (width, height) =
          canvas.context("missing WebP animation canvas")?;
        frames += 1;
        check_animation((width, height), frames)?;
        let mut frame = payload;
        let header = take(&mut frame, 16)?;
        let frame_size = (
          webp_u24(&header[6..]) + 1,
          webp_u24(&header[9..]) + 1,
        );
        ensure!(
          webp_u24(header) * 2 + frame_size.0 <= width
            && webp_u24(&header[3..]) * 2 + frame_size.1
              <= height,
          "WebP frame exceeds the canvas"
        );
        let (kind, bitstream) = webp_chunk(&mut frame)?;
        match kind {
          b"ALPH" => {
            let (kind, bitstream) = webp_chunk(&mut frame)?;
            ensure!(
              kind == b"VP8 ",
              "missing WebP lossy frame after alpha chunk"
            );
            check_webp_lossy_size(bitstream, Some(frame_size))?;
          }
          b"VP8 " => {
            check_webp_lossy_size(bitstream, Some(frame_size))?
          }
          b"VP8L" => {}
          _ => bail!("missing WebP frame bitstream"),
        }
        while !frame.is_empty() {
          webp_chunk(&mut frame)?;
        }
      }
      _ => {}
    }
  }
  Ok((frames, canvas))
}

fn check_webp_lossy_size(
  payload: &[u8],
  expected: Option<(u32, u32)>,
) -> Result<()> {
  let header = payload
    .get(..10)
    .context("truncated WebP lossy header")?;
  let width = u32::from(
    u16::from_le_bytes([header[6], header[7]]) & 0x3fff,
  );
  let height = u32::from(
    u16::from_le_bytes([header[8], header[9]]) & 0x3fff,
  );
  pixel_count((width, height))?;
  ensure!(
    expected.is_none_or(|expected| expected == (width, height)),
    "inconsistent WebP frame dimensions"
  );
  Ok(())
}

fn webp_chunk<'a>(
  data: &mut &'a [u8],
) -> Result<(&'a [u8], &'a [u8])> {
  let kind = take(data, 4)?;
  let length =
    u32::from_le_bytes(take(data, 4)?.try_into()?) as usize;
  let payload = take(data, length)?;
  take(data, length % 2)?; // RIFF chunks are padded to an even length.
  Ok((kind, payload))
}

fn webp_u24(bytes: &[u8]) -> u32 {
  u32::from_le_bytes([bytes[0], bytes[1], bytes[2], 0])
}

fn take<'a>(
  data: &mut &'a [u8],
  length: usize,
) -> Result<&'a [u8]> {
  let (head, tail) = data
    .split_at_checked(length)
    .context("truncated image container")?;
  *data = tail;
  Ok(head)
}

#[cfg(test)]
mod tests;
