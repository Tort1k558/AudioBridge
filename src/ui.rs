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
            vec2(120., 24.),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.set_min_width(120.);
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
    avatar: TextureHandle,
    shell: Shell,
    tray: bool,
    prefs: bool,
    picking: bool,
    search: String,
    notice: String,
    hotkeys: bool,
    dirty: Option<Instant>,
}
impl App {
    pub fn new(ctx: &Context) -> Self {
        let mut style = (*ctx.global_style()).clone();
        style.visuals = Visuals::dark();
        style.animation_time = 0.1;
        style.spacing.scroll = egui::style::ScrollStyle::solid();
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
            avatar: ctx.load_texture(
                "avatar",
                ColorImage::from_rgba_unmultiplied([64, 64], crate::AVATAR),
                TextureOptions::LINEAR,
            ),
            cfg,
            shell: Shell::start(ctx.clone()),
            tray: false,
            prefs: false,
            picking: false,
            search: String::new(),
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
    ui.collapsing("Как передать музыку в игру?",|ui|{
 ui.label("1. Запустите музыку и выберите приложение на главном экране.");
 ui.label("2. Чтобы говорить одновременно, включите «Мой голос» и выберите свой микрофон.");
 ui.label("3. Нажмите «Передавать звук». В игре оставьте «По умолчанию». После остановки вернём ваш микрофон.");
 ui.label("Если игра уже запущена и не переключилась, выберите в ней CABLE Output вручную.");
 });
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
        "Для воспроизведения оставьте наушники или динамики. Не направляйте музыку напрямую в CABLE Input.",
    );
    if ui.button("Открыть микшер Windows").clicked()
        && let Err(e) = std::process::Command::new("explorer.exe")
            .arg("ms-settings:apps-volume")
            .spawn()
    {
        *notice = e.to_string();
    }
}
fn title(path: &str) -> String {
    let raw = settings::name(path);
    match raw.to_ascii_lowercase().as_str() {
        "chrome" => "Google Chrome".into(),
        "msedge" => "Microsoft Edge".into(),
        "firefox" => "Firefox".into(),
        "yandexmusic" | "yandex music" | "яндекс музыка" => "Яндекс Музыка".into(),
        "browser" if path.to_lowercase().contains("yandex") => "Яндекс Браузер".into(),
        "telegram" => "Telegram".into(),
        "discord" => "Discord".into(),
        "steam" => "Steam".into(),
        "vlc" => "VLC".into(),
        "spotify" => "Spotify".into(),
        _ => raw.to_owned(),
    }
}
impl App {
    fn picker(&mut self, ui: &mut Ui, c: &Catalog) {
        let mut items: Vec<_> = c
            .windows
            .iter()
            .chain(c.apps.keys().filter(|p| !c.windows.contains(*p)))
            .filter(|p| !self.cfg.tracks.iter().any(|t| t.path == **p))
            .map(|p| (p, title(p)))
            .collect();
        items.sort_by_cached_key(|(p, n)| {
            (
                !c.active.contains(*p),
                !c.apps.contains_key(*p),
                n.to_lowercase(),
                p.to_string(),
            )
        });
        card(ui, |ui| {
            ui.add(
                TextEdit::singleline(&mut self.search)
                    .hint_text("Найти приложение")
                    .desired_width(f32::INFINITY)
                    .margin(Margin::symmetric(10, 8)),
            );
            let filter = self.search.trim().to_lowercase();
            items.retain(|(path, n)| {
                n.to_lowercase().contains(&filter)
                    || settings::name(path).to_lowercase().contains(&filter)
            });
            if items.is_empty() {
                ui.colored_label(
                    SOFT,
                    "Откройте приложение и включите в нём звук. Список обновится сам.",
                );
            }
            let mut selected = None;
            ScrollArea::vertical()
                .id_salt("picker")
                .max_height(202.)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 5.;
                    for (path, name) in items {
                        let live = c.active.contains(path);
                        let (rect, response) =
                            ui.allocate_exact_size(vec2(ui.available_width(), 45.), Sense::click());
                        let response = response
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .on_hover_text(path);
                        let painter = ui.painter();
                        painter.rect_filled(
                            rect,
                            9.,
                            if response.hovered() {
                                Color32::from_rgb(50, 66, 79)
                            } else {
                                Color32::from_rgb(34, 41, 53)
                            },
                        );
                        let pos = rect.left_center();
                        painter.circle_filled(
                            pos + vec2(21., 0.),
                            12.,
                            if live {
                                MINT
                            } else {
                                Color32::from_rgb(59, 71, 90)
                            },
                        );
                        painter.text(
                            pos + vec2(21., 0.),
                            Align2::CENTER_CENTER,
                            name.chars()
                                .next()
                                .unwrap_or('?')
                                .to_uppercase()
                                .to_string(),
                            FontId::proportional(14.),
                            if live { BG } else { Color32::WHITE },
                        );
                        painter
                            .with_clip_rect(
                                rect.intersect(ui.clip_rect()).intersect(Rect::from_min_max(
                                    rect.min,
                                    rect.max - vec2(120., 0.),
                                )),
                            )
                            .text(
                                pos + vec2(44., 0.),
                                Align2::LEFT_CENTER,
                                name,
                                FontId::proportional(16.),
                                Color32::WHITE,
                            );
                        painter.text(
                            rect.right_center() - vec2(14., 0.),
                            Align2::RIGHT_CENTER,
                            if live {
                                "Активно"
                            } else {
                                "Выбрать"
                            },
                            FontId::proportional(14.),
                            if live { MINT } else { SOFT },
                        );
                        if response.clicked() {
                            selected = Some(path.clone());
                        }
                    }
                });
            if let Some(path) = selected {
                let local = c.apps.get(&path).copied().unwrap_or(100).max(5);
                self.cfg.tracks.push(Track {
                    path,
                    enabled: true,
                    local,
                    send: 70,
                });
                self.search.clear();
                self.picking = false;
            }
        });
    }
    fn channels(&mut self, ui: &mut Ui, c: &Catalog) {
        let empty = self.cfg.tracks.is_empty();
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(if empty {
                    "Что передавать?"
                } else {
                    "Звук приложений"
                })
                .size(21.)
                .strong(),
            );
            if !empty {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .button(
                            RichText::new(if self.picking {
                                "Готово"
                            } else {
                                "+ Ещё приложение"
                            })
                            .color(MINT),
                        )
                        .clicked()
                    {
                        self.picking = !self.picking;
                        self.search.clear();
                    }
                });
            }
        });
        if empty {
            ui.colored_label(SOFT, "Выберите приложение и нажмите «Передавать звук».");
        }
        if empty || self.picking {
            self.picker(ui, c);
        }
        let mut remove = None;
        for (i, t) in self.cfg.tracks.iter_mut().enumerate() {
            ui.push_id(t.path.clone(), |ui| {
                card(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.allocate_ui_with_layout(
                            vec2(ui.available_width() - 104., 28.),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                ui.set_min_width(ui.available_width());
                                ui.add(
                                    Label::new(RichText::new(title(&t.path)).size(18.).strong())
                                        .truncate(),
                                )
                                .on_hover_text(&t.path);
                            },
                        );
                        toggle(ui, &mut t.enabled);
                        if ui.button("×").on_hover_text("Убрать приложение").clicked()
                        {
                            remove = Some(i);
                        }
                    });
                    if t.enabled && !c.active.contains(&t.path) {
                        ui.colored_label(
                            SOFT,
                            if c.windows.contains(&t.path) || c.apps.contains_key(&t.path) {
                                "Включите воспроизведение в приложении."
                            } else {
                                "Откройте приложение — подключим его автоматически."
                            },
                        );
                    }
                    ui.add_enabled_ui(t.enabled, |ui| {
                        gain(ui, "Слышу я", &mut t.local, 5);
                        gain(ui, "Слышат друзья", &mut t.send, 0);
                    });
                })
            });
        }
        if let Some(i) = remove {
            self.cfg.tracks.remove(i);
        }
        ui.add_space(2.);
        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Мой голос").size(17.).strong());
                if !self.cfg.voice {
                    ui.colored_label(SOFT, "Не передаётся");
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    toggle(ui, &mut self.cfg.voice)
                });
            });
            if self.cfg.voice {
                let mic = c
                    .mics
                    .iter()
                    .find(|(id, _)| id == &self.cfg.mic)
                    .map(|(_, n)| n.as_str())
                    .unwrap_or("Выберите микрофон");
                ComboBox::from_id_salt("mic")
                    .width(ui.available_width())
                    .truncate()
                    .selected_text(mic)
                    .show_ui(ui, |ui| {
                        for (id, name) in &c.mics {
                            ui.selectable_value(&mut self.cfg.mic, id.clone(), name);
                        }
                    });
                gain(ui, "Голос", &mut self.cfg.level, 0);
                ui.checkbox(&mut self.cfg.duck, "Приглушать музыку во время речи");
            }
        });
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
            Mode::Idle if !enabled => "Выберите источник",
            Mode::Idle if self.cfg.voice && !c.mics.iter().any(|(id, _)| id == &self.cfg.mic) => {
                "Выберите микрофон"
            }
            Mode::Idle if c.warning.is_empty() && !c.input.is_empty() => "Готово",
            Mode::Idle => "Нужна настройка",
            _ if waiting => "Ждём приложение",
            _ if !ready => "Подключение",
            Mode::Live if peak < 0.0001 => "Нет сигнала",
            Mode::Live => "Звук передаётся",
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
                    ui.add(
                        Image::new(&self.avatar)
                            .fit_to_exact_size(vec2(36., 36.))
                            .corner_radius(9),
                    );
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
                    ui.label(label("ЗВУК ДЛЯ СОБЕСЕДНИКОВ"));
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
                let valid_mic = !self.cfg.voice || c.mics.iter().any(|(id, _)| id == &self.cfg.mic);
                let can = enabled && valid_mic && c.warning.is_empty() && !c.cable.is_empty();
                if !c.warning.is_empty() {
                    ui.colored_label(RED, &c.warning);
                    let (action, url) = if c.input.is_empty() || c.cable.is_empty() {
                        ("Установить VB-CABLE", "https://vb-audio.com/Cable/")
                    } else if c.output == c.cable {
                        ("Выбрать наушники", "ms-settings:sound")
                    } else {
                        ("Открыть микшер Windows", "ms-settings:apps-volume")
                    };
                    if ui.button(action).clicked()
                        && let Err(e) = std::process::Command::new("explorer.exe").arg(url).spawn()
                    {
                        self.notice = e.to_string();
                    }
                } else if before != Mode::Test {
                    ui.add_enabled(
                        before == Mode::Idle,
                        Checkbox::new(
                            &mut self.cfg.auto_input,
                            "Временно сделать CABLE Output микрофоном Windows",
                        ),
                    )
                    .on_hover_text("При остановке вернём прежний микрофон. Динамики не меняются.");
                }
                if !error.is_empty() {
                    ui.colored_label(RED, error);
                } else if !valid_mic {
                    ui.colored_label(RED, "Выберите микрофон или отключите «Мой голос».");
                } else if !self.notice.is_empty() {
                    ui.label(&self.notice);
                } else if c.warning.is_empty() {
                    let hint = match before {
                        Mode::Test if playing => {
                            "Сейчас вы слышите запись. В чат ничего не отправляется."
                        }
                        Mode::Test => "Записываем 4 секунды. Затем вы услышите результат.",
                        Mode::Live if waiting => "Включите звук в выбранном приложении.",
                        Mode::Live if ready && peak < 0.0001 => {
                            "Тишина. Проверьте воспроизведение и громкость."
                        }
                        Mode::Live => "Если вас не слышно, выберите в игре микрофон CABLE Output.",
                        Mode::Idle if c.default_input => {
                            "CABLE Output уже выбран в Windows. В игре оставьте «По умолчанию»."
                        }
                        Mode::Idle if self.cfg.auto_input => {
                            "В игре оставьте «По умолчанию». После остановки вернём ваш микрофон."
                        }
                        Mode::Idle => "В игре или Discord выберите микрофон CABLE Output.",
                    };
                    ui.label(RichText::new(hint).color(SOFT).size(14.));
                }
                ui.horizontal(|ui| {
                    let width = ui.available_width();
                    ui.add_enabled_ui(can && before == Mode::Idle, |ui| {
                        if ui
                            .add_sized(
                                [width * 0.36, 42.],
                                Button::new("Проверить звук").corner_radius(10),
                            )
                            .on_hover_text("Записать и прослушать микс без передачи")
                            .clicked()
                        {
                            mode = Mode::Test;
                        }
                    });
                    ui.add_enabled_ui(can || before != Mode::Idle, |ui| {
                        let (text, color) = if before == Mode::Idle {
                            ("Передавать звук", MINT)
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
        if mode != before {
            self.notice.clear();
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
