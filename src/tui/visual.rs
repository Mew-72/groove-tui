use super::{theme, App, AppEvent};
use ratatui::{prelude::*, widgets::Paragraph};
use std::{io::Read, time::Duration};

pub fn fetch(url: &str) -> Option<image::RgbImage> {
    let url = reqwest::Url::parse(url).ok()?;
    if url.scheme() != "https"
        || !url.host_str()?.ends_with(".ytimg.com")
            && !url.host_str()?.ends_with(".googleusercontent.com")
            && !url.host_str()?.ends_with(".ggpht.com")
    {
        return None;
    }
    let mut buf = Vec::new();
    reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(6))
        .build()
        .ok()?
        .get(url)
        .send()
        .ok()?
        .error_for_status()
        .ok()?
        .take(4_000_000)
        .read_to_end(&mut buf)
        .ok()?;
    let mut reader = image::ImageReader::new(std::io::Cursor::new(buf))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    reader.limits(limits);
    Some(
        reader
            .decode()
            .ok()?
            .resize_to_fill(40, 40, image::imageops::FilterType::Triangle)
            .into_rgb8(),
    )
}
impl App {
    pub fn load_art(&mut self) {
        self.art = None;
        if !self.visual {
            return;
        }
        let Some(url) = self
            .current_track
            .as_ref()
            .and_then(|t| t.cover_url.clone())
        else {
            return;
        };
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            if let Some(img) = fetch(&url) {
                let _ = tx.send(AppEvent::Art(url, img));
            }
        });
    }
}
pub fn draw(f: &mut Frame, app: &App, area: Rect) {
    let size = 40
        .min(area.width.saturating_sub(2))
        .min(area.height.saturating_sub(4) * 2)
        & !1;
    if size < 4 {
        return;
    }
    let left = area.x + (area.width - size) / 2;
    let top = area.y + (area.height - size / 2 - 3) / 2;
    if let Some(img) = &app.art {
        let color = |x: u16, y: u16| {
            let [r, g, b] = img
                .get_pixel(x as u32 * 40 / size as u32, y as u32 * 40 / size as u32)
                .0;
            Color::Rgb(r, g, b)
        };
        for y in 0..size / 2 {
            for x in 0..size {
                f.buffer_mut()[(left + x, top + y)]
                    .set_symbol("▀")
                    .set_fg(color(x, 2 * y))
                    .set_bg(color(x, 2 * y + 1));
            }
        }
    } else {
        f.render_widget(
            Paragraph::new("♫ GROOVE").centered().style(theme::brand()),
            Rect::new(left, top + size / 4, size, 1),
        );
    }
    let bands = if app.status == groove_lib::types::PlayerStatus::Playing {
        app.engine.spectrum()
    } else {
        [0.; 12]
    };
    let bars: String = bands
        .iter()
        .map(|b| [' ', '▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'][(b * 8.).round() as usize])
        .collect();
    f.render_widget(
        Paragraph::new(bars).centered().style(theme::accent()),
        Rect::new(area.x, top + size / 2 + 1, area.width, 1),
    );
}
