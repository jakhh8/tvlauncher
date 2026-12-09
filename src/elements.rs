use std::{
    collections::HashMap,
    path::PathBuf,
    process::{Command, Stdio},
};

use egui::{
    Align2, Color32, CornerRadius, FontId, Image, Key, Sense, Stroke, StrokeKind, Vec2, pos2,
};
use serde::Deserialize;

#[derive(Debug, Clone)]
pub struct FileUri(pub PathBuf);

impl FileUri {
    pub fn to_path(&self) -> String {
        format!("file://{}", self.0.display())
    }

    pub fn from_raw(raw: PathBuf) -> Self {
        let cwd = std::env::current_dir().expect("Cannot access cwd??");
        let path_str = raw.to_string_lossy();

        let expanded = if let Some(rest) = path_str.strip_prefix("~/") {
            let home = std::env::var("HOME").unwrap_or_default();
            PathBuf::from(home).join(rest)
        } else if raw.is_relative() {
            cwd.join(&raw)
        } else {
            raw.clone()
        };

        // Canonicalize removes `../` segments so `file://` always works
        let final_path = std::fs::canonicalize(&expanded).unwrap_or(expanded);
        Self(final_path)
    }
}

impl<'de> Deserialize<'de> for FileUri {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let raw = PathBuf::deserialize(deserializer)?;
        Ok(FileUri::from_raw(raw))
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ItemAction {
    Launch(String),
    Submenu(String),
}

#[derive(Debug, Clone, Deserialize)]
pub struct MenuItem {
    pub title: String,
    #[serde(rename = "image")]
    pub image_uri: FileUri,
    #[serde(flatten)]
    pub action: ItemAction,
}

pub type Menu = Vec<MenuItem>;

pub struct TvRowApp {
    menus: HashMap<String, Menu>,
    menu_path: Vec<(String, usize)>,
}

impl TvRowApp {
    pub fn new(menus: HashMap<String, Menu>, default_menu: String) -> Self {
        let root_name = default_menu.into();
        assert!(
            menus.contains_key(&root_name),
            "Default menu '{root_name}' not found!"
        );

        Self {
            menus,
            menu_path: vec![(root_name, 0)],
        }
    }

    fn current_menu(&self) -> &Menu {
        let (menu_name, _) = self.menu_path.last().expect("`menu_path` is empty!");
        self.menus
            .get(menu_name)
            .expect(&format!("No menu called {menu_name}!"))
    }

    fn current_index(&self) -> usize {
        self.menu_path.last().expect("menu_path is never empty").1
    }

    fn set_current_index(&mut self, index: usize) {
        if let Some((_, idx)) = self.menu_path.last_mut() {
            *idx = index;
        }
    }

    pub fn show_image_row(&mut self, ui: &mut egui::Ui, titles_enabled: bool) {
        let menu_len = self.current_menu().len();
        if menu_len == 0 {
            eprintln!("No items in this menu!");
            return;
        }

        // 1. Handle Left / Right / Enter keys from the TV remote
        let mut activate_selected = false;
        let mut go_back = false;
        let mut selected = self.current_index();

        ui.input(|i| {
            if i.key_pressed(Key::ArrowRight) {
                selected = (selected + 1).min(menu_len - 1);
            }
            if i.key_pressed(Key::ArrowLeft) {
                selected = selected.saturating_sub(1);
            }
            if i.key_pressed(Key::Enter) || i.key_pressed(Key::Space) {
                activate_selected = true;
            }
            if i.key_pressed(Key::Escape)
                || i.key_pressed(Key::Backspace)
                || i.key_pressed(Key::BrowserBack)
            {
                go_back = true;
            }
        });

        self.set_current_index(selected);

        // 2. Pop back to the parent menu (keeping the root menu on the stack)
        if go_back {
            if self.menu_path.len() > 1 {
                self.menu_path.pop();
            }
            return;
        }

        // 3. Layout
        let ppp = ui.pixels_per_point();
        let card_size = Vec2::new(240.0, 134.0) / ppp;
        let spacing = 45.0 / ppp;
        let title_gap = 12.0 / ppp;
        let font_size = 20.0 / ppp;
        let title_height = if titles_enabled {
            title_gap + font_size
        } else {
            0.0
        };

        let total_width = menu_len as f32 * card_size.x + (menu_len as f32 - 1.0) * spacing;
        let total_height = card_size.y + title_height;

        let avail = ui.available_size();
        let pad_x = ((avail.x - total_width) * 0.5).max(0.0);
        let pad_y = ((avail.y - total_height) * 0.5).max(0.0);

        ui.add_space(pad_y);

        let mut activated_idx = if activate_selected {
            Some(selected)
        } else {
            None
        };

        // 4. Draw
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = spacing;
            ui.add_space(pad_x);

            for (idx, item) in self.current_menu().iter().enumerate() {
                let is_selected = idx == selected;
                let (rect, response) = ui.allocate_exact_size(card_size, Sense::click());

                if response.hovered() {
                    selected = idx;
                }

                let rounding = CornerRadius::same(22);
                Image::new(item.image_uri.to_path())
                    .fit_to_exact_size(card_size)
                    .corner_radius(rounding)
                    .paint_at(ui, rect);

                if is_selected {
                    ui.painter().rect_stroke(
                        rect,
                        rounding,
                        Stroke::new(4.0f32, Color32::from_white_alpha(115)),
                        StrokeKind::Outside,
                    );
                }

                if titles_enabled {
                    let text_pos = pos2(rect.center().x, rect.bottom() + title_gap);
                    let text_color = if is_selected {
                        Color32::WHITE
                    } else {
                        Color32::from_white_alpha(160)
                    };

                    ui.painter().text(
                        text_pos,
                        Align2::CENTER_TOP,
                        &item.title,
                        FontId::proportional(font_size),
                        text_color,
                    );
                }

                if response.clicked() {
                    activated_idx = Some(idx);
                }
            }
        });

        // 5. Commit updated selection and handle submenu transitions after borrowing ends
        self.set_current_index(selected);

        if let Some(idx) = activated_idx {
            let action = self.current_menu()[idx].action.clone();
            match action {
                ItemAction::Launch(cmd) => {
                    let status = Command::new("sh")
                        .arg("-c")
                        .arg(cmd.clone())
                        .stdin(Stdio::null())
                        .status();

                    if let Err(err) = status {
                        eprintln!("Failed to run '{cmd}': {err}");
                    }

                    // Request repaint to hopefully avoid buffered input
                    ui.request_repaint();
                }
                ItemAction::Submenu(submenu_name) => {
                    self.menu_path.push((submenu_name, 0));
                }
            }
        }
    }
}
