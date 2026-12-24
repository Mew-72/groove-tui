//! Render monochrome cover art with eight independently sampled dots per cell.
use groove_lib::types::Track;
use image::{
    imageops::{self, FilterType},
    GrayImage, RgbImage,
};
use ratatui::prelude::*;
use std::{
    fs::File,
    io::{Cursor, Read},
    path::Path,
    time::Duration,
};
use symphonia::core::{
    formats::FormatOptions,
    io::MediaSourceStream,
    meta::{Limit, MetadataOptions, MetadataRevision, StandardVisualKey},
    probe::Hint,
};

const MAX_BYTES: usize = 8 * 1024 * 1024;
fn decode(bytes: &[u8]) -> Option<RgbImage> {
    if bytes.len() > MAX_BYTES {
        return None;
    }
    let mut reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    reader.limits(limits);
    let img = reader.decode().ok()?;
    let side = img.width().min(img.height()).min(320);
    Some(
        img.resize_to_fill(side, side, FilterType::Lanczos3)
            .into_rgb8(),
    )
}

fn embedded(rev: &MetadataRevision) -> Option<RgbImage> {
    let images = rev.visuals();
    let front = images
        .iter()
        .find(|v| v.usage == Some(StandardVisualKey::FrontCover));
    decode(&front.or_else(|| images.first())?.data)
}

fn local(path: &Path) -> Option<RgbImage> {
    let source = MediaSourceStream::new(Box::new(File::open(path).ok()?), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|s| s.to_str()) {
        hint.with_extension(ext);
    }
    let options = MetadataOptions {
        limit_visual_bytes: Limit::Maximum(MAX_BYTES),
        ..Default::default()
    };
    let mut probe = symphonia::default::get_probe()
        .format(&hint, source, &FormatOptions::default(), &options)
        .ok()?;
    if let Some(mut meta) = probe.metadata.get() {
        if let Some(image) = meta.skip_to_latest().and_then(embedded) {
            return Some(image);
        }
    }
    let mut meta = probe.format.metadata();
    meta.skip_to_latest().and_then(embedded)
}

pub(super) fn load(track: &Track) -> Option<RgbImage> {
    if let Some(path) = track.local_path() {
        return local(Path::new(path));
    }
    let url = reqwest::Url::parse(track.cover_url.as_deref()?).ok()?;
    let host = url.host_str()?;
    if url.scheme() != "https"
        || ![".ytimg.com", ".googleusercontent.com", ".ggpht.com"]
            .iter()
            .any(|suffix| host.ends_with(suffix))
    {
        return None;
    }
    let mut bytes = Vec::new();
    reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(6))
        .build()
        .ok()?
        .get(url)
        .send()
        .ok()?
        .error_for_status()
        .ok()?
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    decode(&bytes)
}

// Stretch the middle 96% of tones. Limit gain so flat artwork stays flat.
fn levels(source: &GrayImage, width: u32, height: u32) -> GrayImage {
    let sampled = imageops::resize(source, width, height, FilterType::Lanczos3);
    let mut histogram = [0usize; 256];
    for &tone in sampled.as_raw() {
        histogram[tone as usize] += 1;
    }
    let tail = sampled.len() / 50;
    let percentile = |n: usize| {
        let mut sum = 0;
        histogram
            .iter()
            .position(|count| {
                sum += count;
                sum > n
            })
            .unwrap_or(255) as f32
    };
    let low = percentile(tail);
    let high = percentile(sampled.len() - 1 - tail);
    let range = (high - low).max(96.);
    let start = ((high + low - range) * 0.5).clamp(0., 255. - range);
    let mut result = imageops::unsharpen(&sampled, 0.8, 5);
    for v in result.as_mut() {
        let tone = ((*v as f32 - start) / range).clamp(0., 1.);
        *v = (tone * 255.).round() as u8;
    }
    result
}

// Each cached byte is a Unicode Braille dot mask. Dither across the entire
// image so quantization error can cross terminal cell boundaries.
fn braille(source: &GrayImage, width: u16, height: u16) -> GrayImage {
    let (w, h) = (u32::from(width), u32::from(height));
    let mut dots = levels(source, w * 2, h * 4);
    imageops::dither(&mut dots, &imageops::BiLevel);
    GrayImage::from_fn(w, h, |x, y| {
        // Unicode numbers the bottom two dots after both three-dot columns.
        let mut mask = 0;
        for (bit, (dx, dy)) in [
            (0, 0),
            (0, 1),
            (0, 2),
            (1, 0),
            (1, 1),
            (1, 2),
            (0, 3),
            (1, 3),
        ]
        .into_iter()
        .enumerate()
        {
            if dots.get_pixel(x * 2 + dx, y * 4 + dy)[0] != 0 {
                mask |= 1 << bit;
            }
        }
        image::Luma([mask])
    })
}

fn glyph(mask: u8) -> char {
    if mask == 0 {
        ' '
    } else {
        char::from_u32(0x2800 + u32::from(mask)).unwrap()
    }
}

#[derive(Default)]
pub(crate) enum Cover {
    #[default]
    Empty,
    Loading,
    Missing,
    Ready {
        source: GrayImage,
        grid: GrayImage,
    },
}

impl Cover {
    pub fn received(image: RgbImage) -> Self {
        Self::Ready {
            source: imageops::grayscale(&image),
            grid: GrayImage::default(),
        }
    }

    pub fn draw(&mut self, f: &mut Frame, area: Rect) {
        if area.is_empty() {
            return;
        }
        if let Self::Ready { source, grid } = self {
            if grid.dimensions() != (area.width.into(), area.height.into()) {
                *grid = braille(source, area.width, area.height);
            }
            let buf = f.buffer_mut();
            for (x, y, p) in grid.enumerate_pixels() {
                buf[(area.x + x as u16, area.y + y as u16)]
                    .set_char(glyph(p[0]))
                    .set_fg(Color::from_u32(0xe0e7ed));
            }
        } else {
            let text = match self {
                Self::Loading => "Loading cover…",
                Self::Empty => "No track",
                _ => "No artwork",
            };
            f.render_widget(
                Line::styled(text, Color::from_u32(0x99a4ae)).centered(),
                Rect::new(area.x, area.y + area.height / 2, area.width, 1),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dot_positions_match_unicode() {
        for (i, expected) in "⠁⠈⠂⠐⠄⠠⡀⢀".chars().enumerate() {
            let mut src = GrayImage::new(2, 4);
            src.as_mut()[i] = 255;
            assert_eq!(glyph(braille(&src, 1, 1)[(0, 0)][0]), expected);
        }
    }

    #[test]
    fn cover_preserves_the_panel_background_at_compact_size() {
        let mut cover = Cover::Ready {
            source: GrayImage::from_fn(84, 84, |x, _| image::Luma([if x < 42 { 0 } else { 255 }])),
            grid: GrayImage::default(),
        };
        let mut terminal = Terminal::new(ratatui::backend::TestBackend::new(42, 21)).unwrap();
        for area in [Rect::new(0, 0, 42, 21), Rect::new(2, 1, 20, 10)] {
            terminal
                .draw(|f| {
                    f.buffer_mut()
                        .set_style(area, Style::default().bg(super::super::BACKGROUND));
                    cover.draw(f, area);
                })
                .unwrap();
            let buf = terminal.backend().buffer();
            assert_eq!(buf[(area.x, area.y)].symbol(), " ");
            assert_eq!(buf[(area.right() - 1, area.y)].symbol(), "⣿");
            assert!(buf
                .content
                .iter()
                .filter(|c| c.symbol() != " ")
                .all(|c| c.bg == super::super::BACKGROUND));
        }
    }

    #[test]
    fn midtones_use_half_the_dots() {
        let src = GrayImage::from_pixel(84, 84, image::Luma([128]));
        let grid = braille(&src, 42, 21);
        let count: u32 = grid.as_raw().iter().map(|b| b.count_ones()).sum();
        assert!((3400..3650).contains(&count));
    }

    #[test]
    fn flat_images_keep_their_tone() {
        for (color, level) in [(0, 0), (128, 128), (255, 255)] {
            let source = GrayImage::from_pixel(10, 10, image::Luma([color]));
            assert!(levels(&source, 48, 24).as_raw().iter().all(|v| *v == level));
        }
    }
}
