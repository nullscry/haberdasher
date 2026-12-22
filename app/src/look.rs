//! Colours, fonts and small widgets, shared with the control-room app's style.
use eframe::egui::{self, Color32, RichText};
use std::sync::Arc;

pub const GREEN: Color32 = Color32::from_rgb(76, 201, 128);
pub const AMBER: Color32 = Color32::from_rgb(240, 180, 60);
pub const RED: Color32 = Color32::from_rgb(240, 95, 95);
pub const GREY: Color32 = Color32::from_rgb(125, 130, 140);
pub const WHITE: Color32 = Color32::from_rgb(238, 240, 245);
pub const SKY: Color32 = Color32::from_rgb(90, 180, 255);
pub const VIOLET: Color32 = Color32::from_rgb(180, 140, 255);
pub const PINK: Color32 = Color32::from_rgb(255, 130, 200);
pub const CYAN: Color32 = Color32::from_rgb(80, 220, 230);
pub const PERIWINKLE: Color32 = Color32::from_rgb(140, 160, 255);
pub const EMBER: Color32 = Color32::from_rgb(255, 122, 60);
pub const TEXT: Color32 = Color32::from_rgb(190, 195, 205);

pub fn group_color(name: &str) -> Color32 {
    match name {
        "Drivers and codecs" => GREEN,
        "Gaming" | "Emulators" => PINK,
        "Development" | "Terminal" | "System tools" => CYAN,
        "Video" | "Music and audio" | "Graphics" | "Audio production" => VIOLET,
        "Security" => PERIWINKLE,
        "Control Room" => EMBER,
        _ => SKY,
    }
}

pub fn section(ui: &mut egui::Ui, name: &str, tint: Color32) {
    ui.add_space(4.0);
    ui.label(RichText::new(name).size(17.0).strong().color(tint));
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 2.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 1.0, tint.gamma_multiply(0.45));
    ui.add_space(3.0);
}

pub fn title(ui: &mut egui::Ui, text: &str, sub: &str) {
    ui.add_space(4.0);
    ui.label(RichText::new(text).size(25.0).strong().color(SKY));
    if !sub.is_empty() {
        ui.label(RichText::new(sub).color(GREY));
    }
    ui.add_space(8.0);
}

pub fn dot(ui: &mut egui::Ui, tint: Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
    ui.painter().circle_filled(rect.center(), 4.5, tint);
}

pub fn note(ui: &mut egui::Ui, tint: Color32, text: &str) {
    ui.horizontal(|ui| {
        dot(ui, tint);
        ui.add(egui::Label::new(RichText::new(text).color(TEXT)).wrap());
    });
}

/// Text with `commands` in the monospace font, where "--" stays two dashes.
pub fn with_commands(text: &str, size: f32, tint: Color32) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    for (i, part) in text.split('`').enumerate() {
        let font = if i % 2 == 1 { egui::FontId::monospace(size - 0.5) } else { egui::FontId::proportional(size) };
        job.append(part, 0.0, egui::TextFormat::simple(font, tint));
    }
    job
}

pub fn big_button(text: &str, fill: Color32) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text).size(15.0).color(Color32::from_gray(15))).min_size(egui::vec2(120.0, 30.0)).fill(fill)
}

pub fn logo() -> egui::IconData {
    eframe::icon_data::from_png_bytes(include_bytes!("../art/logo.png")).expect("logo.png is part of the build")
}

pub fn control_room() -> egui::IconData {
    eframe::icon_data::from_png_bytes(include_bytes!("../art/control-room.png")).expect("control-room.png is part of the build")
}

/// Shows a picture at this width, loading it the first time.
pub fn picture(ui: &mut egui::Ui, slot: &mut Option<egui::TextureHandle>, load: fn() -> egui::IconData, width: f32, alt: &str) {
    let texture = slot.get_or_insert_with(|| {
        let data = load();
        let image = egui::ColorImage::from_rgba_unmultiplied([data.width as usize, data.height as usize], &data.rgba);
        let options = egui::TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..egui::TextureOptions::LINEAR };
        ui.ctx().load_texture(alt, image, options)
    });
    let size = texture.size_vec2();
    ui.add(egui::Image::new(&*texture).fit_to_exact_size(egui::vec2(width, width * size.y / size.x)).alt_text(alt));
}

fn system_font(name: &str) -> Option<Vec<u8>> {
    let out = std::process::Command::new("fc-match").args(["-f", "%{family}\n%{file}", name]).output().ok()?;
    let text = String::from_utf8(out.stdout).ok()?;
    let (family, file) = text.split_once('\n')?;
    family.split(',').any(|f| f.trim() == name).then(|| std::fs::read(file.trim()).ok()).flatten()
}

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    // egui's own fonts lack ✓ and other symbols that programs print.
    for name in ["DejaVu Sans", "Noto Sans Symbols 2", "Noto Sans Symbols2"] {
        if let Some(data) = system_font(name) {
            fonts.font_data.insert(name.into(), Arc::new(egui::FontData::from_owned(data)));
            for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
                fonts.families.entry(family).or_default().push(name.into());
            }
        }
    }
    ctx.set_fonts(fonts);
}

/// A tick drawn with lines, so it doesn't depend on the installed fonts.
pub fn tick(painter: &egui::Painter, centre: egui::Pos2, size: f32, tint: Color32) {
    let points = [(-0.5, 0.0), (-0.12, 0.38), (0.5, -0.38)].map(|(x, y)| centre + egui::vec2(x, y) * size);
    painter.line(points.to_vec(), egui::Stroke::new(1.8, tint));
}
