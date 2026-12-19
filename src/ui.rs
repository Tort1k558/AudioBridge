use crate::{
    catalog::Catalog,
    engine::{Engine, Mode},
    settings::{self, Settings, Track},
    shell::{self, Action, Shell},
};
use egui::*;
use std::time::{Duration, Instant};
const BG: Color32 = Color32::from_rgb(16, 19, 25);
const PANEL: Color32 = Color32::from_rgb(26, 31, 40);
const MINT: Color32 = Color32::from_rgb(95, 227, 186);
const SOFT: Color32 = Color32::from_rgb(161, 175, 195);
const RED: Color32 = Color32::from_rgb(255, 151, 143);
fn card(ui: &mut Ui, body: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(PANEL)
        .corner_radius(14)
        .inner_margin(16)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            body(ui);
        });
}
fn label(t: &str) -> RichText {
    RichText::new(t).size(12.).color(SOFT).strong()
}
fn gain(ui: &mut Ui, title: &str, v: &mut u8, min: u8) {
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            vec2(100., 24.),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.set_min_width(100.);
                ui.label(title);
            },
        );
        ui.spacing_mut().slider_width = ui.available_width() - 66.;
        ui.add(
            Slider::new(v, min..=100)
                .show_value(false)
                .trailing_fill(true),
        );
        ui.label(RichText::new(format!("{v}%")).monospace().color(MINT));
    });
}
fn toggle(ui: &mut Ui, on: &mut bool) {
    let (r, mut resp) = ui.allocate_exact_size(vec2(38., 22.), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let x = ui.ctx().animate_bool(resp.id, *on);
    ui.painter().rect_filled(
        r,
        11.,
        if *on {
            MINT
        } else {
            Color32::from_rgb(65, 75, 91)
        },
    );
    ui.painter().circle_filled(
        pos2(r.left() + 11. + 16. * x, r.center().y),
        8.,
        if *on { BG } else { Color32::WHITE },
    );
    resp.on_hover_text(if *on {
        "Отключить канал"
    } else {
        "Включить канал"
    });
}
pub struct App {
    cfg: Settings,
    engine: Engine,
    shell: Shell,
    tray: bool,
    prefs: bool,
    notice: String,
    hotkeys: bool,
    dirty: Option<Instant>,
}
impl App {
    pub fn new(ctx: &Context) -> Self {
        let mut style = (*ctx.global_style()).clone();
        style.visuals = Visuals::dark();
        style.visuals.panel_fill = BG;
        style.visuals.override_text_color = Some(Color32::from_rgb(234, 239, 247));
        style.visuals.selection.bg_fill = MINT;
        style.visuals.widgets.inactive.bg_fill = Color32::from_rgb(44, 52, 66);
        style.visuals.widgets.inactive.weak_bg_fill = style.visuals.widgets.inactive.bg_fill;
        style.visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(61, 74, 92);
        style.visuals.widgets.noninteractive.bg_fill = Color32::from_rgb(53, 61, 75);
        style.spacing.item_spacing = vec2(9., 10.);
        style.spacing.button_padding = vec2(11., 7.);
        style
            .text_styles
            .insert(TextStyle::Body, FontId::proportional(15.));
        style
            .text_styles
            .insert(TextStyle::Button, FontId::proportional(14.));
        ctx.set_global_style(style);
        let mut notice = String::new();
        let cfg = settings::location()
            .and_then(|path| {
                if path.try_exists()? {
                    Settings::read(&path)
                } else {
                    Ok(Settings::default())
                }
            })
            .unwrap_or_else(|e| {
                notice = format!("Настройки не загружены: {e}");
                Settings::default()
            });
        Self {
            engine: Engine::new(&cfg),
            cfg,
            shell: Shell::start(ctx.clone()),
            tray: false,
            prefs: false,
            notice,
            hotkeys: true,
            dirty: None,
        }
    }
    fn persist(&mut self) {
        if let Err(e) = settings::location().and_then(|path| self.cfg.save(&path)) {
            self.notice = format!("Ошибка сохранения: {e}");
        }
        self.dirty = None;
    }
    fn preferences(&mut self, ctx: &Context, mode: &mut Mode) {
        Window::new("Настройки")
            .open(&mut self.prefs)
            .collapsible(false)
            .resizable(false)
            .default_width(395.)
            .show(ctx, |ui| {
                settings_controls(ui, &mut self.cfg, &mut self.notice, self.hotkeys, mode);
            });
    }
}
fn settings_controls(
    ui: &mut Ui,
    cfg: &mut Settings,
    notice: &mut String,
    hotkeys: bool,
    mode: &mut Mode,
) {
    ui.label(label("УПРАВЛЕНИЕ"));
    ui.label("Ctrl + Alt + M     Начать / остановить передачу");
    ui.label("Ctrl + Alt + V      Включить / выключить голос");
    if !hotkeys {
        ui.colored_label(RED, "Часть клавиш занята другой программой.");
    }
    ui.separator();
    if ui
        .button("Игровой баланс  •  85 / 20 / 75")
        .on_hover_text("Голос 85%, себе 20%, другим 75%, приглушение включено")
        .clicked()
    {
        cfg.level = 85;
        cfg.duck = true;
        for t in &mut cfg.tracks {
            t.local = 20;
            t.send = 75;
        }
        *notice = "Игровой баланс применён".into();
    }
    ui.separator();
    ui.label(label("ПЕРЕНОС НАСТРОЕК"));
    ui.horizontal(|ui| {
        if ui.button("Экспорт").clicked()
            && let Some(file) = rfd::FileDialog::new()
                .set_file_name("AudioBridge.json")
                .save_file()
        {
            *notice = match cfg.save(&file) {
                Ok(()) => "Настройки экспортированы".into(),
                Err(e) => e.to_string(),
            };
        }
        if ui.button("Импорт").clicked()
            && let Some(file) = rfd::FileDialog::new()
                .add_filter("AudioBridge", &["json"])
                .pick_file()
        {
            match Settings::read(&file) {
                Ok(imported) => {
                    *cfg = imported;
                    *mode = Mode::Idle;
                    *notice = "Настройки загружены. Проверьте микрофон.".into();
                }
                Err(e) => *notice = e.to_string(),
            }
        }
    });
    ui.label("Файл содержит пути приложений и ID микрофона.");
    ui.separator();
    ui.label(
        "В Windows оставьте приложениям обычный выход. В игре выберите микрофон CABLE Output.",
    );
    if ui.button("Открыть микшер Windows").clicked()
        && let Err(e) = std::process::Command::new("explorer.exe")
            .arg("ms-settings:apps-volume")
            .spawn()
    {
        *notice = e.to_string();
    }
}
impl App {
    fn channels(&mut self, ui: &mut Ui, c: &Catalog) {
        ui.label(label("МИКРОФОН"));
        card(ui, |ui| {
            ui.horizontal(|ui| {
                let mic = c
                    .mics
                    .iter()
                    .find(|(id, _)| id == &self.cfg.mic)
                    .map(|(_, n)| n.as_str())
                    .unwrap_or("Выбрать микрофон");
                ComboBox::from_id_salt("mic")
                    .width(ui.available_width() - 54.)
                    .truncate()
                    .selected_text(mic)
                    .show_ui(ui, |ui| {
                        for (id, name) in &c.mics {
                            if ui
                                .selectable_value(&mut self.cfg.mic, id.clone(), name)
                                .clicked()
                            {
                                self.cfg.voice = true;
                            }
                        }
                    });
                toggle(ui, &mut self.cfg.voice);
            });
            gain(ui, "Голос", &mut self.cfg.level, 0);
            ui.checkbox(&mut self.cfg.duck, "Приглушать музыку во время речи");
        });
        ui.add_space(6.);
        ui.horizontal(|ui| {
            ui.label(label("ПРИЛОЖЕНИЯ"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.menu_button(RichText::new("+  Добавить").color(MINT), |ui| {
                    let mut empty = true;
                    for (path, &vol) in &c.apps {
                        if self.cfg.tracks.iter().any(|t| t.path == *path) {
                            continue;
                        }
                        empty = false;
                        if ui
                            .button(settings::name(path))
                            .on_hover_text(path)
                            .clicked()
                        {
                            self.cfg.tracks.push(Track {
                                path: path.clone(),
                                enabled: true,
                                local: vol.max(5),
                                send: 70,
                            });
                            ui.close();
                        }
                    }
                    if empty {
                        ui.label("Включите звук в приложении");
                    }
                });
            });
        });
        if self.cfg.tracks.is_empty() {
            card(ui, |ui| {
                ui.add_space(9.);
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new("Включите музыку или видео")
                            .size(17.)
                            .strong(),
                    );
                    ui.colored_label(SOFT, "Затем выберите источник в меню «Добавить»");
                });
                ui.add_space(9.);
            });
        }
        let mut remove = None;
        for (i, t) in self.cfg.tracks.iter_mut().enumerate() {
            ui.push_id(i, |ui| {
                card(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.allocate_ui_with_layout(
                            vec2(ui.available_width() - 103., 26.),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                ui.set_min_width(ui.available_width());
                                ui.add(
                                    Label::new(RichText::new(t.name()).strong().size(17.))
                                        .truncate(),
                                )
                                .on_hover_text(&t.path);
                            },
                        );
                        toggle(ui, &mut t.enabled);
                        if ui.button("×").on_hover_text("Убрать").clicked() {
                            remove = Some(i);
                        }
                    });
                    if !c.apps.contains_key(&t.path) {
                        ui.colored_label(SOFT, "Ждём запуска приложения");
                    }
                    gain(ui, "Для себя", &mut t.local, 5);
                    gain(ui, "Для других", &mut t.send, 0);
                })
            });
        }
        if let Some(i) = remove {
            self.cfg.tracks.remove(i);
        }
        if !self.cfg.tracks.is_empty() {
            ui.label(
                RichText::new("Минимум для себя — 5%. При нуле Windows отключает и захват.")
                    .size(13.)
                    .color(SOFT),
            );
        }
    }
}
impl egui_software_backend::App for App {
    fn ui(&mut self, root: &mut Ui, _: &mut egui_software_backend::SoftwareBackend) {
        let ctx = &root.ctx().clone();
        let (c, before, peak, ready, waiting, playing, error) = {
            let s = self.engine.state.lock().unwrap();
            (
                s.catalog.clone(),
                s.mode,
                s.peak,
                s.ready,
                s.waiting,
                s.playing,
                s.error.clone(),
            )
        };
        let mut mode = before;
        let old = self.cfg.clone();
        for a in self.shell.rx.try_iter() {
            match a {
                Action::Tray => self.tray = true,
                Action::NoTray => self.tray = false,
                Action::Unavailable => self.hotkeys = false,
                Action::Toggle => {
                    mode = if mode == Mode::Idle {
                        Mode::Live
                    } else {
                        Mode::Idle
                    }
                }
                Action::Mic => self.cfg.voice = !self.cfg.voice,
            }
        }
        if self.prefs {
            self.preferences(ctx, &mut mode);
        }
        let enabled = self.cfg.voice || self.cfg.tracks.iter().any(|t| t.enabled);
        let status = match before {
            Mode::Idle => "Остановлено",
            _ if waiting => "Ждём приложение",
            _ if !ready => "Подключение",
            Mode::Live => "В эфире",
            Mode::Test if playing => "Прослушивание",
            Mode::Test => "Запись теста",
        };
        Panel::top("head")
            .show_separator_line(false)
            .frame(
                Frame::new()
                    .fill(BG)
                    .inner_margin(Margin::symmetric(22, 18)),
            )
            .show_inside(root, |ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(26., 28.), Sense::hover());
                    for (i, h) in [9., 19., 27., 15., 7.].iter().enumerate() {
                        ui.painter().rect_filled(
                            Rect::from_center_size(
                                pos2(r.left() + 2. + 5. * i as f32, r.center().y),
                                vec2(3., *h),
                            ),
                            2.,
                            MINT,
                        );
                    }
                    ui.label(RichText::new("AudioBridge").strong().size(23.));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("Настройки").clicked() {
                            self.prefs = true;
                        }
                        if self.tray && ui.button("В трей").clicked() {
                            shell::show(false);
                        }
                    });
                });
            });
        Panel::bottom("out")
            .show_separator_line(false)
            .frame(
                Frame::new()
                    .fill(PANEL)
                    .inner_margin(Margin::symmetric(22, 17)),
            )
            .show_inside(root, |ui| {
                ui.horizontal(|ui| {
                    ui.label(label("CABLE OUTPUT"));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let color = if ready { MINT } else { SOFT };
                        ui.colored_label(color, status);
                        let (dot, _) = ui.allocate_exact_size(vec2(8., 8.), Sense::hover());
                        ui.painter().circle_filled(dot.center(), 4., color);
                    });
                });
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 9.), Sense::hover());
                for i in 0..48 {
                    let step = r.width() / 48.;
                    let x = r.left() + step * i as f32;
                    let col = if peak.sqrt() * 48. <= i as f32 {
                        Color32::from_rgb(52, 61, 74)
                    } else if i >= 44 {
                        RED
                    } else {
                        MINT
                    };
                    ui.painter().rect_filled(
                        Rect::from_min_size(pos2(x, r.top()), vec2(step - 3., 9.)),
                        2.,
                        col,
                    );
                }
                if !error.is_empty() {
                    ui.colored_label(RED, error);
                } else if !c.warning.is_empty() {
                    ui.colored_label(RED, &c.warning);
                } else if !self.notice.is_empty() {
                    ui.label(&self.notice);
                } else {
                    ui.colored_label(
                        SOFT,
                        match before {
                            Mode::Test => "Тест 4 секунды • без передачи в кабель",
                            Mode::Live if peak < 0.0001 => {
                                "Нет сигнала • проверьте воспроизведение"
                            }
                            _ => "В игре или Discord выберите микрофон CABLE Output",
                        },
                    );
                }
                ui.horizontal(|ui| {
                    let can = enabled && c.warning.is_empty() && !c.cable.is_empty();
                    let width = ui.available_width();
                    ui.add_enabled_ui(can && before == Mode::Idle, |ui| {
                        if ui
                            .add_sized(
                                [width * 0.36, 42.],
                                Button::new("Тест • 4 сек").corner_radius(10),
                            )
                            .on_hover_text("Записать и прослушать микс без передачи")
                            .clicked()
                        {
                            mode = Mode::Test;
                        }
                    });
                    ui.add_enabled_ui(can || before != Mode::Idle, |ui| {
                        let (text, color) = if before == Mode::Idle {
                            ("Начать передачу", MINT)
                        } else {
                            ("Остановить", RED)
                        };
                        if ui
                            .add_sized(
                                [ui.available_width(), 42.],
                                Button::new(RichText::new(text).color(BG).strong().size(16.))
                                    .fill(color)
                                    .corner_radius(10),
                            )
                            .clicked()
                        {
                            mode = if before == Mode::Idle {
                                Mode::Live
                            } else {
                                Mode::Idle
                            };
                        }
                    });
                });
            });
        CentralPanel::default()
            .frame(Frame::new().fill(BG).inner_margin(Margin::symmetric(22, 6)))
            .show_inside(root, |ui| {
                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.channels(ui, &c));
            });
        if !self.cfg.voice && !self.cfg.tracks.iter().any(|t| t.enabled) {
            mode = Mode::Idle;
        }
        if old != self.cfg {
            self.dirty = Some(Instant::now());
        }
        if old != self.cfg || mode != before {
            self.engine.update(&self.cfg, mode);
        }
        if self
            .dirty
            .is_some_and(|t| t.elapsed() > Duration::from_millis(450))
        {
            self.persist();
        }
        self.shell.set_active(before != Mode::Idle);
    }
}
impl Drop for App {
    fn drop(&mut self) {
        if self.dirty.is_some() {
            self.persist();
        }
    }
}
