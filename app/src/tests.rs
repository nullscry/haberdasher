use super::*;
use egui_kittest::{Harness, kittest::Queryable};

fn sample() -> System {
    System {
        os: "Fedora Linux 45 (KDE Plasma)".into(),
        gpus: vec!["NVIDIA GeForce RTX 4060".into(), "AMD Raphael".into()],
        nvidia: true,
        mt7922: true,
        logitech: true,
        kde: true,
        free_gb: Some(412),
        installed: ["plasma-workspace", "vlc", "kmines", "ntsync", "split-lock-off"].map(String::from).into(),
        ..System::default()
    }
}

fn app(system: System) -> App {
    let mut app = App::new(None);
    app.set_system(system);
    app
}

fn id(app: &App, name: &str) -> Id {
    app.catalog.ids().find(|id| app.catalog.entry(*id).name == name).unwrap()
}

fn wants(app: &App, name: &str) -> bool {
    app.wanted.contains(&id(app, name))
}

fn harness(app: App, height: f32) -> Harness<'static, App> {
    Harness::builder()
        .with_size(egui::vec2(1040.0, height))
        .with_theme(egui::Theme::Dark)
        .with_context_setup(install_fonts)
        .wgpu()
        .build_ui_state(|ui, app: &mut App| app.draw(ui), app)
}

#[test]
fn presets_keep_manual_choices() {
    let mut app = app(sample());
    assert!(wants(&app, "NVIDIA driver") && !wants(&app, "Steam"));
    let (steam, krita) = (id(&app, "Steam"), id(&app, "Krita"));
    app.choose([krita], true);
    app.presets.insert("gaming");
    app.update_wanted();
    assert!(wants(&app, "Steam") && wants(&app, "Krita"));
    app.choose([steam], false);
    app.presets.insert("developer");
    app.update_wanted();
    assert!(!wants(&app, "Steam") && wants(&app, "Rust"));
}

#[test]
fn everything_stays_safe() {
    let mut app = app(sample());
    app.presets.insert("everything");
    app.update_wanted();
    let picks = app.catalog.picks(&app.wanted, &app.undo());
    assert_eq!(picks["kde_unwanted"], serde_json::json!([]));
    assert_eq!(picks["enable_sshd"], false);
    assert_eq!(picks["undo_steps"], serde_json::json!([]));
    // Not for this computer.
    assert!(!wants(&app, "LACT") && !wants(&app, "asusctl"));
}

#[test]
fn applied_tweaks_can_be_taken_back_but_apps_stay() {
    let mut app = app(sample());
    assert!(app.undo().is_empty());
    let (ntsync, vlc) = (id(&app, "ntsync"), id(&app, "VLC"));
    app.choose([ntsync, vlc], false);
    assert_eq!(app.undo(), [ntsync]);
    assert!(app.is_on(vlc));
    let picks = app.catalog.picks(&app.wanted, &app.undo());
    assert_eq!(picks["undo_steps"], serde_json::json!(["ntsync"]));
    assert_eq!(picks["steps"].as_array().unwrap().iter().filter(|s| *s == "ntsync").count(), 0);
}

#[test]
fn options_follow_their_app() {
    let mut app = app(sample());
    let (spotify, themes) = (id(&app, "Spotify"), id(&app, "Spicetify"));
    app.choose([themes], true);
    assert!(!app.wanted.contains(&themes));
    app.choose([spotify], true);
    assert!(app.wanted.contains(&themes));
}

#[test]
fn saved_picks_replace_the_basics() {
    let picks = Catalog::load().picks(&BTreeSet::new(), &[]);
    let mut app = App::new(Some(picks));
    app.set_system(sample());
    // Only the tweaks that are set up on this computer stay.
    assert_eq!(app.wanted.len(), 2);
}

#[test]
fn tweaks_tick_together_and_alone() {
    let mut start = app(sample());
    (start.step, start.group) = (CHOOSE, 1);
    let mut harness = harness(start, 1000.0);
    let count = |app: &App| app.wanted.iter().filter(|i| i.0 == 1 && app.catalog.entry(**i).undo).count();
    for (click, expected) in [("Tweaks", 5), ("ntsync", 4), ("Tweaks", 5), ("Tweaks", 0), ("DLSS auto-update", 1)] {
        harness.get_by_role_and_label(egui::accesskit::Role::CheckBox, click).click();
        harness.run_steps(3);
        assert_eq!(count(harness.state()), expected, "after {click}");
    }
}

#[test]
fn unsupported_systems_cannot_continue() {
    let mut app = app(System { unsupported: Some("Image-based Fedora isn't supported yet.".into()), ..sample() });
    app.step = HARDWARE;
    let mut harness = harness(app, 700.0);
    harness.get_by_label("Next").click();
    harness.run_steps(3);
    assert_eq!(harness.state().step, HARDWARE);
}

#[test]
fn control_room_page() {
    let mut app = app(sample());
    app.presets.insert("everything");
    app.update_wanted();
    assert!(!wants(&app, "Control Room"));
    app.group = id(&app, "Control Room").0;
    app.step = CHOOSE;
    let mut harness = harness(app, 900.0);
    harness.run_steps(6);
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/screens");
    std::fs::create_dir_all(&folder).unwrap();
    harness.render().unwrap().save(folder.join("control-room.png")).unwrap();
}

#[test]
fn installed_tick_explains_itself() {
    let mut app = app(System { installed: ["control-room", "with_control_room"].map(String::from).into(), ..sample() });
    let entry = id(&app, "Control Room");
    app.choose([entry], false);
    assert!(app.locked(entry) && app.is_on(entry) && !app.wanted.contains(&entry));
    app.group = entry.0;
    app.step = CHOOSE;
    let mut harness = harness(app, 900.0);
    harness.run_steps(6);
    assert!(harness.query_by_label(pages::LOCKED).is_none());
    harness.get_by_role_and_label(egui::accesskit::Role::CheckBox, "Control Room").hover();
    harness.run_steps(10);
    harness.get_by_label(pages::LOCKED);
}

#[test]
fn follow_up_steps_stay_after_the_rescan() {
    let mut app = app(sample());
    app.choose([id(&app, "Gamescope")], true);
    app.started_with = app.new_picks();
    app.system.as_mut().unwrap().installed.insert("gamescope".into());
    app.run = Some(run::sample(Status::Done, false));
    app.step = FINISH;
    let mut harness = harness(app, 700.0);
    harness.run_steps(3);
    harness.get_by_label("Left for you to do");
    harness.get_by_label_contains("gamescope -f -- %command%");
}

/// Pictures of every step in target/screens/, to look at.
#[test]
fn screenshots() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/screens");
    std::fs::create_dir_all(&folder).unwrap();
    for (step, name) in ["welcome", "hardware", "choose", "review", "question", "failed", "finish"].iter().enumerate() {
        let mut app = app(sample());
        app.presets.insert("gaming");
        app.group = 1;
        app.update_wanted();
        let split_lock = id(&app, "Disable split-lock mitigation");
        app.choose([split_lock], false);
        app.step = [WELCOME, HARDWARE, CHOOSE, REVIEW, INSTALL, INSTALL, FINISH][step];
        if step > 3 {
            app.started_with = app.new_picks();
            app.run = Some(run::sample([Status::Running, Status::Failed, Status::Done][step - 4], step == 4));
        }
        let mut harness = harness(app, if step == 2 { 900.0 } else { 700.0 });
        harness.run_steps(6);
        harness.render().unwrap().save(folder.join(format!("{}-{name}.png", step + 1))).unwrap();
    }
}
