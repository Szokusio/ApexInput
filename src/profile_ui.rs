use crate::{
    i18n::{Language, tr},
    input::Axis,
    profile::Bank,
    profiles::Profiles,
    theme::{accent, card, muted, primary, warning},
};
use eframe::egui::{self, RichText, Ui};
use std::path::Path;

#[derive(Default, PartialEq)]
enum Action {
    #[default]
    None,
    Create,
    Edit,
    Delete,
}

#[derive(Default)]
pub struct Panel {
    action: Action,
    name: String,
    game: String,
    process: String,
    app_id: String,
    path: String,
    message: Option<Result<&'static str, String>>,
}

impl Panel {
    pub fn blocked(&mut self) {
        self.message=Some(Err(tr("Ustaw kierownicę na środku i zwolnij pedały oraz przyciski w obu profilach. Spróbuj ponownie.","Center steering and release pedals and buttons in both profiles. Try again.").into()));
    }
    pub fn show(&mut self, ui: &mut Ui, bank: &mut Bank, axes: &[Axis]) -> bool {
        let mut changed = false;
        card(ui, |ui| {
            ui.heading(tr("Profile urządzenia", "Device profiles"));
            ui.colored_label(muted(),tr("Wybierz profil przed uruchomieniem gry. Zmiany zapisują się w aktywnym profilu.", "Choose a profile before starting a game. Changes are saved to the active profile."));
            let mut selected = bank.index();
            for (i, p) in bank.entries().iter().enumerate() {
                ui.horizontal_wrapped(|ui| {
                    ui.selectable_value(&mut selected, i, RichText::new(&p.name).strong());
                    if !p.game.is_empty() {
                        ui.colored_label(muted(), &p.game);
                    }
                    if !p.process.is_empty() {
                        ui.monospace(&p.process);
                    }
                    if let Some(id) = p.app_id {
                        ui.monospace(format!("Steam {id}"));
                    }
                    if i == bank.index() {
                        ui.colored_label(accent(), tr("Aktywny", "Active"));
                    }
                });
            }
            if selected != bank.index() {
                bank.activate(selected);
                self.action = Action::None;
                self.message = None;
                changed = true;
            }
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                if ui.add(primary(tr("Nowy profil", "New profile"))).clicked() {
                    self.action = Action::Create;
                    self.name.clear();
                    self.game.clear();
                    self.process.clear();
                    self.app_id.clear();
                    self.message = None;
                }
                if ui.button(tr("Edytuj", "Edit")).clicked() {
                    self.action = Action::Edit;
                    self.name.clone_from(&bank.current().name);
                    self.game.clone_from(&bank.current().game);
                    self.process.clone_from(&bank.current().process);
                    self.app_id = bank
                        .current()
                        .app_id
                        .map(|n| n.to_string())
                        .unwrap_or_default();
                    self.message = None;
                }
                if ui
                    .add_enabled(
                        bank.entries().len() > 1,
                        egui::Button::new(tr("Usuń", "Delete")),
                    )
                    .clicked()
                {
                    self.action = Action::Delete;
                    self.message = None;
                }
            });
            match self.action {
                Action::None => {}
                Action::Create | Action::Edit => {
                    if self.action == Action::Create {
                        ui.label(tr(
                            "Nowy profil skopiuje bieżącą kalibrację i ustawienia osi.",
                            "The new profile will copy your current calibration and axis settings.",
                        ));
                    }
                    ui.label(tr("Nazwa profilu", "Profile name"));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.name)
                            .char_limit(80)
                            .desired_width(330.),
                    );
                    ui.label(tr("Gra (opcjonalnie)", "Game (optional)"));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.game)
                            .char_limit(80)
                            .desired_width(330.),
                    );
                    ui.label(tr(
                        "Proces lub argument (np. game.exe)",
                        "Executable or argument (e.g. game.exe)",
                    ));
                    ui.text_edit_singleline(&mut self.process);
                    ui.label("Steam AppID");
                    ui.text_edit_singleline(&mut self.app_id);
                    ui.horizontal(|ui| {
                        if ui.add(primary(tr("Zapisz", "Save"))).clicked() {
                            let app_id = self.app_id.trim().parse::<u32>().ok().filter(|n| *n > 0);
                            if app_id.is_none() && !self.app_id.trim().is_empty() {
                                self.message = Some(Err(tr(
                                    "Nieprawidłowy Steam AppID",
                                    "Invalid Steam AppID",
                                )
                                .into()));
                                return;
                            }
                            let result = if self.action == Action::Create {
                                bank.create(&self.name, &self.game)
                            } else {
                                bank.rename(&self.name, &self.game)
                            };
                            match result {
                                Ok(()) => {
                                    bank.associate(&self.process, app_id);
                                    changed = true;
                                    self.action = Action::None;
                                    self.message = None;
                                }
                                Err(e) => self.message = Some(Err(e)),
                            }
                        }
                        self.cancel(ui);
                    });
                }
                Action::Delete => {
                    ui.colored_label(
                        warning(),
                        localized!(
                            "Usunąć profil „{}” z tego urządzenia?",
                            "Delete profile “{}” from this device?",
                            bank.current().name
                        ),
                    );
                    ui.horizontal(|ui| {
                        if ui
                            .button(tr("Potwierdź usunięcie", "Confirm deletion"))
                            .clicked()
                        {
                            bank.delete();
                            changed = true;
                            self.action = Action::None;
                        }
                        self.cancel(ui);
                    });
                }
            }
        });
        ui.add_space(6.);
        card(ui, |ui| {
            ui.heading(tr("Import i eksport JSON", "JSON import and export"));
            ui.colored_label(muted(),tr("Podaj ścieżkę pliku. Import tworzy osobny profil. Eksport wymaga nowej nazwy pliku.", "Enter a file path. Import creates a separate profile. Export requires a new file name."));
            if ui
                .add(
                    egui::TextEdit::singleline(&mut self.path)
                        .desired_width(f32::INFINITY)
                        .hint_text("/home/.../wheel.json"),
                )
                .changed()
            {
                self.message = None;
            }
            let path = Path::new(self.path.trim());
            ui.horizontal_wrapped(|ui| {
                ui.add_enabled_ui(!self.path.trim().is_empty(), |ui| {
                    if ui.button(tr("Importuj", "Import")).clicked() {
                        let result = bank.import(path, axes);
                        if result.is_ok() {
                            changed = true;
                            self.action = Action::None;
                        }
                        self.message =
                            Some(result.map(|_| tr("Zaimportowano profil.", "Profile imported.")));
                    }
                    if ui
                        .button(tr("Eksportuj aktywny profil", "Export active profile"))
                        .clicked()
                    {
                        self.message = Some(
                            bank.current()
                                .export(path)
                                .map(|_| tr("Wyeksportowano profil.", "Profile exported.")),
                        );
                    }
                });
            });
        });
        if let Some(message) = &self.message {
            match message {
                Ok(msg) => ui.colored_label(accent(), *msg),
                Err(e) => ui.colored_label(warning(), e),
            };
        }
        changed
    }

    fn cancel(&mut self, ui: &mut Ui) {
        if ui.button(tr("Anuluj", "Cancel")).clicked() {
            self.action = Action::None;
            self.message = None;
        }
    }
}

pub fn preferences(ui: &mut Ui, profiles: &mut Profiles) {
    ui.heading(tr("Ustawienia", "Settings"));
    card(ui, |ui| {
        ui.strong("Język / Language");
        let mut language = profiles.language();
        ui.horizontal(|ui| {
            ui.selectable_value(&mut language, Language::Pl, "Polski");
            ui.selectable_value(&mut language, Language::En, "English");
        });
        if language != profiles.language() {
            profiles.set_language(language);
            ui.ctx().request_repaint();
        }
        ui.separator();
        ui.strong(tr("Plik ustawień i profili", "Settings and profiles file"));
        if let Some(path) = profiles.path() {
            ui.monospace(path.display().to_string());
        }
        ui.colored_label(muted(),tr("Program przywraca ostatni aktywny profil każdego interfejsu. Offset adaptacyjny jest obliczany od nowa.", "The last active profile is restored for each interface. The adaptive offset is learned again."));
    });
}

pub fn about(ui: &mut Ui) {
    ui.heading(tr("O programie", "About"));
    card(ui, |ui| {
        ui.label(RichText::new(crate::TITLE).color(accent()).size(22.));
        ui.label(localized!(
            "Wersja {} Stable  ·  Autor {}",
            "Version {} Stable  ·  Author {}",
            env!("CARGO_PKG_VERSION"),
            env!("CARGO_PKG_AUTHORS")
        ));
        ui.label("ApexInput · Linux");
        crate::license_notice(ui);
        let credits = tr("Źródła zdjęć i licencje", "Photo credits and licenses");
        ui.collapsing(credits, |ui| {
            ui.label(tr(
                "Maskowane zdjęcia z nakładką zachowują licencje oryginałów.",
                "Masked photos with live controls retain the original licenses.",
            ));
            for row in include_str!("../assets/pads/credits.txt").lines() {
                let mut parts = row.split('|');
                if let (Some(model), Some(author), Some(url), Some(license), Some(link)) = (
                    parts.next(),
                    parts.next(),
                    parts.next(),
                    parts.next(),
                    parts.next(),
                ) {
                    ui.horizontal_wrapped(|ui| {
                        ui.hyperlink_to(model, url);
                        ui.label(author);
                        ui.hyperlink_to(license, link);
                    });
                }
            }
        });
        ui.label("Linux   ·   Wayland   ·   evdev   →   uinput");
        ui.separator();
        ui.label(tr(
            "Kalibracja osi, profile gier i łączenie urządzeń USB w jedną wirtualną kierownicę.",
            "Axis calibration, game profiles and multiple USB devices combined into one virtual wheel.",
        ));
        ui.add_space(6.);
        ui.colored_label(muted(),tr("Profile są przechowywane lokalnie. Aplikacja nie zmienia oprogramowania kierownicy.","Profiles are stored locally. The application leaves wheel firmware unchanged."));
        ui.separator();
        ui.strong(tr("Skróty", "Shortcuts"));
        ui.monospace("--show   ·   --list   ·   --check-idle /dev/input/eventN");
        ui.label(tr(
            "Test spoczynku działa przez 10 sekund bez zapisu i bez uinput.",
            "The 10-second idle preview runs without saving or enabling uinput.",
        ));
    });
}

pub fn reset_axes(ui: &mut Ui, bank: &mut Bank, axes: &[Axis], active: bool) -> bool {
    let mut reset = false;
    let hint = tr(
        "Usuwa kalibrację, filtry i powiązania tylko z bieżącego profilu. Zatrzymaj wyjście i ustaw osie neutralnie.",
        "Clears calibration, filters and links for this profile only. Stop output and center all controls.",
    );
    ui.collapsing(
        tr(
            "Przywróć ustawienia osi i przycisków",
            "Reset axes and buttons",
        ),
        |ui| {
            ui.label(hint);
            let button = egui::Button::new(tr("Potwierdź przywrócenie", "Confirm reset"));
            if ui.add_enabled(!active, button).clicked() {
                use crate::stabilization::{Config, Preset};
                let mut defaults = crate::settings::Settings::new(axes);
                defaults.stabilization = Config::preset(Preset::Balanced, bank.test_device);
                defaults.revision = bank.current().settings.revision.wrapping_add(1);
                *bank.settings_mut() = defaults;
                reset = true;
            }
        },
    );
    reset
}
