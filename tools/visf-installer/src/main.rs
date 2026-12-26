mod cjk;
mod install;
mod report;
#[cfg(test)]
mod tests;

use eframe::egui::{self, Color32, RichText};
use install::{Job, detect};
use std::{
    env, fs,
    path::PathBuf,
    sync::mpsc::{self, Receiver, TryRecvError},
    time::Duration,
};
use visf_locales::Language;

const MINT: Color32 = Color32::from_rgb(99, 226, 193);
const BG: Color32 = Color32::from_rgb(18, 23, 31);
const CARD: Color32 = Color32::from_rgb(30, 38, 50);

fn main() -> eframe::Result {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([680., 700.])
            .with_min_inner_size([540., 480.]),
        ..Default::default()
    };
    eframe::run_native(
        &format!("VISF-PengVIn Installer v{}", env!("CARGO_PKG_VERSION")),
        opts,
        Box::new(|cc| {
            let home = env::var_os("HOME")
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .ok_or("Missing absolute HOME")?;
            let xdg = env::var_os("XDG_CONFIG_HOME").map(PathBuf::from);
            let job = Job {
                game: detect(&home, xdg.clone()).unwrap_or_default(),
                mods_root: install::detect_mods(&home, xdg),
                source: env::current_exe()?
                    .parent()
                    .ok_or("Missing executable directory")?
                    .to_owned(),
                selected: [true, false, false],
                language: Language::default(),
                cjk: cjk::Fonts::load(&cc.egui_ctx),
            };
            let mut visuals = egui::Visuals::dark();
            visuals.panel_fill = BG;
            visuals.override_text_color = Some(Color32::from_rgb(225, 232, 242));
            visuals.selection.bg_fill = Color32::from_rgb(25, 107, 101);
            visuals.selection.stroke.color = MINT;
            cc.egui_ctx.set_visuals(visuals);
            cc.egui_ctx.style_mut(|style| {
                for id in style.text_styles.values_mut() {
                    id.size += 2.;
                }
                style.spacing.icon_width = 17.;
            });
            Ok(Box::new(App {
                home,
                job,
                rx: None,
                lines: vec![],
                failed: false,
                font_command: fs::read_to_string("/etc/os-release")
                    .ok()
                    .and_then(|release| cjk::install_command(&release)),
                copied_until: 0.,
            }))
        }),
    )
}

enum Event {
    Line(String),
    Done(anyhow::Result<()>),
}
enum Action {
    Install,
    Report,
}
struct App {
    home: PathBuf,
    job: Job,
    rx: Option<Receiver<Event>>,
    lines: Vec<String>,
    failed: bool,
    font_command: Option<&'static str>,
    copied_until: f64,
}

impl App {
    fn font_hint(&mut self, ui: &mut egui::Ui) {
        if !self.job.cjk.missing(self.job.language) {
            return;
        }
        let Some(command) = self.font_command else {
            ui.small("Install Noto Sans CJK (noto-fonts-cjk) and restart the installer.");
            return;
        };
        ui.horizontal(|ui| {
            ui.small("CJK font");
            ui.label(RichText::new(command).monospace().size(13.));
            let now = ui.input(|i| i.time);
            let label = if now < self.copied_until {
                ui.ctx()
                    .request_repaint_after(Duration::from_secs_f64(self.copied_until - now));
                "Copied"
            } else {
                "Copy"
            };
            if ui.small_button(label).clicked() {
                ui.ctx().copy_text(command.to_owned());
                self.copied_until = now + 2.;
                ui.ctx().request_repaint();
            }
        });
    }

    fn start(&mut self, ctx: egui::Context, action: Action) {
        let job = self.job.clone();
        let home = self.home.clone();
        let (tx, rx) = mpsc::channel();
        self.lines.clear();
        self.failed = false;
        self.rx = Some(rx);
        let result = std::thread::Builder::new().spawn(move || {
            let mut log = |m: &str| {
                let _ = tx.send(Event::Line(m.to_owned()));
                ctx.request_repaint();
            };
            let result = match action {
                Action::Report => report::export(&job, &home, &mut log),
                Action::Install => job.run(&mut log),
            };
            let _ = tx.send(Event::Done(result));
            ctx.request_repaint();
        });
        if let Err(e) = result {
            self.finish(Err(e.into()));
        }
    }

    fn finish(&mut self, result: anyhow::Result<()>) {
        self.rx = None;
        self.failed = result.is_err();
        self.lines.push(match result {
            Ok(()) => self.job.text().installer_completed.to_owned(),
            Err(e) => format!("{e:#}"),
        });
    }

    fn poll(&mut self) {
        while let Some(rx) = &self.rx {
            match rx.try_recv() {
                Ok(Event::Line(line)) => self.lines.push(line),
                Ok(Event::Done(result)) => self.finish(result),
                Err(TryRecvError::Disconnected) => {
                    self.finish(Err(anyhow::anyhow!(self.job.text().installer_stopped)))
                }
                Err(TryRecvError::Empty) => break,
            }
        }
    }
}

fn card() -> egui::Frame {
    egui::Frame::new()
        .fill(CARD)
        .inner_margin(14)
        .corner_radius(10)
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll();
        let busy = self.rx.is_some();
        if busy {
            if ctx.input(|i| i.viewport().close_requested()) {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            }
            ctx.request_repaint_after(Duration::from_millis(200));
        }
        let ui_text = self.job.text();
        egui::TopBottomPanel::bottom("report")
            .frame(
                egui::Frame::new()
                    .fill(BG)
                    .inner_margin(egui::Margin::symmetric(22, 10)),
            )
            .show(ctx, |ui| {
                if ui
                    .add_enabled(
                        !busy,
                        egui::Button::new(ui_text.installer_export)
                            .min_size(egui::vec2(ui.available_width(), 36.)),
                    )
                    .on_hover_text(ui_text.installer_export_hint)
                    .clicked()
                {
                    self.start(ctx.clone(), Action::Report);
                }
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG).inner_margin(22))
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing = egui::vec2(10., 10.);
                ui.spacing_mut().button_padding = egui::vec2(12., 6.);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("VISF-PengVIn").size(25.).strong());
                    ui.label(RichText::new(ui_text.installer_title).size(18.).color(MINT));
                    ui.label(format!("v{}", env!("CARGO_PKG_VERSION")));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add_enabled_ui(!busy, |ui| {
                            egui::ComboBox::from_id_salt("language")
                                .selected_text(self.job.cjk.name(self.job.language))
                                .show_ui(ui, |ui| {
                                    for &language in Language::ALL {
                                        if ui
                                            .selectable_value(
                                                &mut self.job.language,
                                                language,
                                                self.job.cjk.name(language),
                                            )
                                            .changed()
                                        {
                                            self.copied_until = 0.;
                                        }
                                    }
                                });
                        });
                    });
                });
                self.font_hint(ui);
                egui::ScrollArea::vertical().id_salt("body").show(ui, |ui| {
                    ui.add_enabled_ui(!busy, |ui| {
                        card().show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.strong(ui_text.installer_game_folder);
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui.button(ui_text.installer_browse).clicked()
                                            && let Some(path) = rfd::FileDialog::new().pick_folder()
                                        {
                                            self.job.game = path;
                                        }
                                    },
                                );
                            });
                            let game = &self.job.game;
                            ui.label(
                                egui::RichText::new(if game.as_os_str().is_empty() {
                                    ui_text.installer_choose_game.to_string()
                                } else {
                                    game.display().to_string()
                                })
                                .monospace(),
                            );
                            ui.separator();
                            ui.horizontal(|ui| {
                                ui.strong(ui_text.installer_mod_folder);
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui.button(ui_text.installer_browse).clicked()
                                            && let Some(path) = rfd::FileDialog::new()
                                                .set_directory(&self.job.mods_root)
                                                .pick_folder()
                                        {
                                            self.job.mods_root = install::selected_root(path);
                                        }
                                        if self.job.installed() {
                                            ui.colored_label(
                                                MINT,
                                                ui_text.installer_installed_update,
                                            );
                                        } else {
                                            ui.label(ui_text.installer_new_install);
                                        }
                                    },
                                );
                            });
                            ui.monospace(self.job.target().display().to_string());
                        });
                        card().show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            let [install, pester, mandy] = &mut self.job.selected;
                            ui.checkbox(install, ui_text.installer_install_mod);
                            ui.checkbox(pester, ui_text.installer_patch_pester)
                                .on_hover_text("ttdb_ui.ttpf");
                            ui.checkbox(mandy, ui_text.installer_patch_mandy_texture)
                                .on_hover_text("ttdb_peds_1_3.ttpf");
                            ui.small(ui_text.installer_patch_notice);
                        });
                        ui.horizontal(|ui| {
                            let size = [ui.available_width(), 38.];
                            let button = egui::Button::new(
                                RichText::new(ui_text.installer_install_update)
                                    .strong()
                                    .color(BG),
                            )
                            .fill(MINT)
                            .min_size(size.into());
                            if ui.add_enabled(self.job.can_run(), button).clicked() {
                                self.start(ctx.clone(), Action::Install);
                            }
                        });
                    });
                    ui.horizontal(|ui| {
                        if busy {
                            ui.spinner();
                            ui.label(ui_text.installer_working);
                        } else if self.failed {
                            ui.colored_label(Color32::LIGHT_RED, ui_text.installer_error);
                        } else if self.lines.is_empty() {
                            ui.colored_label(MINT, ui_text.installer_ready);
                            ui.label(ui_text.installer_close_game);
                        } else {
                            ui.colored_label(MINT, ui_text.installer_done);
                        }
                    });
                    egui::ScrollArea::vertical()
                        .id_salt("log")
                        .max_height(90.)
                        .stick_to_bottom(true)
                        .show(ui, |ui| {
                            for line in &self.lines {
                                ui.add(
                                    egui::Label::new(RichText::new(line).monospace())
                                        .wrap()
                                        .selectable(true),
                                );
                            }
                        });
                });
            });
    }
}
