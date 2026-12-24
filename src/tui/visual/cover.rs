//! Convert cover images to the character and gray ramp used in Mew-72/mewfetch.svg.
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
const RAMP: &[(char, u32)] = &[
    (' ', 0x1b2027),
    ('.', 0x373e47),
    (':', 0x505962),
    (';', 0x626b75),
    ('!', 0x737d87),
    ('+', 0x85909c),
    ('i', 0x99a4ae),
    ('x', 0xafb8c0),
    ('%', 0xced6dd),
    ('#', 0xe0e7ed),
    ('@', 0xffffff),
];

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
fn levels(source: &GrayImage, width: u16, height: u16) -> GrayImage {
    let sampled = imageops::resize(source, width.into(), height.into(), FilterType::Lanczos3);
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

fn glyph(tone: u8) -> (char, u32) {
    RAMP[(tone as usize * (RAMP.len() - 1) + 127) / 255]
}

// Carry the continuous image through the gaps between glyphs. Keep enough
// contrast for the ASCII strokes to remain visible even in the highlights.
fn shade(tone: u8) -> Color {
    let lift = (u16::from(tone) * 155 / 255) as u8;
    Color::Rgb(27 + lift, 32 + lift, 39 + lift)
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
                *grid = levels(source, area.width, area.height);
            }
            let buf = f.buffer_mut();
            for (x, y, p) in grid.enumerate_pixels() {
                let (ch, rgb) = glyph(p[0]);
                buf[(area.x + x as u16, area.y + y as u16)]
                    .set_char(ch)
                    .set_fg(Color::from_u32(rgb))
                    .set_bg(shade(p[0]));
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
    fn gray_steps_match_the_reference_ramp() {
        let source = GrayImage::from_fn(11, 1, |x, _| image::Luma([(x * 255 / 10) as u8]));
        let grid = levels(&source, 11, 1);
        let text: String = grid.as_raw().iter().map(|i| glyph(*i).0).collect();
        assert_eq!(text, " .:;!+ix%#@");
    }
    #[test]
    fn shading_preserves_detail_between_identical_glyphs() {
        let mut cover = Cover::Ready {
            source: GrayImage::default(),
            grid: GrayImage::from_raw(4, 1, vec![0, 120, 135, 255]).unwrap(),
        };
        let mut terminal = Terminal::new(ratatui::backend::TestBackend::new(4, 1)).unwrap();
        terminal
            .draw(|f| cover.draw(f, Rect::new(0, 0, 4, 1)))
            .unwrap();
        let buf = terminal.backend().buffer();
        assert_eq!(buf[(0, 0)].bg, super::super::BACKGROUND);
        assert_eq!(buf[(1, 0)].symbol(), buf[(2, 0)].symbol());
        assert_ne!(buf[(1, 0)].bg, buf[(2, 0)].bg);
        assert_ne!(buf[(3, 0)].bg, buf[(3, 0)].fg);
    }

    #[test]
    fn flat_images_keep_their_tone() {
        for (color, level) in [(0, 0), (128, 128), (255, 255)] {
            let source = GrayImage::from_pixel(10, 10, image::Luma([color]));
            assert!(levels(&source, 48, 24).as_raw().iter().all(|v| *v == level));
        }
    }
}
