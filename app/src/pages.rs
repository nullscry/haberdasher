//! The content of each step.
use crate::look;
use crate::look::*;
use crate::run::{Question, Status};
use crate::{App, Id};
use eframe::egui::{self, Color32, RichText};

const PRESETS: [(&str, &str, &str, Color32); 4] = [
    ("gaming", "Gaming", "Steam, Wine, MangoHud, Gamescope, Discord and tweaks", PINK),
    ("developer", "Developer", "Zed, Python, Rust, Node.js, Go, Podman and terminal tools", CYAN),
    ("creator", "Creator", "Krita, Inkscape, Audacity, Ardour, LMMS and Godot", VIOLET),
    ("everything", "Everything", "All apps and tweaks, except servers and overclocking", AMBER),
];

/// Why the tick of something already there can't be removed.
pub const LOCKED: &str = "Already installed. Haberdasher doesn't uninstall apps.";

/// The playbook's roles as shown on the Install page.
const PARTS: [(&str, &str); 12] = [
    ("facts", "Hardware detection"),
    ("repos", "Package sources"),
    ("codecs", "Multimedia codecs"),
    ("network", "Network"),
    ("gpu_nvidia", "NVIDIA driver"),
    ("gpu_amd", "LACT"),
    ("apps", "Apps"),
    ("user_tools", "User tools"),
    ("gaming", "Gaming"),
    ("hardware", "Hardware fixes"),
    ("kde", "KDE settings"),
    ("ollama", "Ollama"),
];

impl App {
    pub fn welcome_page(&mut self, ui: &mut egui::Ui) {
        ui.vertical_centered(|ui| {
            ui.add_space(6.0);
            self.logo(ui, 245.0);
            ui.label(RichText::new("Set up your Fedora").size(30.0).strong().color(EMBER));
            ui.label(RichText::new("Installs drivers, codecs, apps and tweaks.").size(15.0).color(TEXT));
        });
        ui.add_space(16.0);
        let question = if self.saved.is_some() { "Your choices from last time are loaded. Presets add to them." } else { "Presets" };
        ui.label(RichText::new(question).size(15.0).color(WHITE));
        ui.add_space(4.0);
        let gap = 10.0;
        let size = egui::vec2((ui.available_width() - gap * 3.0) / 4.0, 112.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (key, name, about, tint) in PRESETS {
                let picked = self.presets.contains(key);
                let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
                response.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, picked, name));
                let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
                let line = if picked {
                    tint
                } else if response.hovered() || response.has_focus() {
                    tint.gamma_multiply(0.6)
                } else {
                    Color32::from_gray(60)
                };
                let fill = if picked { tint.gamma_multiply(0.13) } else { Color32::from_gray(33) };
                let stroke = egui::Stroke::new(if picked { 2.0 } else { 1.0 }, line);
                ui.painter().rect(rect, 7.0, fill, stroke, egui::StrokeKind::Inside);
                let mut inner =
                    ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink(12.0)).layout(egui::Layout::top_down(egui::Align::Min)));
                inner.add(egui::Label::new(RichText::new(name).size(18.0).strong().color(tint)).selectable(false));
                inner.add(egui::Label::new(RichText::new(about).color(TEXT)).wrap().selectable(false));
                if picked {
                    tick(ui.painter(), rect.right_top() + egui::vec2(-16.0, 16.0), 12.0, tint);
                }
                if response.clicked() {
                    if !self.presets.remove(key) {
                        self.presets.insert(key);
                    }
                    self.update_wanted();
                }
            }
        });
    }

    pub fn hardware_page(&mut self, ui: &mut egui::Ui) {
        title(ui, "Your hardware", "");
        let Some(system) = &self.system else {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Detecting hardware…");
            });
            return;
        };
        type Row = (String, &'static str, &'static str, Color32);
        let mut graphics: Vec<Row> = Vec::new();
        for gpu in &system.gpus {
            graphics.push(if gpu.starts_with("NVIDIA") {
                (gpu.clone(), "NVIDIA driver", "asks before installing", AMBER)
            } else if gpu.starts_with("AMD") && system.amd {
                (gpu.clone(), "Driver included in Fedora", "LACT optional", SKY)
            } else {
                (gpu.clone(), "Driver included in Fedora", "", GREEN)
            });
        }
        if system.nvidia && system.secure_boot {
            graphics.push(("Secure Boot is on".into(), "Blocks the NVIDIA driver", "enroll its key, or turn it off", RED));
        }
        let mut devices: Vec<Row> = Vec::new();
        if system.mt7922 {
            devices.push(("MediaTek MT7922 wifi".into(), "Turns off power saving to prevent dropped connections", "automatic", SKY));
        }
        if system.logitech {
            devices.push(("Logitech device".into(), "logiops, for the MX Vertical", "optional", SKY));
        }
        if system.asus {
            devices.push(("ASUS laptop".into(), "asusctl", "optional", SKY));
        }
        let mut computer: Vec<Row> = vec![match &system.unsupported {
            None => (system.os.clone(), "Supported", "", GREEN),
            Some(_) => (system.os.clone(), "Not supported", "", RED),
        }];
        if let Some(free) = system.free_gb {
            // Everything together is around 30 GB.
            let (what, tint) = if free < 15 {
                ("Too little for most selections", RED)
            } else if free < 40 {
                ("Not enough for everything", AMBER)
            } else {
                ("", GREEN)
            };
            computer.push((format!("{free} GB free"), what, "", tint));
        }
        for (name, tint, rows) in [("System", PINK, computer), ("Graphics", CYAN, graphics), ("Devices", VIOLET, devices)] {
            if rows.is_empty() {
                continue;
            }
            section(ui, name, tint);
            egui::Grid::new(name).num_columns(4).min_col_width(12.0).spacing([14.0, 8.0]).show(ui, |ui| {
                for (device, what, state, level) in rows {
                    dot(ui, level);
                    for (text, tint) in [(device.as_str(), WHITE), (what, TEXT)] {
                        ui.horizontal(|ui| {
                            ui.set_min_width(230.0);
                            ui.label(RichText::new(text).color(tint));
                        });
                    }
                    ui.label(RichText::new(state).color(level));
                    ui.end_row();
                }
            });
            ui.add_space(6.0);
        }
        if let Some(reason) = &system.unsupported {
            ui.label(RichText::new(reason).size(15.0).color(RED));
        }
    }

    fn visible_in(&self, g: usize) -> Vec<Id> {
        (0..self.catalog.groups[g].entries.len()).map(|e| (g, e)).filter(|id| self.visible(*id)).collect()
    }

    pub fn picking_groups(&self) -> Vec<usize> {
        (0..self.catalog.groups.len()).filter(|g| !self.catalog.groups[*g].cleanup).collect()
    }

    pub fn choose_page(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| title(ui, "Choose what to install", ""));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Search…").desired_width(190.0));
            });
        });
        egui::Panel::left("groups").exact_size(235.0).resizable(false).show(ui, |ui| {
            for g in self.picking_groups() {
                if self.catalog.groups[g].page.is_some() {
                    ui.separator();
                    ui.add_space(4.0);
                }
                let ids = self.visible_in(g);
                let count = ids.iter().filter(|id| self.is_on(**id)).count();
                let name = self.catalog.groups[g].name.clone();
                ui.horizontal(|ui| {
                    let mut all = count == ids.len();
                    let tick = ui.add(egui::Checkbox::without_text(&mut all).indeterminate(count > 0 && count < ids.len()));
                    tick.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, all, format!("All of {name}")));
                    if tick.changed() {
                        self.choose(ids.iter().copied(), all);
                    }
                    let tint = if count == 0 { GREY } else { group_color(&name) };
                    if ui.selectable_label(self.group == g && self.search.is_empty(), RichText::new(&name).size(15.0).color(tint)).clicked()
                    {
                        self.group = g;
                        self.search.clear();
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new(format!("{count}/{}", ids.len())).size(12.0).color(GREY));
                    });
                });
                ui.add_space(4.0);
            }
        });
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                let search = self.search.trim().to_lowercase();
                let mut found = false;
                for g in self.picking_groups() {
                    let mut ids = self.visible_in(g);
                    if search.is_empty() {
                        ids.retain(|id| id.0 == self.group);
                    } else {
                        ids.retain(|id| {
                            let entry = self.catalog.entry(*id);
                            format!("{} {} {}", entry.name, entry.about, entry.items.join(" ")).to_lowercase().contains(&search)
                        });
                    }
                    if !ids.is_empty() {
                        found = true;
                        self.entries(ui, g, &ids);
                        if search.is_empty() {
                            self.about_app(ui, g);
                        }
                    }
                }
                if !found {
                    ui.label(RichText::new("No results").color(GREY));
                }
            });
        });
    }

    fn entries(&mut self, ui: &mut egui::Ui, g: usize, ids: &[Id]) {
        let group = &self.catalog.groups[g];
        section(ui, &group.name, group_color(&group.name));
        ui.add_space(4.0);
        let heading = group.tweaks.clone();
        let mut heading_shown = false;
        egui::Grid::new(("entries", g)).num_columns(2).striped(true).spacing([18.0, 7.0]).show(ui, |ui| {
            for &id in ids {
                let tweak = heading.is_some() && self.catalog.entry(id).undo;
                if let (true, false, Some(heading)) = (tweak, heading_shown, &heading) {
                    heading_shown = true;
                    self.tweaks_row(ui, g, heading);
                }
                self.entry_row(ui, id, tweak);
            }
        });
    }

    /// More about the app of a group that has its own page.
    fn about_app(&mut self, ui: &mut egui::Ui, g: usize) {
        let group = &self.catalog.groups[g];
        let Some(page) = &group.page else { return };
        ui.add_space(8.0);
        ui.add(egui::Label::new(RichText::new(page).size(14.5).color(TEXT)).wrap());
        if let Some(link) = &group.link {
            ui.hyperlink_to(link.trim_start_matches("https://"), link);
        }
        ui.add_space(8.0);
        look::picture(ui, &mut self.control_room, look::control_room, ui.available_width().min(760.0), "Control Room window");
        ui.add_space(8.0);
        egui::Grid::new(("features", g)).num_columns(2).spacing([18.0, 7.0]).show(ui, |ui| {
            for (name, about) in &group.features {
                ui.label(RichText::new(name).color(group_color(&group.name)));
                ui.add(egui::Label::new(RichText::new(about).color(TEXT)).wrap());
                ui.end_row();
            }
        });
    }

    /// Ticks all tweaks of a group at once.
    fn tweaks_row(&mut self, ui: &mut egui::Ui, g: usize, heading: &str) {
        let all: Vec<Id> = self.visible_in(g).into_iter().filter(|id| self.catalog.entry(*id).undo).collect();
        let ticked = all.iter().filter(|id| self.is_on(**id)).count();
        let mut on = ticked == all.len();
        let label = RichText::new(heading).size(14.5).strong().color(PINK);
        if ui.add(egui::Checkbox::new(&mut on, label).indeterminate(ticked > 0 && ticked < all.len())).changed() {
            self.choose(all, on);
        }
        ui.label("");
        ui.end_row();
    }

    fn entry_row(&mut self, ui: &mut egui::Ui, id: Id, tweak: bool) {
        let (mut on, usable) = (self.is_on(id), self.usable(id));
        let (locked, installed) = (self.locked(id), self.installed(id));
        let entry = self.catalog.entry(id);
        let label = RichText::new(&entry.name).size(14.5).color(if usable { WHITE } else { GREY });
        let clicked = ui
            .horizontal(|ui| {
                if tweak || entry.parent.is_some() {
                    ui.add_space(22.0);
                }
                let tick = ui.add_enabled(usable && !locked, egui::Checkbox::new(&mut on, label));
                let tick = if locked { tick.on_disabled_hover_text(LOCKED) } else { tick };
                tick.changed()
            })
            .inner;
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.label(RichText::new(&entry.about).color(TEXT));
            if let (true, Some(then)) = (on, &entry.then) {
                ui.label(with_commands(then, 12.0, AMBER));
            }
            ui.horizontal(|ui| {
                if installed {
                    let undo = !self.wanted.contains(&id) && entry.undo;
                    let (text, tint) = if undo {
                        ("Will be reverted", AMBER)
                    } else if entry.undo {
                        ("Applied", GREEN)
                    } else {
                        ("Installed", GREEN)
                    };
                    ui.label(RichText::new(text).size(11.0).color(tint));
                }
                let packages = entry.packages();
                if !packages.is_empty() {
                    ui.label(RichText::new(packages).size(11.0).color(GREY));
                }
            });
        });
        ui.end_row();
        if clicked {
            self.choose([id], on);
        }
    }

    fn names(&self, ids: &[Id]) -> String {
        ids.iter().map(|id| self.catalog.entry(*id).name.as_str()).collect::<Vec<_>>().join(", ")
    }

    pub fn review_page(&mut self, ui: &mut egui::Ui) {
        title(ui, "Review", "");
        if let Some(error) = &self.error {
            ui.label(RichText::new(error).color(RED));
        }
        section(ui, "Install", GREEN);
        let new: Vec<(usize, Vec<Id>)> =
            self.picking_groups().into_iter().map(|g| (g, self.new_in(g))).filter(|(_, ids)| !ids.is_empty()).collect();
        if new.is_empty() {
            ui.label(RichText::new("Everything selected is already installed.").color(GREY));
        }
        egui::Grid::new("review").num_columns(2).spacing([18.0, 7.0]).show(ui, |ui| {
            for (g, ids) in &new {
                let name = &self.catalog.groups[*g].name;
                ui.label(RichText::new(name).color(group_color(name)));
                ui.add(egui::Label::new(RichText::new(self.names(ids)).color(TEXT)).wrap());
                ui.end_row();
            }
        });
        ui.label(
            RichText::new("Also adds RPM Fusion and Flathub, sets DNF options, and applies fixes for detected hardware.")
                .size(12.0)
                .color(GREY),
        );
        let undo = self.undo();
        if !undo.is_empty() {
            ui.add_space(6.0);
            section(ui, "Revert", AMBER);
            ui.label(RichText::new(self.names(&undo)).color(TEXT));
        }
        let driver = new.iter().flat_map(|(_, ids)| ids).any(|id| self.catalog.entry(*id).items == ["nvidia"]);
        if driver {
            ui.add_space(6.0);
            section(ui, "Asks first", PINK);
            note(ui, AMBER, "NVIDIA driver: shows the packages and kernel parameters and waits for your answer.");
        }
        self.cleanup(ui);
        ui.add_space(6.0);
        section(ui, "Options", SKY);
        ui.checkbox(&mut self.upgrade, "Update all installed packages (recommended on a fresh install)");
        ui.checkbox(&mut self.dry_run, "Dry run: show what would change, install nothing");
    }

    fn cleanup(&mut self, ui: &mut egui::Ui) {
        let ids: Vec<Id> = self.catalog.ids().filter(|id| self.catalog.groups[id.0].cleanup && self.visible(*id)).collect();
        if ids.is_empty() {
            return;
        }
        ui.add_space(6.0);
        section(ui, "Remove KDE apps (optional)", AMBER);
        ui.add_space(2.0);
        egui::Grid::new("cleanup").num_columns(2).spacing([18.0, 5.0]).show(ui, |ui| {
            for id in ids {
                let mut on = self.wanted.contains(&id);
                let entry = self.catalog.entry(id);
                let label = RichText::new(&entry.name).color(if on { AMBER } else { WHITE });
                let clicked = ui.checkbox(&mut on, label).changed();
                ui.label(RichText::new(&entry.about).color(GREY));
                ui.end_row();
                if clicked {
                    self.choose([id], on);
                }
            }
        });
    }

    fn expected_parts(&self) -> Vec<(&'static str, &'static str)> {
        let system = self.system.clone().unwrap_or_default();
        let on = |item: &str| self.wanted.iter().any(|id| self.catalog.entry(*id).items.iter().any(|i| i == item));
        let runs = |role: &str| match role {
            "codecs" => on("codecs"),
            "gpu_nvidia" => on("nvidia"),
            "gpu_amd" => on("lact"),
            "kde" => system.kde,
            "ollama" => on("with_ollama"),
            _ => true,
        };
        PARTS.into_iter().filter(|(role, _)| runs(role)).collect()
    }

    pub fn install_page(&mut self, ui: &mut egui::Ui) {
        let Some(run) = &self.run else { return };
        let progress = run.progress();
        let (heading, sub) = match (progress.status, self.dry_run) {
            (Status::Running, false) => ("Installing", ""),
            (Status::Running, true) => ("Dry run", "Nothing is installed or changed."),
            (Status::Done, false) => ("Installation finished", ""),
            (Status::Done, true) => ("Dry run finished", "The output lists what would change."),
            (Status::NotAllowed, _) => ("Not started", "The password dialog was closed or the password was wrong."),
            (Status::Busy, _) => ("Already running", "Another installation is still in progress."),
            (Status::Failed, _) => ("Installation failed", "Finished steps are kept. Try again to continue."),
        };
        title(ui, heading, sub);
        let tint = match progress.status {
            Status::Running => SKY.gamma_multiply(0.75),
            Status::Done => GREEN,
            _ => RED.gamma_multiply(0.75),
        };
        let fraction = progress.fraction();
        ui.add(egui::ProgressBar::new(fraction).desired_height(18.0).fill(tint).text(format!("{:.0}%", fraction * 100.0)));
        ui.add_space(4.0);
        if progress.status == Status::Failed
            && let Some(error) = &progress.error
        {
            ui.add(egui::Label::new(RichText::new(error).color(RED)).wrap());
        } else if progress.status == Status::Running {
            let task = if progress.task.is_empty() { "Waiting for your password…" } else { &progress.task };
            ui.label(RichText::new(task).color(GREY));
        }
        ui.add_space(6.0);
        let parts = self.expected_parts();
        // Roles run in this order, so everything before the current one is done.
        let at = progress.roles.iter().rev().find_map(|role| parts.iter().position(|(r, _)| r == role));
        egui::Grid::new("parts").num_columns(3).min_col_width(12.0).spacing([12.0, 6.0]).show(ui, |ui| {
            for (i, (_, name)) in parts.iter().enumerate() {
                let (tint, state) = match (progress.status, at) {
                    (Status::Done, _) => (GREEN, "done"),
                    (_, Some(at)) if i < at => (GREEN, "done"),
                    (Status::Running, Some(at)) if i == at => (AMBER, "working…"),
                    (_, Some(at)) if i == at => (RED, "stopped here"),
                    _ => (GREY, "waiting"),
                };
                dot(ui, tint);
                ui.label(RichText::new(*name).size(15.0).color(if tint == GREY { GREY } else { WHITE }));
                ui.label(RichText::new(state).color(tint));
                ui.end_row();
            }
        });
    }

    pub fn dock(&mut self, ui: &mut egui::Ui) {
        let Some(run) = &self.run else { return };
        let progress = run.progress();
        let (tint, state) = match progress.status {
            Status::Running => (AMBER, "Running…"),
            Status::Done => (GREEN, "Finished"),
            _ => (RED, "Stopped"),
        };
        let mut hide = false;
        egui::Panel::bottom("output_dock").resizable(true).default_size(230.0).show(ui, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                dot(ui, tint);
                ui.label(RichText::new("Output").strong().color(WHITE));
                ui.colored_label(tint, state);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    hide = ui.small_button("Hide").clicked();
                    if ui.small_button("Copy").clicked() {
                        ui.ctx().copy_text(progress.lines.join("\n"));
                    }
                });
            });
            ui.separator();
            let height = ui.text_style_height(&egui::TextStyle::Monospace);
            // Only the rows in view are laid out, so long output stays smooth.
            egui::ScrollArea::both().auto_shrink(false).stick_to_bottom(true).show_rows(ui, height, progress.lines.len(), |ui, rows| {
                for line in &progress.lines[rows] {
                    let tint = if line.starts_with("changed") || line.starts_with('+') {
                        AMBER
                    } else if line.starts_with("ok") {
                        GREEN
                    } else if line.starts_with("TASK") {
                        CYAN
                    } else if line.starts_with("fatal") || line.starts_with("[ERROR]") || line.starts_with("failed") {
                        RED
                    } else {
                        TEXT
                    };
                    ui.add(egui::Label::new(RichText::new(line).monospace().color(tint)).extend());
                }
            });
        });
        drop(progress);
        if hide {
            self.output = false;
        }
    }

    pub fn question(&mut self, ui: &mut egui::Ui, question: &Question) {
        ui.set_width(660.0);
        let kernel = question.title.starts_with("Kernel");
        let heading = if kernel { "Change kernel parameters?".to_string() } else { format!("Install the {}?", question.title) };
        ui.label(RichText::new(heading).size(19.0).strong().color(WHITE));
        let about = if kernel { "Takes effect after a restart." } else { "Packages:" };
        ui.label(RichText::new(about).color(TEXT));
        ui.add_space(6.0);
        egui::Frame::new().fill(Color32::from_gray(18)).inner_margin(8.0).corner_radius(5.0).show(ui, |ui| {
            egui::ScrollArea::both().max_height(300.0).auto_shrink([false, true]).show(ui, |ui| {
                let label = egui::Label::new(RichText::new(&question.text).monospace().size(12.0).color(TEXT));
                // The package table needs its columns; the kernel line can wrap.
                ui.add(if kernel { label.wrap() } else { label.extend() });
            });
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let yes = ui.add(big_button(if kernel { "Change" } else { "Install" }, GREEN)).clicked();
            let no = ui.add(egui::Button::new("Cancel installation").min_size(egui::vec2(120.0, 30.0))).clicked();
            if (yes || no)
                && let Some(run) = &self.run
                && let Err(error) = run.answer(yes)
            {
                self.error = Some(error);
            }
        });
    }

    /// What this run's new picks still need from the user.
    fn left_to_do(&self, ui: &mut egui::Ui) {
        let entries: Vec<_> =
            self.started_with.iter().map(|id| self.catalog.entry(*id)).filter_map(|e| Some((&e.name, e.then.as_ref()?))).collect();
        if entries.is_empty() {
            return;
        }
        section(ui, if self.dry_run { "Left for you to do after a real run" } else { "Left for you to do" }, AMBER);
        egui::Grid::new("left_to_do").num_columns(2).spacing([18.0, 5.0]).show(ui, |ui| {
            for (name, then) in entries {
                ui.label(RichText::new(name).color(WHITE));
                ui.add(egui::Label::new(with_commands(then, 13.0, TEXT)).wrap());
                ui.end_row();
            }
        });
        ui.add_space(6.0);
    }

    pub fn finish_page(&mut self, ui: &mut egui::Ui) {
        if self.dry_run {
            title(ui, "Dry run finished", "Nothing was installed or changed.");
        } else {
            title(ui, "Finished", "Restart to load new drivers and system settings.");
            if let Some(error) = &self.error {
                ui.label(RichText::new(error).color(RED));
            }
            ui.label(RichText::new("Your choices are saved in ~/.config/haberdasher/picks.json.").color(GREY));
            ui.add_space(6.0);
        }
        self.left_to_do(ui);
        let Some(run) = &self.run else { return };
        let progress = run.progress();
        section(ui, if self.dry_run { "What a real run would change" } else { "What changed" }, GREEN);
        if progress.changes.is_empty() {
            let text = match progress.changed {
                0 => "Nothing. Everything was already set up.".to_string(),
                n => format!("{n} steps. The output on the previous page lists them."),
            };
            ui.label(RichText::new(text).color(TEXT));
            return;
        }
        egui::Grid::new("changes").num_columns(2).spacing([18.0, 9.0]).show(ui, |ui| {
            for (i, change) in progress.changes.iter().enumerate() {
                let part = match change.role.as_str() {
                    "system_update" => "Updates",
                    role => PARTS.iter().find(|(r, _)| *r == role).map_or(role, |(_, name)| name),
                };
                ui.label(RichText::new(part).color(GREY));
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.label(RichText::new(&change.task).color(WHITE));
                    for (kind, names) in &change.details {
                        change_detail(ui, (i, kind), kind, names);
                    }
                });
                ui.end_row();
            }
        });
    }
}

/// The packages or files of a change. Long lists start folded.
fn change_detail(ui: &mut egui::Ui, id: impl egui::AsIdSalt, kind: &str, names: &[String]) {
    let list = RichText::new(names.join(", ")).size(12.5).color(TEXT);
    if matches!(kind, "File" | "Item") {
        ui.add(egui::Label::new(list).wrap());
    } else if names.len() <= 8 {
        ui.add(egui::Label::new(RichText::new(format!("{kind}: {}", names.join(", "))).size(12.5).color(TEXT)).wrap());
    } else {
        let heading = RichText::new(format!("{kind}: {} packages", names.len())).size(12.5).color(TEXT);
        egui::CollapsingHeader::new(heading).id_salt(id).show(ui, |ui| ui.add(egui::Label::new(list).wrap()));
    }
}
