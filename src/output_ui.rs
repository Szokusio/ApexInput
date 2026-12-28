use crate::{
    i18n::tr,
    input::{Controller, Monitor},
    mapping::Role,
    output::{self, Status},
    settings::Settings,
    theme::{accent, card, muted, primary, warning},
};
use eframe::egui::{self, Ui};

pub fn status(ui: &mut Ui, current: &Status, monitor: &Monitor) {
    match current {
        Status::Off => {
            ui.colored_label(muted(), tr("Wyjście uinput wyłączone", "uinput output off"));
        }
        Status::Active {
            source,
            captured,
            skipped,
            ..
        } => {
            ui.colored_label(
                accent(),
                tr("Wirtualna kierownica aktywna", "Virtual Wheel Active"),
            );
            if !captured.is_empty() {
                ui.colored_label(
                    accent(),
                    tr("Tryb wyłączny aktywny", "Exclusive Mode Active"),
                );
                ui.colored_label(
                    accent(),
                    tr("Przechwycono wejście fizyczne", "Physical Input Captured"),
                );
                for path in captured {
                    ui.monospace(path);
                }
                if !skipped.is_empty() {
                    ui.collapsing(tr("Pominięte interfejsy", "Skipped interfaces"), |ui| {
                        for path in skipped {
                            ui.colored_label(warning(), path);
                        }
                    });
                }
            } else {
                ui.label(tr("Tryb współdzielony", "Shared mode"));
            }
            ui.label(source);
            if ui.button(tr("Wyłącz wyjście", "Stop output")).clicked() {
                monitor.disable();
            }
        }
        Status::Failed(error) => {
            if matches!(error, output::Fault::Grab(_) | output::Fault::UnsafeGrab) {
                ui.colored_label(
                    warning(),
                    tr("Błąd trybu wyłącznego", "Exclusive Mode Failed"),
                );
            }
            ui.colored_label(warning(), error.to_string());
            if ui
                .small_button(tr("Zamknij komunikat", "Dismiss"))
                .clicked()
            {
                monitor.disable();
            }
        }
    }
}

pub struct Preview {
    pub axes: [Option<f32>; 4],
    pub ready: bool,
}

pub fn preview(
    d: &Controller,
    state: &crate::input::State,
    banks: &std::collections::HashMap<String, crate::profile::Bank>,
) -> Preview {
    let settings = &banks[&d.identity].current().settings;
    let mut result = Preview {
        axes: [None; 4],
        ready: true,
    };
    for (i, id) in settings.sources.iter().enumerate() {
        let Some(id) = id else { continue };
        let Some(device) = state
            .devices
            .iter()
            .find(|other| !other.info.kind.pad() && other.identity == *id && *id != d.identity)
        else {
            result.ready = false;
            continue;
        };
        if i == 0 {
            result.ready &= !device.buttons.is_empty() && device.pressed.is_empty();
            continue;
        }
        result.axes[i] = banks
            .get(id)
            .and_then(|b| b.current().settings.reading(Role::ALL[i], &device.axes))
            .map(|r| r.output);
        result.ready &= result.axes[i].is_some();
    }
    result
}

fn valid_axes(source: &Controller, settings: &Settings) -> bool {
    !source.info.kind.pad()
        && settings.reading(Role::Steering, &source.axes).is_some()
        && settings
            .bindings
            .keys()
            .all(|role| settings.reading(*role, &source.axes).is_some())
}

impl Preview {
    pub fn start(
        &self,
        ui: &mut Ui,
        source: &Controller,
        settings: &Settings,
        monitor: &Monitor,
        exclusive: bool,
        automatic: bool,
    ) {
        use crate::exclusive::Mode;
        let mode = if automatic {
            Mode::Auto
        } else if exclusive && source.can_grab {
            Mode::Manual
        } else {
            Mode::Shared
        };
        let ready = self.ready
            && self.axes.iter().flatten().all(|v| v.abs() <= 0.02)
            && valid_axes(source, settings)
            && (!automatic || source.can_grab);
        let label = if mode == Mode::Shared {
            tr("Włącz wyjście", "Start output")
        } else {
            tr("Włącz tryb wyłączny", "Start exclusive output")
        };
        let button=ui.add_enabled(ready,primary(label))
            .on_disabled_hover_text(tr("Sprawdź przypisania i źródła USB w sekcji Wirtualna kierownica. Zwolnij dodatkowe przyciski i pedały.","Check assignments and USB sources under Virtual wheel. Release linked buttons and pedals."))
            .on_hover_text(if mode==Mode::Shared{tr("Uruchom SWCC Virtual Wheel przez uinput.","Start SWCC Virtual Wheel using uinput.")}else{tr("EVIOCGRAB zablokuje dostęp innych aplikacji do zdarzeń przechwyconych interfejsów.","EVIOCGRAB blocks other applications from reading events on captured interfaces.")});
        if button.clicked() {
            monitor.enable(&source.identity, settings, mode);
        }
    }
}

pub fn show(
    ui: &mut Ui,
    source: &Controller,
    settings: &Settings,
    current: &Status,
    monitor: &Monitor,
    (exclusive, automatic): (&mut bool, bool),
    linked: Preview,
) {
    card(ui, |ui| {
        ui.heading(output::NAME);
        match current {
            Status::Active {
                id,
                source: name,
                captured,
                ..
            } => {
                if id == &source.identity {
                    let text = if !captured.is_empty() {
                        tr(
                            "Wyjście aktywne • tryb wyłączny",
                            "Active output • exclusive mode",
                        )
                    } else {
                        tr(
                            "Wyjście aktywne • tryb współdzielony",
                            "Active output • shared mode",
                        )
                    };
                    ui.colored_label(accent(), text);
                } else {
                    ui.colored_label(
                        warning(),
                        localized!(
                            "Aktywne źródło to {name}. Wyłącz je przed zmianą kontrolera.",
                            "The active source is {name}. Disable it before switching controllers."
                        ),
                    );
                }
                if ui
                    .button(tr("Wyłącz wirtualną kierownicę", "Disable virtual wheel"))
                    .clicked()
                {
                    monitor.disable();
                }
            }
            _ => {
                if !source.can_grab {
                    *exclusive = false;
                }
                ui.add_enabled(
                    source.can_grab && !automatic,
                    egui::Checkbox::new(
                        exclusive,
                        tr("Tryb wyłączny (EVIOCGRAB)", "Exclusive mode (EVIOCGRAB)"),
                    ),
                );
                if (*exclusive || automatic) && source.can_grab {
                    ui.colored_label(warning(),tr("Inne aplikacje stracą bezpośrednie zdarzenia z tego interfejsu do czasu wyłączenia wyjścia. Oba urządzenia mogą pozostać widoczne.",
                        "Other apps will stop receiving events directly from this interface until you disable output. Both devices may still be listed."));
                } else if !source.can_grab {
                    ui.colored_label(
                        muted(),
                        tr(
                            "Tryb wyłączny wymaga osobnego interfejsu kontrolera.",
                            "Exclusive mode requires a dedicated controller interface.",
                        ),
                    );
                } else {
                    ui.label(tr("W grze wybierz SWCC Virtual Wheel i usuń powielone przypisania fizycznego kontrolera.", "Select SWCC Virtual Wheel in the game and remove duplicate bindings for the physical controller."));
                }
                if !linked.ready {
                    ui.colored_label(
                        warning(),
                        tr(
                            "Sprawdź połączenie i kalibrację. Zwolnij dodatkowe przyciski.",
                            "Check linked devices and calibration. Release extra buttons.",
                        ),
                    );
                }
                if linked.axes.iter().flatten().any(|v| v.abs() > 0.02) {
                    ui.colored_label(
                        warning(),
                        tr(
                            "Zwolnij pedały USB przed startem.",
                            "Release USB pedals before starting.",
                        ),
                    );
                }
                if !valid_axes(source, settings) {
                    ui.colored_label(warning(), output::Fault::Calibration.to_string());
                }
                linked.start(ui, source, settings, monitor, *exclusive, automatic);
            }
        }
        ui.colored_label(
            muted(),
            tr(
                "Pozostaw aplikację uruchomioną podczas gry. Wyjście nie obsługuje Force Feedback.",
                "Keep the app running while playing. Output does not support Force Feedback.",
            ),
        );
        ui.separator();
        egui::Grid::new("output_axes")
            .num_columns(3)
            .spacing([10., 8.])
            .show(ui, |ui| {
                for (role, code) in Role::ALL.into_iter().zip(output::AXES) {
                    ui.strong(role.label());
                    ui.monospace(format!("{:?}", code.0));
                    if role != Role::Steering && settings.sources[role as usize].is_some() {
                        if let Some(v) = linked.axes[role as usize] {
                            ui.colored_label(accent(), format!("{:.1}% · USB", v * 100.));
                        } else {
                            ui.colored_label(warning(), "USB —");
                        }
                    } else if let Some(reading) = settings.reading(role, &source.axes) {
                        ui.colored_label(accent(), format!("{:.1}%", reading.output * 100.));
                    } else {
                        ui.colored_label(muted(), tr("Brak przypisania • 0%", "Unassigned • 0%"));
                    }
                    ui.end_row();
                }
            });
    });
}

pub fn mapping(ui: &mut Ui, source: &Controller, settings: &mut Settings) -> bool {
    let mut changed = false;

    card(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.heading(output::NAME);
            if ui
                .add_enabled(
                    !settings.buttons.is_empty(),
                    egui::Button::new(tr("Przywróć domyślne", "Reset to default")),
                )
                .clicked()
            {
                settings.buttons.clear();
                changed = true;
            }
        });
        ui.colored_label(muted(),tr("Wciśnij przycisk, aby go podświetlić. Krzyżak ABS_HAT0 jest przekazywany automatycznie, jeśli nie jest przypisany do innej funkcji.",
            "Press a button to highlight it. ABS_HAT0 is passed through automatically unless assigned to another control."));
        if source.buttons.is_empty() {
            ui.label(tr("Brak przycisków kontrolera.", "No controller buttons."));
        }
        let narrow = ui.available_width() < 400.;
        let label_width =
            (ui.available_width() - if narrow { 130. } else { 242. }).clamp(74., 210.);
        for (index, &key) in source.buttons.iter().enumerate() {
            ui.horizontal_wrapped(|ui| {
                let pressed = source.pressed.contains(&key);
                let color = if pressed { accent() } else { muted() };
                ui.add_sized(
                    [label_width, ui.spacing().interact_size.y],
                    egui::Label::new(
                        egui::RichText::new(format!("{key:?}"))
                            .monospace()
                            .color(color),
                    )
                    .truncate(),
                )
                .on_hover_text(format!("{key:?}"));
                let mut target = output::destination(settings, index, key);
                let before = target;
                let label = |n: u8| {
                    if n == 0 {
                        tr("Wyłączony", "Disabled").to_string()
                    } else {
                        localized!("Przycisk {n}", "Button {n}")
                    }
                };
                egui::ComboBox::from_id_salt(("map", key.0))
                    .selected_text(label(target))
                    .width(if narrow { 118. } else { 145. })
                    .show_ui(ui, |ui| {
                        for n in 0..=output::BUTTONS {
                            ui.selectable_value(&mut target, n, label(n));
                        }
                    });
                if before != target {
                    settings.buttons.insert(key.0, target);
                    changed = true;
                }
                if pressed && !narrow {
                    ui.colored_label(accent(), tr("Wciśnięty", "Pressed"));
                }
            });
        }
    });
    changed
}

pub fn links(
    ui: &mut Ui,
    source: &Controller,
    s: &mut Settings,
    state: &crate::input::State,
) -> bool {
    let before = s.sources.clone();
    let hint = tr(
        "Skalibruj pedały w ich własnym profilu. Przyciskom skrzyni przypisz inne numery niż przyciskom kierownicy.",
        "Calibrate pedals in their own profile. Assign distinct numbers to shifter and wheel buttons.",
    );
    ui.collapsing(
        tr("Łączenie urządzeń USB", "Combine USB devices"),
        |ui| {
            ui.label(hint);
            ui.add_enabled_ui(!matches!(state.output, Status::Active { .. }), |ui| {
                for (i, id) in s.sources.iter_mut().enumerate() {
                    let (label, local) = if i == 0 {
                        (
                            tr("Przyciski skrzyni", "Shifter buttons"),
                            tr("Bez dodatkowych", "No extra buttons"),
                        )
                    } else {
                        (Role::ALL[i].label(), tr("Z kierownicy", "From wheel"))
                    };
                    let name = |d: &Controller| format!("{} · {}", d.name, d.path);
                    let selected = match id {
                        Some(value) => state
                            .devices
                            .iter()
                            .find(|d| d.identity == *value)
                            .map(name)
                            .unwrap_or_else(|| tr("Odłączono", "Disconnected").into()),
                        None => local.into(),
                    };
                    ui.label(label);
                    egui::ComboBox::from_id_salt(("usb", i))
                        .selected_text(selected)
                        .truncate()
                        .width(ui.available_width().min(380.))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(id, None, local);
                            for d in &state.devices {
                                let supported = if i == 0 {
                                    !d.buttons.is_empty()
                                } else {
                                    !d.axes.is_empty()
                                };
                                if !d.info.kind.pad() && d.identity != source.identity && supported
                                {
                                    ui.selectable_value(id, Some(d.identity.clone()), name(d));
                                }
                            }
                        });
                }
            });
        },
    );
    before != s.sources
}
