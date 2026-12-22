//! haberdasher's window: pick what to install, review it, run the playbook.
mod catalog;
mod look;
mod pages;
mod run;
mod system;

use catalog::{Catalog, Id};
use eframe::egui::{self, Color32, RichText};
use look::*;
use run::{Run, Status};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use system::System;

const STEPS: [&str; 6] = ["Welcome", "Your hardware", "Choose", "Review", "Install", "Finish"];
const WELCOME: usize = 0;
const HARDWARE: usize = 1;
const CHOOSE: usize = 2;
const REVIEW: usize = 3;
const INSTALL: usize = 4;
const FINISH: usize = 5;

#[derive(Clone, Copy, PartialEq)]
enum Dialog {
    Close,
    Restart,
}

struct App {
    catalog: Catalog,
    /// None while the checks run.
    system: Option<System>,
    detecting: Option<Receiver<System>>,
    step: usize,
    group: usize,
    search: String,
    presets: BTreeSet<&'static str>,
    /// Picks from an earlier run.
    saved: Option<BTreeSet<Id>>,
    /// Ticked or unticked by hand; wins over presets and saved picks.
    manual: BTreeMap<Id, bool>,
    /// What to install or keep set up. Follows from all of the above.
    wanted: BTreeSet<Id>,
    upgrade: bool,
    dry_run: bool,
    output: bool,
    run: Option<Run>,
    dialog: Option<Dialog>,
    error: Option<String>,
    logo: Option<egui::TextureHandle>,
}

fn config_file() -> PathBuf {
    let config = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| system::home().join(".config"));
    config.join("haberdasher/picks.json")
}

/// The folder with site.yml: next to the source while developing, else installed.
fn playbook_folder() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let near = exe.ancestors().skip(1).map(Path::to_path_buf);
    let folders =
        std::env::var_os("HABERDASHER_DIR").map(PathBuf::from).into_iter().chain(near).chain([PathBuf::from("/usr/share/haberdasher")]);
    folders.into_iter().find(|f| f.join("site.yml").exists() && f.join("app/run-as-root.sh").exists())
}

fn write_file(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let draft = path.with_extension("json.new");
    std::fs::write(&draft, text)?;
    std::fs::rename(draft, path)
}

impl App {
    fn new(saved: Option<serde_json::Value>) -> Self {
        let catalog = Catalog::load();
        let saved = saved.map(|picks| catalog.picked_in(&picks));
        Self {
            catalog,
            system: None,
            detecting: None,
            step: WELCOME,
            group: 0,
            search: String::new(),
            presets: BTreeSet::new(),
            saved,
            manual: BTreeMap::new(),
            wanted: BTreeSet::new(),
            upgrade: false,
            dry_run: false,
            output: true,
            run: None,
            dialog: None,
            error: None,
            logo: None,
        }
    }

    fn detect(&mut self, ctx: &egui::Context) {
        let (send, receive) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = send.send(System::detect());
            ctx.request_repaint();
        });
        self.detecting = Some(receive);
    }

    fn set_system(&mut self, system: System) {
        self.system = Some(system);
        self.update_wanted();
    }

    fn visible(&self, id: Id) -> bool {
        let (Some(system), entry) = (&self.system, self.catalog.entry(id)) else { return false };
        system.fits(entry) && (!self.catalog.groups[id.0].cleanup || system.has_some(entry))
    }

    fn installed(&self, id: Id) -> bool {
        self.system.as_ref().is_some_and(|s| s.has(self.catalog.entry(id))) && !self.catalog.groups[id.0].cleanup
    }

    /// Already there, and not something haberdasher can take back.
    fn locked(&self, id: Id) -> bool {
        self.installed(id) && !self.catalog.entry(id).undo
    }

    fn is_on(&self, id: Id) -> bool {
        self.wanted.contains(&id) || self.locked(id)
    }

    fn usable(&self, id: Id) -> bool {
        self.catalog.parent(id).is_none_or(|p| self.is_on(p))
    }

    /// Applied tweaks that were unticked.
    fn undo(&self) -> Vec<Id> {
        self.catalog.ids().filter(|id| self.catalog.entry(*id).undo && self.installed(*id) && !self.wanted.contains(id)).collect()
    }

    fn update_wanted(&mut self) {
        let wanted: BTreeSet<Id> = self.catalog.ids().filter(|id| self.visible(*id) && self.wants(*id)).collect();
        self.wanted = wanted;
        let orphans: Vec<Id> = self.wanted.iter().copied().filter(|id| !self.usable(*id)).collect();
        for id in orphans {
            self.wanted.remove(&id);
        }
    }

    fn wants(&self, id: Id) -> bool {
        if let Some(choice) = self.manual.get(&id) {
            return *choice;
        }
        // Removals are only ever ticked by hand, each time.
        if self.catalog.groups[id.0].cleanup {
            return false;
        }
        let entry = self.catalog.entry(id);
        let tagged = |preset: &str| entry.presets.iter().any(|p| p == preset);
        let preset = self.presets.iter().any(|p| if *p == "everything" { !tagged("never") } else { tagged(p) });
        let before = self.saved.as_ref().map_or(tagged("basics"), |saved| saved.contains(&id));
        preset || before || (entry.undo && self.installed(id))
    }

    fn choose(&mut self, ids: impl IntoIterator<Item = Id>, on: bool) {
        for id in ids {
            if !self.locked(id) {
                self.manual.insert(id, on);
            }
        }
        self.update_wanted();
    }

    /// Entries that will be newly installed, set up or removed.
    fn new_in(&self, g: usize) -> Vec<Id> {
        self.wanted.iter().copied().filter(|id| id.0 == g && !self.installed(*id)).collect()
    }

    fn has_changes(&self) -> bool {
        self.upgrade || !self.undo().is_empty() || (0..self.catalog.groups.len()).any(|g| !self.new_in(g).is_empty())
    }

    fn status(&self) -> Option<Status> {
        self.run.as_ref().map(|r| r.progress().status)
    }

    fn installing(&self) -> bool {
        self.status() == Some(Status::Running)
    }

    fn start(&mut self, ctx: &egui::Context) {
        self.error = self.try_start(ctx).err();
    }

    fn try_start(&mut self, ctx: &egui::Context) -> Result<(), String> {
        let folder =
            playbook_folder().ok_or("The playbook is missing. Install haberdasher again, or set HABERDASHER_DIR to its folder.")?;
        // A dry run doesn't replace the saved picks.
        let path = if self.dry_run {
            PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").ok_or("XDG_RUNTIME_DIR isn't set")?).join("haberdasher-preview.json")
        } else {
            config_file()
        };
        let picks = self.catalog.picks(&self.wanted, &self.undo());
        write_file(&path, &format!("{picks:#}\n")).map_err(|e| format!("Could not save your choices to {}: {e}", path.display()))?;
        let mut options = Vec::new();
        if self.dry_run {
            options.extend(["--check", "--diff"]);
        }
        if self.upgrade {
            options.extend(["--tags", "all,upgrade"]);
        }
        let ctx = ctx.clone();
        self.run = Some(Run::start(&folder, &path, &options, move || ctx.request_repaint())?);
        self.step = INSTALL;
        Ok(())
    }

    fn logo(&mut self, ui: &mut egui::Ui, width: f32) {
        let texture = self.logo.get_or_insert_with(|| {
            let logo = look::logo();
            let image = egui::ColorImage::from_rgba_unmultiplied([logo.width as usize, logo.height as usize], &logo.rgba);
            ui.ctx().load_texture(
                "logo",
                image,
                egui::TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..egui::TextureOptions::LINEAR },
            )
        });
        let size = texture.size_vec2();
        ui.add(egui::Image::new(&*texture).fit_to_exact_size(egui::vec2(width, width * size.y / size.x)).alt_text("haberdasher logo"));
    }

    fn sidebar(&mut self, ui: &mut egui::Ui) {
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            self.logo(ui, 58.0);
            ui.vertical(|ui| {
                ui.add_space(4.0);
                ui.label(RichText::new("HABERDASHER").strong().size(16.0).color(EMBER));
                ui.label(RichText::new("Fits your Fedora").size(12.5).color(GREY));
            });
        });
        ui.add_space(16.0);
        for (index, name) in STEPS.iter().enumerate() {
            let (current, done) = (index == self.step, index < self.step);
            let clickable = done && self.step < INSTALL;
            let sense = if clickable { egui::Sense::click() } else { egui::Sense::hover() };
            let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 32.0), sense);
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, clickable, format!("Step {}: {name}", index + 1)));
            if current {
                ui.painter().rect_filled(rect, 5.0, SKY.gamma_multiply(0.16));
                ui.painter().rect_filled(egui::Rect::from_min_size(rect.min, egui::vec2(3.0, rect.height())), 1.0, SKY);
            }
            let centre = rect.left_center() + egui::vec2(20.0, 0.0);
            let tint = if current {
                SKY
            } else if done {
                GREEN
            } else {
                GREY.gamma_multiply(0.7)
            };
            if current {
                ui.painter().circle_filled(centre, 9.5, tint);
            } else {
                ui.painter().circle_stroke(centre, 9.5, egui::Stroke::new(1.3, tint));
            }
            if done {
                tick(ui.painter(), centre, 9.0, tint);
            } else {
                let tint = if current { Color32::from_gray(20) } else { tint };
                ui.painter().text(centre, egui::Align2::CENTER_CENTER, (index + 1).to_string(), egui::FontId::proportional(12.0), tint);
            }
            let text = if current {
                WHITE
            } else if response.hovered() && clickable {
                SKY
            } else if done {
                TEXT
            } else {
                GREY
            };
            // egui's font has no bold weight; a second pass half a pixel over thickens it.
            for offset in if current { &[0.0, 0.6][..] } else { &[0.0][..] } {
                ui.painter().text(
                    centre + egui::vec2(20.0 + offset, 0.0),
                    egui::Align2::LEFT_CENTER,
                    name,
                    egui::FontId::proportional(15.0),
                    text,
                );
            }
            if clickable && response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                self.step = index;
            }
            ui.add_space(3.0);
        }
    }

    fn footer(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let status = self.status();
            let stopped = self.step == INSTALL && !matches!(status, Some(Status::Running | Status::Done));
            if ((HARDWARE..=REVIEW).contains(&self.step) || stopped)
                && ui.add(egui::Button::new("Back").min_size(egui::vec2(90.0, 30.0))).clicked()
            {
                self.step -= 1;
            }
            if self.step == INSTALL {
                ui.checkbox(&mut self.output, "Show output");
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let ready = self.system.as_ref().is_some_and(|s| s.unsupported.is_none());
                let (label, enabled) = match self.step {
                    WELCOME => ("Get started", true),
                    REVIEW => (if self.dry_run { "Preview" } else { "Install" }, ready && self.has_changes()),
                    INSTALL if stopped => ("Try again", true),
                    INSTALL => ("Continue", status == Some(Status::Done)),
                    FINISH => ("Close", true),
                    _ => ("Next", ready),
                };
                let fill = if self.step == REVIEW { GREEN } else { SKY };
                if ui.add_enabled(enabled, big_button(label, fill)).clicked() {
                    match self.step {
                        REVIEW => self.start(ui.ctx()),
                        INSTALL if stopped => self.start(ui.ctx()),
                        INSTALL => {
                            // Shows the new things as installed when going round again.
                            self.detect(ui.ctx());
                            self.step = FINISH;
                        }
                        FINISH => ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close),
                        _ => self.step += 1,
                    }
                }
                if self.step == REVIEW && ready && !self.has_changes() {
                    ui.label(RichText::new("Nothing new is picked").color(AMBER));
                }
                if self.step == FINISH {
                    if !self.dry_run && ui.add(egui::Button::new("Restart…").min_size(egui::vec2(90.0, 30.0))).clicked() {
                        self.dialog = Some(Dialog::Restart);
                    }
                    if ui.add(egui::Button::new("Change something").min_size(egui::vec2(90.0, 30.0))).clicked() {
                        self.start_over();
                    }
                }
            });
        });
        ui.add_space(6.0);
    }

    /// Back to choosing, with this run's picks as the new starting point.
    fn start_over(&mut self) {
        if !self.dry_run {
            self.saved = Some(self.wanted.clone());
            self.manual.clear();
            self.presets.clear();
            self.upgrade = false;
            self.update_wanted();
        }
        self.dry_run = false;
        self.run = None;
        self.step = CHOOSE;
    }

    fn draw(&mut self, ui: &mut egui::Ui) {
        if let Some(system) = self.detecting.as_ref().and_then(|r| r.try_recv().ok()) {
            self.detecting = None;
            self.set_system(system);
        }
        if self.installing() && ui.input(|i| i.viewport().close_requested()) && self.dialog != Some(Dialog::Close) {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.dialog = Some(Dialog::Close);
        }
        egui::Panel::left("nav").exact_size(215.0).resizable(false).show(ui, |ui| self.sidebar(ui));
        egui::Panel::bottom("footer").show(ui, |ui| self.footer(ui));
        if self.step == INSTALL && self.output {
            self.dock(ui);
        }
        egui::CentralPanel::default().show(ui, |ui| {
            if self.step == CHOOSE {
                return self.choose_page(ui);
            }
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| match self.step {
                WELCOME => self.welcome_page(ui),
                HARDWARE => self.hardware_page(ui),
                REVIEW => self.review_page(ui),
                INSTALL => self.install_page(ui),
                _ => self.finish_page(ui),
            });
        });
        self.dialogs(ui.ctx());
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        let question = self.run.as_ref().and_then(|r| r.progress().question.clone());
        if let Some(question) = question {
            egui::Modal::new(egui::Id::unique("question")).show(ctx, |ui| self.question(ui, &question));
            return;
        }
        let Some(dialog) = self.dialog else { return };
        let (heading, text, yes) = match dialog {
            Dialog::Close => (
                "Close while it's still working?",
                "The installation goes on in the background, but you won't see questions about drivers: it stops at one after an hour. The output is in /var/log/haberdasher.log.",
                "Close the window",
            ),
            Dialog::Restart => ("Restart the computer now?", "Save your work in other apps first.", "Restart"),
        };
        let response = egui::Modal::new(egui::Id::unique("dialog")).show(ctx, |ui| {
            ui.set_max_width(420.0);
            ui.label(RichText::new(heading).size(18.0).strong().color(WHITE));
            ui.label(RichText::new(text).color(TEXT));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                (ui.add(big_button(yes, AMBER)).clicked(), ui.add(egui::Button::new("Cancel").min_size(egui::vec2(90.0, 30.0))).clicked())
            })
            .inner
        });
        let (confirmed, cancelled) = response.inner;
        if confirmed {
            match dialog {
                // The dialog stays set, so this second close request goes through.
                Dialog::Close => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                Dialog::Restart => {
                    self.dialog = None;
                    if let Err(error) = std::process::Command::new("systemctl").arg("reboot").spawn() {
                        self.error = Some(format!("Could not restart: {error}"));
                    }
                }
            }
        } else if cancelled || response.should_close() {
            self.dialog = None;
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }
}

fn main() -> eframe::Result {
    let saved = std::fs::read(config_file()).ok().and_then(|data| serde_json::from_slice(&data).ok());
    let viewport = egui::ViewportBuilder::default()
        .with_title("Haberdasher")
        .with_app_id("haberdasher")
        .with_icon(look::logo())
        .with_inner_size([1040.0, 700.0])
        .with_min_inner_size([760.0, 480.0]);
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native(
        "haberdasher",
        options,
        Box::new(|cc| {
            install_fonts(&cc.egui_ctx);
            cc.egui_ctx.set_theme(egui::Theme::Dark);
            let mut app = App::new(saved);
            app.detect(&cc.egui_ctx);
            Ok(Box::new(app))
        }),
    )
}

#[cfg(test)]
mod tests;
