use crate::i18n::tr;
use crate::{
    anti_jitter::FilterConfig,
    dashboard::steering_readings,
    input::Axis,
    mapping::{Response, Role},
    settings::{Reading, Rotation, Settings},
    theme::{accent, card, muted, primary, track, warning},
};
use eframe::egui::{self, RichText, Ui, pos2, vec2};

/// Returns true when the user requests calibration.
pub fn show(
    ui: &mut Ui,
    axes: &[Axis],
    role: Role,
    settings: &mut Settings,
    detected: Option<u16>,
) -> bool {
    if role == Role::Steering && settings.bindings.contains_key(&role) {
        crate::stabilization::center_button(ui, settings, axes);
        let c = &settings.stabilization;
        if settings.precision.is_none() && c.idle && c.steering {
            ui.colored_label(
                muted(),
                localized!(
                    "Stabilizacja wejścia · progi środka {:.2}° / {:.2}°",
                    "Input Stabilization · center thresholds {:.2}° / {:.2}°",
                    c.enter,
                    c.exit
                ),
            );
        }
    }
    let Some(binding) = settings.bindings.get_mut(&role) else {
        ui.label(tr(
            "Najpierw wybierz oś dla tej funkcji.",
            "Choose an axis for this control first.",
        ));
        return ui.add(primary(tr("Przypisz oś", "Assign axis"))).clicked();
    };
    let axis = axes.iter().find(|a| a.code == binding.code);
    let mut calibrate = false;
    card(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.heading(format!("{}   /   {:?}", role.label(), binding.code));
            ui.checkbox(
                &mut binding.calibration.inverted,
                tr("Odwróć oś", "Invert axis"),
            );
            calibrate = ui.button(tr("Kalibruj", "Calibrate")).clicked();
        });
        if role == Role::Steering {
            ui.separator();
            rotation_editor(ui, &mut settings.rotation, detected);
            ui.separator();
            if settings.precision.is_none() {
                filter_editor(ui, &mut settings.filter, axis);
                ui.separator();
                if let Some(axis) = axis {
                    center_editor(
                        ui,
                        &mut settings.rotation,
                        settings.manual_center,
                        &mut settings.revision,
                        axis,
                        binding.calibration,
                    );
                }
                ui.separator();
            }
            if let Some(reading) =
                axis.and_then(|a| binding.read(role, a, settings.rotation, settings.filter))
            {
                ui.colored_label(
                    muted(),
                    tr(
                        "Odczyty osi i szacowane kąty przed mapowaniem",
                        "Axis readings and estimated angles before mapping",
                    ),
                );
                ui.colored_label(
                    accent(),
                    localized!(
                        "Podgląd po mapowaniu i wygładzeniu  {:+.2}°",
                        "Mapped and smoothed preview  {:+.2}°",
                        reading.output * f32::from(settings.rotation.mapped) * 0.5
                    ),
                );
                steering_readings(
                    ui,
                    &reading,
                    settings.rotation.physical,
                    settings
                        .precision
                        .map_or(settings.filter.enabled, |c| c.enabled),
                );
            }
        }
        ui.separator();
        response_editor(ui, &mut binding.response);
        ui.separator();
        if role == Role::Steering && settings.precision.is_some() {
            return;
        }
        let ms = &mut settings.smoothing_ms[role as usize];
        ui.strong(tr("Wygładzanie adaptacyjne", "Adaptive smoothing"));
        ui.horizontal_wrapped(|ui| {
            for (name, value) in [("OFF", 0), ("Low", 6), ("Balanced", 12), ("Strong", 25)] {
                ui.selectable_value(ms, value, name);
            }
            ui.add(egui::Slider::new(ms, 0..=50).suffix(" ms"))
                .on_hover_text(tr(
                    "Czas przejścia dla powolnych ruchów. Większa wartość zwiększa opóźnienie.",
                    "Transition time for slow movements. Higher values increase latency.",
                ));
            if ![0, 6, 12, 25].contains(ms) {
                ui.label(tr("Własne", "Custom"));
            }
        });
        ui.colored_label(
            muted(),
            tr(
                "Szybkie ruchy skracają przejście. Powrót do zera jest natychmiastowy.",
                "Fast movements shorten the transition. Return to zero is immediate.",
            ),
        );
    });
    ui.add_space(6.);
    card(ui, |ui| {
        if let Some(axis) = axis
            && let Some(reading) = binding.read(role, axis, settings.rotation, settings.filter)
        {
            ui.horizontal_wrapped(|ui| {
                if role != Role::Steering {
                    ui.colored_label(
                        muted(),
                        localized!("Odczyt   {}", "Reading   {}", axis.value),
                    );
                }
                ui.label(localized!(
                    "Po kalibracji   {:.1}%",
                    "Calibrated   {:.1}%",
                    reading.input * 100.
                ));
                ui.label(
                    RichText::new(localized!(
                        "Po korektach   {:.1}%",
                        "Adjusted   {:.1}%",
                        reading.output * 100.
                    ))
                    .strong()
                    .color(accent()),
                );
            });
            graph(
                ui,
                role,
                &mut binding.response,
                settings.rotation.scale(role),
                reading,
            );
        } else {
            ui.colored_label(
                warning(),
                tr(
                    "Sprawdź przypisanie osi i punkty kalibracji.",
                    "Check the axis assignment and calibration points.",
                ),
            );
        }
    });
    calibrate
}

fn filter_editor(ui: &mut Ui, filter: &mut FilterConfig, axis: Option<&Axis>) {
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(
            &mut filter.enabled,
            RichText::new("Adaptive Anti-Jitter").strong(),
        )
        .on_hover_text(
            tr("Tłumi drobne drgania w całym zakresie skrętu. Martwa strefa działa wokół środka.", "Reduces jitter across the full steering range. The dead zone applies around the center."),
        );
        for (name, strength) in FilterConfig::PRESETS {
            let preset = egui::Button::selectable(filter.strength == strength, name);
            if ui.add_enabled(filter.enabled, preset).clicked() {
                filter.strength = strength;
            }
        }
    });
    ui.add_enabled_ui(filter.enabled, |ui| {
        ui.checkbox(
            &mut filter.automatic,
            tr("Automatyczny próg co 5 s", "Automatic threshold every 5 s"),
        );
        ui.spacing_mut().slider_width = (ui.available_width() - 315.).clamp(80., 300.);
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::Slider::new(&mut filter.strength, 1..=100)
                    .suffix("%")
                    .text(if filter.automatic {
                        tr("Limit siły", "Strength limit")
                    } else {
                        tr("Siła filtra", "Filter strength")
                    }),
            );
            if let Some(axis) = axis {
                let threshold = filter.threshold(axis.min, axis.max);
                let value = if filter.automatic {
                    localized!(
                        "Próg   {} / {threshold} kroków",
                        "Threshold   {} / {threshold} steps",
                        axis.adaptive.threshold.min(threshold)
                    )
                } else {
                    localized!("Próg   {threshold} kroków", "Threshold   {threshold} steps")
                };
                ui.colored_label(muted(), value);
            }
        });
    });
}

fn center_editor(
    ui: &mut Ui,
    rotation: &mut Rotation,
    manual: bool,
    revision: &mut u64,
    axis: &Axis,
    calibration: crate::mapping::Calibration,
) {
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(
            &mut rotation.auto_center,
            RichText::new("Adaptive Center Calibration").strong(),
        );
        if ui
            .button(tr("Resetuj adaptację", "Reset adaptation"))
            .on_hover_text(tr(
                "Wyzeruj korektę środka i pomiar drgań. Kalibracja ręczna pozostanie bez zmian.",
                "Clear the center offset and noise estimate. Keep the manual calibration.",
            ))
            .clicked()
        {
            *revision = revision.wrapping_add(1);
        }
    });
    let status = axis.adaptive;
    if rotation.auto_center {
        let half = f32::from(rotation.physical) * 0.5;
        let steps = calibration
            .center
            .abs_diff(calibration.min)
            .min(calibration.center.abs_diff(calibration.max));
        let hint = if !manual {
            tr(
                "Najpierw zatwierdź ręczną kalibrację kierownicy w zakładce Kalibracja.",
                "Apply a manual steering calibration on the Calibration page first.",
            )
        } else if half > 2. * steps as f32 {
            tr(
                "Krok osi przekracza 2°. Automatyczna korekta środka jest wstrzymana.",
                "Axis resolution exceeds 2° per step. Automatic centering is paused.",
            )
        } else if !status.near_reference {
            tr(
                "Ustaw kierownicę na wprost na min. 3 s. Dla większego odchylenia wymagane są zgodne powroty z obu stron.",
                "Hold the wheel straight for at least 3 s. Larger offsets require matching returns from both directions.",
            )
        } else {
            tr(
                "Korekta do ±2° po co najmniej 3 s stabilnych odczytów blisko środka.",
                "Correction up to ±2° after at least 3 s of stable readings near the center.",
            )
        };
        ui.colored_label(muted(), hint);
    }
    let noise = status.noise.map_or_else(
        || tr("brak stabilnej próbki", "no stable sample").into(),
        |v| format!("{v:.2}°"),
    );
    let last = status.last_correction.map_or_else(
        || tr("brak", "none").into(),
        |time| {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs(1));
            localized!("{} s temu", "{} s ago", time.elapsed().as_secs())
        },
    );
    ui.horizontal_wrapped(|ui| {
        ui.colored_label(accent(), format!("Offset   {:+.3}°", status.offset));
        ui.label(localized!("Drgania   {noise}", "Noise   {noise}"))
            .on_hover_text(tr(
                "Rozstęp surowego kąta w stabilnym oknie 3 s",
                "Raw angle range during a stable 3 s window",
            ));
        ui.label(localized!(
            "Ostatnia korekta   {last}",
            "Last correction   {last}"
        ));
    });
    ui.horizontal_wrapped(|ui| {
        let mut enabled = rotation.snap_tenths > 0;
        if ui.checkbox(&mut enabled, "Center Snap").changed() {
            rotation.snap_tenths = if enabled { 5 } else { 0 };
        }
        if enabled {
            let mut radius = f32::from(rotation.snap_tenths) / 10.;
            if ui
                .add(
                    egui::Slider::new(&mut radius, 0.1..=2.)
                        .step_by(0.1)
                        .suffix("°")
                        .text(tr("Promień przyciągania", "Snap radius")),
                )
                .changed()
            {
                rotation.snap_tenths = (radius * 10.).round() as u8;
            }
        }
    });
}

fn rotation_editor(ui: &mut Ui, rotation: &mut Rotation, detected: Option<u16>) {
    ui.horizontal_wrapped(|ui| {
        ui.strong(tr("Obrót fizyczny", "Physical rotation"));
        let mut physical = rotation.physical;
        let mut custom = false;
        let mode = if rotation.auto_range {
            "Auto".to_string()
        } else if Rotation::PRESETS.contains(&physical) {
            format!("{physical}°")
        } else {
            tr("Własny", "Custom").to_owned()
        };
        egui::ComboBox::from_id_salt("physical_rotation")
            .width(104.)
            .selected_text(mode)
            .show_ui(ui, |ui| {
                if ui.selectable_label(rotation.auto_range, "Auto").clicked() {
                    rotation.auto_range = true;
                }
                for value in Rotation::PRESETS {
                    if ui
                        .selectable_label(
                            !rotation.auto_range && value == physical,
                            format!("{value}°"),
                        )
                        .clicked()
                    {
                        rotation.auto_range = false;
                        physical = value;
                    }
                }
                if ui
                    .selectable_label(
                        !rotation.auto_range && !Rotation::PRESETS.contains(&physical),
                        tr("Własny", "Custom"),
                    )
                    .clicked()
                {
                    rotation.auto_range = false;
                    custom = true;
                }
            });
        let entry = ui
            .add(
                egui::DragValue::new(&mut physical)
                    .range(1..=Rotation::MAX)
                    .suffix("°"),
            )
            .on_hover_text(tr(
                "Wpisz pełny obrót od oporu do oporu. Edycja wyłącza Auto.",
                "Enter full lock-to-lock travel. Editing turns off Auto.",
            ));
        if custom {
            entry.request_focus();
        }
        if entry.changed() {
            rotation.auto_range = false;
        }
        rotation.set_physical(physical);
    });
    let hint = match detected {
        Some(value) if rotation.auto_range && value != rotation.physical => localized!(
            "Sterownik zgłasza {value}°. Ustaw osie neutralnie.",
            "Driver reports {value}°. Center all controls."
        ),
        Some(value) => localized!("Sterownik zgłasza {value}°.", "Driver reports {value}°."),
        None => tr(
            "Brak danych sterownika. Sprawdź obrót od oporu do oporu.",
            "No driver range. Check the lock-to-lock angle.",
        )
        .to_owned(),
    };
    ui.colored_label(muted(), hint);
    ui.horizontal_wrapped(|ui| {
        ui.strong(tr("Zakres wirtualny", "Virtual range"));
        ui.add(
            egui::DragValue::new(&mut rotation.mapped)
                .range(1..=rotation.physical)
                .suffix("°"),
        )
        .on_hover_text(tr(
            "Pełne wychylenie przed korektą czułości. Kalibracja pozostaje bez zmian.",
            "Full travel before sensitivity adjustment. Calibration stays unchanged.",
        ));
        if ui.button("1 : 1").clicked() {
            rotation.mapped = rotation.physical;
        }
        let lock = f32::from(rotation.mapped) / 2.;
        ui.colored_label(muted(), localized!("Próg ±{lock:.1}°", "Limit ±{lock:.1}°"));
    });
}

fn response_editor(ui: &mut Ui, response: &mut Response) {
    ui.spacing_mut().slider_width = (ui.available_width() - 208.).clamp(100., 340.);
    let mut percent = response.dead_zone * 100.;
    if ui
        .add(
            egui::Slider::new(&mut percent, 0.0..=50.)
                .fixed_decimals(1)
                .suffix("%")
                .text(tr("Martwa strefa", "Dead zone")),
        )
        .on_hover_text(tr(
            "Pomija drobne ruchy wokół środka lub zwolnionego pedału.",
            "Ignores small movements near center or pedal rest.",
        ))
        .changed()
    {
        response.dead_zone = percent / 100.;
    }
    ui.add(
        egui::Slider::new(&mut response.sensitivity, 0.25..=2.)
            .fixed_decimals(2)
            .suffix("×")
            .text(tr("Czułość", "Sensitivity")),
    )
    .on_hover_text(tr(
        "Mnożnik sygnału po zastosowaniu krzywej. Powyżej 1 pełny sygnał pojawia się wcześniej.",
        "Multiplies the signal after the curve. Above 1, full output is reached earlier.",
    ));
    ui.add(
        egui::Slider::new(&mut response.exponent, 0.25..=3.)
            .fixed_decimals(2)
            .text(tr("Wykładnik krzywej", "Curve exponent")),
    )
    .on_hover_text(tr(
        "Powyżej 1 początek ruchu jest łagodniejszy. Poniżej 1 reakcja jest szybsza.",
        "Above 1, initial movement is gentler. Below 1, response is faster.",
    ));
    ui.horizontal_wrapped(|ui| {
        for (label, exponent) in [
            (tr("Łagodna", "Gentle"), 1.8),
            (tr("Liniowa", "Linear"), 1.),
            (tr("Szybka", "Quick"), 0.6),
        ] {
            ui.selectable_value(&mut response.exponent, exponent, label);
        }
        if ui.button(tr("Wyzeruj korekty", "Reset response")).clicked() {
            *response = Response::default();
        }
    });
    if response.sensitivity < 1. {
        ui.colored_label(
            warning(),
            localized!(
                "Przy tej czułości maksymalny wynik to {:.0}%.",
                "This sensitivity limits the output to {:.0}%.",
                response.sensitivity * 100.
            ),
        );
    }
}

fn graph(ui: &mut Ui, role: Role, response: &mut Response, scale: f32, reading: Reading) {
    let signed = role == Role::Steering;
    let min = if signed { -1. } else { 0. };
    let (area, drag) = ui.allocate_exact_size(
        vec2(ui.available_width(), 164.),
        egui::Sense::click_and_drag(),
    );
    let rect = area.shrink(7.);
    drag.clone().on_hover_text(tr(
        "Przeciągnij krzywą, aby zmienić wykładnik.",
        "Drag the curve to adjust its exponent.",
    ));
    if let Some(p) = drag.interact_pointer_pos() {
        let x = egui::remap_clamp(p.x, rect.x_range(), min..=1.);
        let y = egui::remap_clamp(p.y, rect.bottom()..=rect.top(), min..=1.);
        let travel = (x.abs() * scale - response.dead_zone) / (1. - response.dead_zone);
        if (0.01..0.99).contains(&travel) && x * y > 0. {
            response.exponent =
                ((y.abs() / response.sensitivity).ln() / travel.ln()).clamp(0.25, 3.);
        }
    }
    let point = |input: f32, output: f32| {
        pos2(
            egui::remap(input, min..=1., rect.x_range()),
            egui::remap(output, min..=1., rect.bottom()..=rect.top()),
        )
    };
    let painter = ui.painter();
    for index in 0..=4 {
        let v = egui::lerp(min..=1., index as f32 / 4.);
        painter.line_segment([point(v, min), point(v, 1.)], (1., track()));
        painter.line_segment([point(min, v), point(1., v)], (1., track()));
    }
    painter.line_segment([point(min, min), point(1., 1.)], (1., muted()));
    let points = (0..=200)
        .map(|i| {
            let x = egui::lerp(min..=1., i as f32 / 200.);
            point(x, response.apply(x, scale))
        })
        .collect();
    painter.add(egui::Shape::line(points, (2.5, crate::theme::color(10))));
    let marker = point(reading.input, reading.output);
    painter.circle_filled(marker, 6., accent());
    painter.circle_filled(marker, 3., egui::Color32::WHITE);
    let range = if signed {
        "−100% … +100%"
    } else {
        "0% … 100%"
    };
    ui.colored_label(
        muted(),
        localized!(
            "Wejście w poziomie   ·   Wynik w pionie   ·   {range}",
            "Horizontal input   ·   Vertical output   ·   {range}"
        ),
    );
}
