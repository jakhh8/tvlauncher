use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use anyhow::Result;
use backdrop_blur_egui::{
    BlurRadius, CornerRadius, GrabPassRenderer, Presence, RepaintPolicy, Surface, Tint,
};
use egui::{
    Align2, Area, CentralPanel, Color32, CursorIcon, FontId, Id, Image, Order, Stroke, StrokeKind,
    ViewportCommand, pos2, vec2,
};

use crate::{
    config::{Config, ConfigFile},
    elements::TvRowApp,
    ipc::init_single_instance,
};

mod config;
mod elements;
mod ipc;

struct Launcher {
    config_path: PathBuf,
    app_row: TvRowApp,
    config: Config,
    reload_flag: Arc<AtomicBool>,
    blur: GrabPassRenderer,
}

impl Launcher {
    pub fn new(blur: GrabPassRenderer, reload_flag: Arc<AtomicBool>) -> Self {
        let config_path = std::env::home_dir()
            .expect("No home directory?")
            .join(".config/tvlauncher/config.toml");
        let toml = std::fs::read_to_string(&config_path).expect("No config file!");
        let config_file: ConfigFile = toml::from_str(&toml).expect("Could not parse config.toml!");

        let app_row = TvRowApp::new(config_file.menus, config_file.default_menu);

        Launcher {
            config_path,
            app_row,
            config: config_file.config,
            reload_flag,
            blur,
        }
    }
}

impl eframe::App for Launcher {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        ui.send_viewport_cmd(ViewportCommand::CursorVisible(false));
        ui.set_cursor_icon(CursorIcon::None);

        if self.reload_flag.swap(false, Ordering::AcqRel) {
            let toml = std::fs::read_to_string(&self.config_path).expect("No config file!");
            let config_file: ConfigFile =
                toml::from_str(&toml).expect("Could not parse config.toml!");

            self.config = config_file.config;
            self.app_row = TvRowApp::new(config_file.menus, config_file.default_menu);
        }

        CentralPanel::default().show_inside(ui, |ui| {
            Image::new(self.config.background.to_path()).paint_at(ui, ui.viewport_rect());
        });

        let card_rect = egui::Rect::from_min_size(pos2(225.0, 600.0), egui::vec2(1470.0, 225.0))
            .shrink2(vec2(0.0, 10.0));

        Area::new(Id::new("ui_elements"))
            .order(Order::Foreground)
            .show(ui.ctx(), |ui| {
                ui.painter().text(
                    pos2(40.0, 40.0),
                    Align2::LEFT_TOP,
                    chrono::Local::now().format("%H:%M:%S"),
                    FontId::proportional(42.0),
                    Color32::from_white_alpha(225),
                );

                ui.scope_builder(
                    egui::UiBuilder::new().max_rect(card_rect.shrink(10.0)),
                    |ui| {
                        self.app_row.show_image_row(ui, self.config.titles_enabled);
                    },
                );
            });

        Area::new(Id::new("frosted_card"))
            .fixed_pos(pos2(225.0, 600.0))
            .order(Order::Background)
            .show(ui.ctx(), |ui| {
                let surface = Surface {
                    rect: card_rect,
                    blur_radius: BlurRadius::new(16.0),
                    tint: Tint::from_srgb_unmultiplied([255, 255, 255, 40]),
                    corner_radius: CornerRadius::new(12.0),
                    presence: Presence::FULL,
                    repaint: RepaintPolicy::Static,
                };
                self.blur.frost(ui, surface);

                ui.painter().rect_stroke(
                    card_rect,
                    12,
                    Stroke::new(1.5f32, Color32::from_white_alpha(45)),
                    StrokeKind::Middle,
                );

                let shadow = egui::epaint::Shadow {
                    offset: [4, 10],
                    blur: 24,
                    spread: 2,
                    color: egui::Color32::from_black_alpha(110),
                };
                ui.painter().add(
                    shadow.as_shape(
                        card_rect
                            .with_min_y(card_rect.bottom() - 10.0)
                            .with_max_y(card_rect.bottom() + 10.0),
                        12,
                    ),
                );
            });
    }
}

fn main() -> Result<()> {
    let reload_arg = std::env::args().any(|arg| arg == "reload");
    let reload_flag = init_single_instance(reload_arg);

    let mut options = eframe::NativeOptions::default();
    options.window_builder = Some(Box::new(|vb| {
        vb.with_decorations(false).with_fullscreen(true)
    }));

    let _ = eframe::run_native(
        "tvlauncher",
        options,
        Box::new(|cc| {
            let gl = cc.gl.as_ref().expect("glow backend required");
            let blur_renderer = GrabPassRenderer::new(gl).expect("failed to init blur renderer");

            egui_extras::install_image_loaders(&cc.egui_ctx);
            Ok(Box::new(Launcher::new(blur_renderer, reload_flag)))
        }),
    );

    Ok(())
}
