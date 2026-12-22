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
    time::{Duration, Instant},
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
        *v = (tone * (RAMP.len() - 1) as f32).round() as u8;
    }
    result
}

// Circular gradients, indexed by the ten non-space glyphs.
const THEMES: &[(&str, [u32; 10])] = &[
    (
        "Aurora",
        [
            0x58e8cb, 0x62dcea, 0x74bcff, 0x939aff, 0xba8aff, 0xd399fa, 0xbabaff, 0x95dcff,
            0x77f5ed, 0x65f5cd,
        ],
    ),
    (
        "Sunset",
        [
            0xff7582, 0xff946c, 0xffb95c, 0xffda82, 0xffbf93, 0xff9bb2, 0xff80ca, 0xe681eb,
            0xed75be, 0xff6b99,
        ],
    ),
    (
        "Ocean",
        [
            0x538bff, 0x51aaff, 0x4bcfff, 0x55e7f1, 0x86f8ee, 0xbbffff, 0x98e6ff, 0x83c9ff,
            0x779eff, 0x7389ff,
        ],
    ),
];

#[derive(Default, PartialEq, Clone, Copy)]
enum Mode {
    #[default]
    Cycle,
    Mono,
    Rgb,
}

#[derive(Default)]
pub(crate) struct Colors {
    mode: Mode,
    theme: usize,
    offset: usize,
    next: Option<Instant>,
}

impl Colors {
    pub fn change(&mut self, theme: bool) -> String {
        if theme {
            if self.mode == Mode::Cycle {
                self.theme = (self.theme + 1) % THEMES.len();
            }
            self.mode = Mode::Cycle;
        } else {
            self.mode = match self.mode {
                Mode::Cycle => Mode::Mono,
                Mode::Mono => Mode::Rgb,
                Mode::Rgb => Mode::Cycle,
            };
        }
        match self.mode {
            Mode::Cycle => format!("Palette cycle · {}", THEMES[self.theme].0),
            Mode::Mono => "Monochrome".into(),
            Mode::Rgb => "Cover RGB".into(),
        }
    }

    pub fn tick(&mut self, active: bool, now: Instant) -> bool {
        const STEP: Duration = Duration::from_millis(125);
        if !active || self.mode != Mode::Cycle {
            self.next = None;
            return false;
        }
        let due = self.next.get_or_insert(now + STEP);
        if now < *due {
            return false;
        }
        *due = now + STEP;
        self.offset = (self.offset + 1) % (RAMP.len() - 1);
        true
    }

    pub fn deadline(&self) -> Option<Instant> {
        self.next
    }

    fn palette(&self) -> [Color; RAMP.len()] {
        std::array::from_fn(|i| {
            let rgb = if i > 0 && self.mode == Mode::Cycle {
                let ring = &THEMES[self.theme].1;
                ring[(i - 1 + self.offset) % ring.len()]
            } else {
                RAMP[i].1
            };
            Color::from_u32(rgb)
        })
    }
}

#[derive(Default)]
pub(crate) enum Cover {
    #[default]
    Empty,
    Loading,
    Missing,
    Ready {
        source: RgbImage,
        rgb: RgbImage,
        grid: GrayImage,
    },
}

impl Cover {
    pub fn received(image: RgbImage) -> Self {
        Self::Ready {
            source: image,
            rgb: RgbImage::default(),
            grid: GrayImage::default(),
        }
    }

    pub fn draw(&mut self, f: &mut Frame, area: Rect, colors: &Colors) {
        if area.is_empty() {
            return;
        }
        if let Self::Ready { source, grid, rgb } = self {
            if grid.dimensions() != (area.width.into(), area.height.into()) {
                *rgb = imageops::resize(
                    source,
                    area.width.into(),
                    area.height.into(),
                    FilterType::Lanczos3,
                );
                *grid = levels(&imageops::grayscale(&*rgb), area.width, area.height);
            }
            let palette = colors.palette();
            let buf = f.buffer_mut();
            for (x, y, p) in grid.enumerate_pixels() {
                let idx = p[0] as usize;
                let ch = RAMP[idx].0;
                let fg = if colors.mode == Mode::Rgb && idx != 0 {
                    let [r, g, b] = rgb.get_pixel(x, y).0;
                    Color::Rgb(r, g, b)
                } else {
                    palette[idx]
                };
                buf[(area.x + x as u16, area.y + y as u16)]
                    .set_char(ch)
                    .set_fg(fg);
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
    fn cycling_locks_spaces_and_sleeps_when_inactive_or_static() {
        let mut colors = Colors::default();
        let now = Instant::now();
        let initial = colors.palette();
        assert!(!colors.tick(true, now));
        assert!(!colors.tick(true, now + Duration::from_millis(124)));
        assert!(colors.tick(true, now + Duration::from_millis(125)));
        assert_eq!(colors.palette()[0], initial[0]);
        assert_eq!(colors.palette()[1], initial[2]);
        assert!(!colors.tick(false, now + Duration::from_secs(1)));
        assert!(colors.deadline().is_none());
        for _ in 0..2 {
            colors.change(false);
            assert!(!colors.tick(true, now));
            assert!(colors.deadline().is_none());
        }
        colors.change(true);
        let first = colors.palette();
        colors.change(true);
        assert_ne!(first, colors.palette());
    }

    #[test]
    fn modes_recolor_the_same_glyph_in_the_terminal() {
        let mut cover = Cover::received(RgbImage::from_pixel(4, 4, image::Rgb([200, 130, 90])));
        let mut terminal = Terminal::new(ratatui::backend::TestBackend::new(2, 1)).unwrap();
        let mut colors = Colors::default();
        let mut draw = |colors: &Colors| {
            terminal
                .draw(|f| cover.draw(f, Rect::new(0, 0, 2, 1), colors))
                .unwrap();
            terminal.backend().buffer()[(0, 0)].clone()
        };
        let cycle = draw(&colors);
        colors.change(false);
        let mono = draw(&colors);
        colors.change(false);
        let rgb = draw(&colors);
        assert_eq!(cycle.symbol(), mono.symbol());
        assert_eq!(mono.symbol(), rgb.symbol());
        assert_ne!(cycle.fg, mono.fg);
        assert_eq!(rgb.fg, Color::Rgb(200, 130, 90));
    }

    #[test]
    fn gray_steps_match_the_reference_ramp() {
        let source = GrayImage::from_fn(11, 1, |x, _| image::Luma([(x * 255 / 10) as u8]));
        let grid = levels(&source, 11, 1);
        let text: String = grid.as_raw().iter().map(|i| RAMP[*i as usize].0).collect();
        assert_eq!(text, " .:;!+ix%#@");
    }
    #[test]
    fn flat_images_keep_their_tone() {
        for (color, level) in [(0, 0), (128, 5), (255, 10)] {
            let source = GrayImage::from_pixel(10, 10, image::Luma([color]));
            assert!(levels(&source, 48, 24).as_raw().iter().all(|v| *v == level));
        }
    }
}
