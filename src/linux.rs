#[macro_use]
mod i18n;
use crate::i18n::tr;
mod activity;
mod adaptive;
mod anti_jitter;
mod calibration;
mod dashboard;
mod desktop;
mod diagnostics;
mod exclusive;
mod games;
mod input;
mod mapping;
mod navigation;
use navigation::Page;
mod output;
mod output_ui;
mod precision;
mod profile;
mod profile_ui;
mod profiles;
mod settings;
mod stabilization;
mod theme;
mod tuning;
#[cfg(test)]
mod ui_tests;

use calibration::Wizard;
use eframe::egui::{self, RichText, Ui};
use input::{Controller, Monitor, State};
use mapping::Role;
use profile::Bank;
use std::collections::{HashMap, HashSet};
use theme::{accent, muted, panel, warning};
mod customize;
mod devices;
mod idle;
mod instance;
mod pad;
mod smoothing;

const TITLE: &str = "ApexInput";

struct App {
    listener: Option<instance::Listener>,
    prefs: customize::Preferences,
    editor: customize::Editor,
    browser: devices::Browser,
    pad_view: pad::Lab,
    monitor: Monitor,
    desktop: desktop::Desktop,
    scanner: games::Scanner,
    switches: HashMap<String, games::Switch>,
    diagnostics: diagnostics::Panel,
    selected: String,
    exclusive: bool,
    sessions: HashMap<String, Bank>,
    dirty: HashSet<String>,
    panel: profile_ui::Panel,
    profiles: profiles::Profiles,
    page: Page,
    transition: Option<std::time::Instant>,
    role: Role,
    wizard: Wizard,
}

impl App {
    fn new(
        listener: Option<instance::Listener>,
        profiles: profiles::Profiles,
        desktop: desktop::Desktop,
        monitor: Monitor,
    ) -> Self {
        Self {
            listener,
            prefs: profiles.preferences(),
            editor: Default::default(),
            pad_view: Default::default(),
            browser: Default::default(),
            desktop,
            scanner: games::Scanner::new(),
            switches: Default::default(),
            diagnostics: Default::default(),
            monitor,
            selected: String::new(),
            exclusive: false,
            sessions: HashMap::new(),
            profiles,
            dirty: HashSet::new(),
            panel: Default::default(),
            page: Page::Dashboard,
            transition: None,
            role: Role::Steering,
            wizard: Wizard::Choose,
        }
    }
    fn action(&mut self, action: desktop::Action) {
        use desktop::Action::*;
        match action {
            Online(online) => {
                self.desktop.online = online;
                if !online {
                    self.desktop.hidden = false;
                }
            }
            Open => {
                self.desktop.focus = true;
                self.desktop.hidden = false;
            }
            Quit => self.desktop.quit = true,
            Stop | Emergency => {
                self.desktop.startup = None;
                self.monitor.disable();
                self.exclusive = false;
            }
            Enable => {
                if let Some(b) = self.sessions.get(&self.selected) {
                    self.monitor.enable(
                        &self.selected,
                        &b.current().settings,
                        self.desktop.options.mode(&self.selected),
                    )
                }
            }
            Profile(id, name) => {
                if let Some(b) = self.sessions.get(&id)
                    && let Some(i) = b.entries().iter().position(|p| p.name == name)
                {
                    self.switches.entry(id).or_default().manual = Some(i);
                }
            }
        }
    }
    fn tick(&mut self) {
        if self
            .listener
            .as_ref()
            .is_some_and(instance::Listener::requested)
        {
            self.action(desktop::Action::Open);
        }
        while let Ok(a) = self.desktop.rx.try_recv() {
            self.action(a)
        }
        let state = self
            .monitor
            .state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        self.register_devices(&state);
        self.browser.notify(&state);
        if self.selected.is_empty() && state.devices.iter().any(|d| d.identity == self.prefs.last) {
            self.selected.clone_from(&self.prefs.last);
        }
        if self.selected.is_empty()
            && let Some(d) = state.devices.first()
        {
            self.selected = d.identity.clone();
        }
        let enabled = self.desktop.options.automatic;
        self.scanner.tick(
            enabled,
            state
                .devices
                .iter()
                .filter_map(|d| self.sessions.get(&d.identity)),
        );
        for (id, switch) in &mut self.switches {
            if !state.devices.iter().any(|d| d.identity == *id) {
                switch.interrupt();
            }
        }
        for d in &state.devices {
            let id = &d.identity;
            let Some(bank) = self.sessions.get_mut(id) else {
                continue;
            };
            let switch = self.switches.entry(id.clone()).or_default();
            if state.group_moving(id, &bank.current().settings) {
                switch.interrupt();
                continue;
            }
            // Reconnection or a driver-side range change must not rescale
            // an active turn. Resolve it once both mappings are neutral.
            let settings = &bank.current().settings;
            let mut rotation = settings.rotation;
            if rotation.use_detected(d.info.rotation_range) && games::neutral(d, settings) {
                let mut next = settings.clone();
                next.rotation = rotation;
                if games::target_neutral(d, &next) {
                    bank.settings_mut().rotation = rotation;
                    self.monitor.configure(id, &next);
                    self.dirty.insert(id.clone());
                }
            }
            if (!enabled || self.scanner.list.is_some() || switch.manual.is_some())
                && switch.tick(bank, d, self.scanner.list.as_deref().unwrap_or_default())
            {
                self.monitor.configure(id, &bank.current().settings);
                if id == &self.selected {
                    self.panel = Default::default();
                    self.wizard = Wizard::Choose;
                }
                if switch.base.is_none() {
                    self.dirty.insert(id.clone());
                }
            }
            if !d.info.kind.pad()
                && self.desktop.startup.as_ref() == Some(id)
                && self.profiles.error(id).is_none()
                && games::neutral(d, &bank.current().settings)
            {
                self.desktop.startup = None;
                self.monitor
                    .enable(id, &bank.current().settings, self.desktop.options.mode(id));
            }
        }
        self.desktop.sync(
            &self.selected,
            self.sessions.get(&self.selected),
            state
                .devices
                .iter()
                .any(|d| d.identity == self.selected && !d.info.kind.pad()),
            matches!(state.output, output::Status::Active { .. }),
        );
        if self.desktop.hidden {
            self.flush()
        }
    }
    fn register_devices(&mut self, state: &State) {
        for d in &state.devices {
            self.sessions.entry(d.identity.clone()).or_insert_with(|| {
                let bank = self.profiles.restore_device(d);
                self.monitor
                    .configure(&d.identity, &bank.current().settings);
                bank
            });
        }
    }

    fn flush(&mut self) {
        if !self.selected.is_empty() {
            self.prefs.last.clone_from(&self.selected);
        }
        if self.prefs != self.profiles.preferences() {
            self.profiles.save_preferences(&self.prefs);
        }
        for id in self.dirty.drain() {
            let Some(mut bank) = self.sessions.get(&id).cloned() else {
                continue;
            };
            if let Some(i) = self
                .switches
                .get(&id)
                .and_then(|s| s.base)
                .filter(|&i| i < bank.entries().len())
            {
                bank.activate(i)
            }
            self.profiles.save(&id, &bank);
        }
    }

    fn navigate(&mut self, page: Page, role: Role) {
        if self.page != page || self.role != role {
            self.wizard = Wizard::Choose;
            if self.page == Page::Profiles {
                self.panel = Default::default();
            }
            self.pad_view = Default::default();
            let appearance = &self.prefs.appearance;
            self.transition =
                (appearance.animations && appearance.fade).then(std::time::Instant::now);
            self.page = page;
            self.role = role;
        }
    }

    fn devices(&mut self, ui: &mut Ui, state: &State) {
        ui.horizontal_wrapped(|ui| {
            ui.heading(tr("Podłączone urządzenia", "Connected devices"));
            if ui.button(tr("Odśwież", "Refresh")).clicked() {
                self.monitor.refresh();
            }
        });
        if let Some(selected) = state.devices.iter().find(|d| d.identity == self.selected) {
            devices::details(ui, selected, &mut self.prefs);
        }
        for error in &state.errors {
            ui.colored_label(warning(), error.to_string());
        }
        if state.devices.is_empty() {
            ui.label(tr(
                "Podłącz kontroler, aby wyświetlić jego interfejsy.",
                "Connect a controller to see its interfaces.",
            ));
        }
        if let Some(id) = self
            .browser
            .show(ui, state, &self.sessions, &self.prefs, &self.selected)
        {
            if id != self.selected {
                self.selected = id;
                self.exclusive = false;
                self.panel = Default::default();
                self.wizard = Wizard::Choose;
                self.role = Role::Steering;
            }
            self.navigate(Page::Dashboard, self.role);
        }
    }

    fn header(&mut self, ui: &mut Ui, state: &State, selected: Option<&Controller>) {
        ui.horizontal(|ui| {
            let narrow = ui.available_width() < 640.;
            ui.heading(self.page.label());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let stop = tr("STOP awaryjny", "Emergency Stop");
                let active = matches!(state.output, output::Status::Active { .. });
                let ink = if active {
                    ui.visuals().error_fg_color
                } else {
                    warning()
                };
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(if narrow { "STOP" } else { stop })
                                .color(ink)
                                .strong(),
                        )
                        .fill(panel().lerp_to_gamma(ink, 0.12)),
                    )
                    .on_hover_text(stop)
                    .clicked()
                {
                    self.action(desktop::Action::Emergency);
                }
                let (color, label) = match &state.output {
                    output::Status::Off => (muted(), tr("Wyjście wyłączone", "Output off")),
                    output::Status::Active { .. } => {
                        (accent(), tr("Wyjście aktywne", "Output active"))
                    }
                    output::Status::Failed(_) => (warning(), tr("Błąd wyjścia", "Output error")),
                };
                if !narrow || ui.available_width() >= 95. {
                    ui.menu_button(
                        RichText::new(if narrow {
                            match &state.output {
                                output::Status::Active { .. } => "uinput ON",
                                output::Status::Off => "uinput OFF",
                                _ => "uinput !",
                            }
                        } else {
                            label
                        })
                        .color(color),
                        |ui| {
                            ui.set_max_width(320.);
                            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                                output_ui::status(ui, &state.output, &self.monitor)
                            });
                        },
                    );
                }
                if ui.available_width() > 120.
                    && !matches!(self.page, Page::Details | Page::Dashboard)
                {
                    let text = selected
                        .map(|d| devices::title(d, &self.prefs))
                        .unwrap_or(tr("Wybierz urządzenie", "Select device"));
                    let width = ui.available_width().min(330.);
                    if ui
                        .add_sized(
                            [width, 28.],
                            egui::Button::new(text).truncate().frame(false),
                        )
                        .on_hover_text(tr("Zmień urządzenie", "Change device"))
                        .clicked()
                    {
                        self.navigate(Page::Details, self.role);
                    }
                }
            });
        });
    }

    fn overview(
        &mut self,
        ui: &mut Ui,
        d: &Controller,
        state: &State,
        linked: &output_ui::Preview,
    ) {
        let Some(bank) = self.sessions.get(&d.identity) else {
            return;
        };
        let profile = bank.current();
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(devices::title(d, &self.prefs))
                    .size(23.)
                    .strong(),
            );
            theme::badge(ui, tr("Połączono", "Connected"), accent());
            if let Some(battery) = d.info.battery {
                ui.label(format!("{battery}%"));
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(muted(), format!("{}  ·  {}", d.ids, d.path));
            ui.label(localized!("Profil · {}", "Profile · {}", profile.name));
            if !profile.game.is_empty() {
                ui.colored_label(muted(), &profile.game);
            }
        });
        if !d.info.kind.pad() {
            let automatic = self.desktop.options.auto_exclusive.contains(&d.identity);
            let mut calibrate = false;
            ui.horizontal_wrapped(|ui| {
                match &state.output {
                    output::Status::Active {
                        id,
                        source,
                        captured,
                        ..
                    } => {
                        if ui.button(tr("Wyłącz wyjście", "Stop output")).clicked() {
                            self.monitor.disable();
                        }
                        if *id != d.identity {
                            ui.colored_label(warning(), source);
                        } else if !captured.is_empty() {
                            ui.colored_label(warning(), tr("Tryb wyłączny", "Exclusive mode"));
                        }
                    }
                    _ => linked.start(
                        ui,
                        d,
                        &profile.settings,
                        &self.monitor,
                        self.exclusive,
                        automatic,
                    ),
                }
                calibrate = ui.button(tr("Kalibruj", "Calibrate")).clicked();
                if let Some(rate) =
                    self.monitor.records.try_lock().ok().and_then(|records| {
                        records.get(&d.identity).and_then(|r| r.steering_rate())
                    })
                {
                    ui.colored_label(
                        muted(),
                        localized!("Skręt · {:.1} zmian/s", "Steering · {:.1} changes/s", rate),
                    );
                }
            });
            if calibrate {
                self.navigate(Page::Calibration, self.role);
            }
        }
        ui.add_space(5.);
    }

    fn content(&mut self, ui: &mut Ui, d: &Controller, state: &State) {
        let status = &state.output;
        if !self.sessions.contains_key(&d.identity) {
            return;
        }
        let linked = output_ui::preview(d, state, &self.sessions);
        if self.page == Page::Dashboard {
            self.overview(ui, d, state, &linked);
        } else if self.page != Page::Diagnostics
            && let Some(bank) = self.sessions.get(&d.identity)
        {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(
                    muted(),
                    localized!("Profil · {}", "Profile · {}", bank.current().name),
                );
                ui.colored_label(muted(), format!("{}  ·  {}", d.ids, d.path));
            });
        }
        if matches!(self.page, Page::Tuning | Page::Calibration) {
            ui.horizontal_wrapped(|ui| {
                for role in Role::ALL {
                    if ui
                        .selectable_label(role == self.role, role.label())
                        .clicked()
                    {
                        self.navigate(self.page, role);
                    }
                }
            });
            ui.add_space(6.);
        }
        let Some(bank) = self.sessions.get_mut(&d.identity) else {
            return;
        };

        let mut calibration = None;
        let before = (bank.index(), bank.entries().len());
        let changed = match self.page {
            Page::Customize => return,
            Page::Details => return,
            Page::Mapping => output_ui::mapping(ui, d, bank.settings_mut()),
            Page::Gamepad if d.info.kind.pad() => {
                let previous = bank.current().settings.pad;
                if let Ok(records) = self.monitor.records.try_lock()
                    && let Some(r) = records.get(&d.identity)
                {
                    self.pad_view.clone_from(&r.pad);
                }
                let mut clear = false;
                theme::card(ui, |ui| {
                    pad::notice(ui);
                    clear = self.pad_view.show(
                        ui,
                        d,
                        &mut bank.settings_mut().pad,
                        &self.prefs.appearance,
                    );
                });
                if clear {
                    self.pad_view = Default::default();
                    if let Ok(mut records) = self.monitor.records.lock()
                        && let Some(r) = records.get_mut(&d.identity)
                    {
                        r.pad = Default::default();
                    }
                }
                bank.current().settings.pad != previous
            }
            Page::Gamepad => false,
            Page::Stabilization => {
                let settings = bank.settings_mut();
                let previous = settings.clone();
                if settings.steering().is_some() {
                    precision::editor(ui, settings, &d.identity, &self.monitor);
                }
                theme::card(ui, |ui| {
                    stabilization::show(ui, d, settings);
                });
                previous != *settings
            }
            Page::Diagnostics => {
                self.diagnostics
                    .show(ui, d, bank.settings_mut(), status, &self.monitor)
            }
            Page::Output if d.info.kind.pad() => {
                pad::notice(ui);
                false
            }
            Page::Output => {
                let mut automatic = self.desktop.options.auto_exclusive.contains(&d.identity);
                let mut changed = false;
                theme::card(ui, |ui| {
                    ui.heading(tr("Źródła i dostęp", "Sources and access"));
                    if ui
                        .add_enabled(
                            d.can_grab || automatic,
                            egui::Checkbox::new(
                                &mut automatic,
                                tr("Automatyczny tryb wyłączny", "Auto Exclusive Mode"),
                            ),
                        )
                        .changed()
                    {
                        if automatic {
                            self.desktop
                                .options
                                .auto_exclusive
                                .insert(d.identity.clone());
                        } else {
                            self.desktop.options.auto_exclusive.remove(&d.identity);
                        }
                        self.exclusive = false;
                        self.profiles.save_options(self.desktop.options.clone());
                    }
                    ui.label(tr("Dla tego źródła od następnego startu wyjścia, również z zasobnika i po zalogowaniu. EVIOCGRAB ogranicza tylko zdarzenia wejściowe. Steam Input, SDL i Proton mogą korzystać z innych ścieżek, w tym hidraw.","Applies to this source at the next output start, including tray and login. EVIOCGRAB only restricts input events. Steam Input, SDL and Proton may use other paths including hidraw."));
                    if automatic {
                        ui.colored_label(warning(),tr("Przechwycenie obejmuje także rozpoznane interfejsy kierownicy USB. Wyjście przekazuje tylko wybrane źródło.","Capture also covers recognized USB wheel interfaces. Only the selected source is forwarded."));
                    }
                    changed = output_ui::links(ui, d, bank.settings_mut(), state);
                });
                output_ui::show(
                    ui,
                    d,
                    bank.settings_mut(),
                    status,
                    &self.monitor,
                    (&mut self.exclusive, automatic),
                    linked,
                );
                changed
            }
            Page::Profiles => {
                let previous = bank.clone();
                let changed = self.panel.show(ui, bank, &d.axes);
                let blocked = matches!(status, output::Status::Active { .. })
                    || state.group_moving(&d.identity, &bank.current().settings)
                    || !games::neutral(d, &bank.current().settings);
                let changed = profile_ui::reset_axes(ui, bank, &d.axes, blocked) || changed;
                if changed
                    && before != (bank.index(), bank.entries().len())
                    && (!games::neutral(d, &previous.current().settings)
                        || state.group_moving(&d.identity, &previous.current().settings)
                        || !games::target_neutral(d, &bank.current().settings))
                {
                    *bank = previous;
                    self.panel.blocked();
                    false
                } else {
                    changed
                }
            }
            Page::Dashboard => {
                calibration = dashboard::show_linked(
                    ui,
                    d,
                    &bank.current().settings,
                    &self.prefs.appearance,
                    self.editor.texture.as_ref(),
                    &linked.axes,
                );
                false
            }
            Page::Tuning | Page::Calibration => {
                let settings = bank.settings_mut();
                let previous = settings.clone();
                if self.page == Page::Calibration {
                    self.wizard.show(ui, &d.axes, self.role, settings);
                } else {
                    if tuning::show(ui, &d.axes, self.role, settings, d.info.rotation_range) {
                        calibration = Some(self.role);
                    }
                }
                previous != *settings
            }
            Page::Preferences | Page::About => return,
        };
        if changed {
            if before != (bank.index(), bank.entries().len()) {
                self.switches
                    .entry(d.identity.clone())
                    .or_default()
                    .manual_choice(bank, self.scanner.list.as_deref().unwrap_or_default());
                self.wizard = Wizard::Choose;
            }
            self.dirty.insert(d.identity.clone());
            self.monitor
                .configure(&d.identity, &bank.current().settings);
        }
        if let Some(role) = calibration {
            self.navigate(Page::Calibration, role);
        }
    }
}

impl Drop for App {
    fn drop(&mut self) {
        self.monitor.disable();
        self.flush();
    }
}

impl App {
    fn render(&mut self, ui: &mut Ui) {
        let state = self
            .monitor
            .state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        self.register_devices(&state);
        self.browser.notify(&state);
        if self.selected.is_empty() && state.devices.iter().any(|d| d.identity == self.prefs.last) {
            self.selected.clone_from(&self.prefs.last);
        }
        if self.selected.is_empty()
            && let Some(d) = state.devices.first()
        {
            self.selected.clone_from(&d.identity);
        }
        let selected = state.devices.iter().find(|d| d.identity == self.selected);
        let pad = selected.map(|d| d.info.kind.pad());
        if selected.is_none() {
            self.diagnostics = Default::default();
            self.exclusive = false;
        }
        if !self.page.available(pad) {
            self.navigate(Page::Dashboard, Role::Steering);
        }
        let narrow = ui.available_width() < 760.;
        let compact = self.prefs.appearance.compact;
        let margin = if narrow || compact { 10 } else { 20 };
        egui::Panel::left("sidebar")
            .exact_size(if narrow { 58. } else { 216. })
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(panel())
                    .inner_margin(if narrow { 7 } else { 10 }),
            )
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("navigation")
                    .show(ui, |ui| {
                        if let Some(page) = navigation::menu(ui, self.page, pad, compact) {
                            self.navigate(page, self.role);
                        }
                        ui.add_space(10.);
                        if self.desktop.online {
                            let label = tr("Ukryj w zasobniku", "Hide in tray");
                            if ui
                                .add_sized(
                                    [ui.available_width(), 28.],
                                    egui::Button::new(if narrow { "↓" } else { label })
                                        .frame(false),
                                )
                                .on_hover_text(label)
                                .clicked()
                            {
                                self.desktop.hidden = true;
                                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                        } else if !narrow {
                            ui.weak(tr("Zasobnik niedostępny", "Tray unavailable"));
                        }
                    });
            });
        egui::Panel::top("status")
            .frame(
                egui::Frame::new()
                    .fill(ui.visuals().panel_fill)
                    .inner_margin(egui::Margin::symmetric(margin, 9)),
            )
            .show(ui, |ui| self.header(ui, &state, selected));
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(ui.visuals().panel_fill)
                    .inner_margin(margin),
            )
            .show(ui, |ui| {
                // Keep controls and captions together on large desktop monitors.
                let limit = if matches!(self.page, Page::Dashboard | Page::Diagnostics) {
                    1300.
                } else {
                    960.
                };
                let id = (
                    egui::IdSalt::new(&self.selected),
                    self.page,
                    self.role,
                    std::mem::discriminant(&self.wizard),
                );
                let inset = ((ui.available_width() - limit) * 0.5).max(0.);
                let area = ui
                    .available_rect_before_wrap()
                    .shrink2(egui::vec2(inset, 0.));
                ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
                    if let Some(start) = self.transition {
                        let amount = start.elapsed().as_secs_f32() / 0.12;
                        if amount < 1. {
                            ui.multiply_opacity(0.75 + 0.25 * amount);
                            ui.ctx().request_repaint();
                        } else {
                            self.transition = None;
                        }
                    }
                    egui::ScrollArea::vertical().id_salt(id).show(ui, |ui| {
                        if let Some(error) = self.profiles.error(&self.selected) {
                            ui.colored_label(
                                warning(),
                                localized!(
                                    "Problem z profilem. Zmiany mogą nie zostać zapisane. {error}",
                                    "Profile error. Changes may not be saved. {error}"
                                ),
                            );
                        }
                        self.browser.messages(ui);
                        if matches!(state.output, output::Status::Failed(_)) {
                            output_ui::status(ui, &state.output, &self.monitor);
                        }
                        if !state.errors.is_empty()
                            && selected.is_some()
                            && self.page != Page::Details
                        {
                            ui.collapsing(
                                RichText::new(tr("Diagnostyka dostępu", "Access diagnostics"))
                                    .color(warning()),
                                |ui| {
                                    for e in &state.errors {
                                        ui.colored_label(warning(), e.to_string());
                                    }
                                },
                            );
                        }
                        if self.page == Page::Details {
                            self.devices(ui, &state);
                        } else if self.page == Page::Customize {
                            let angle = selected.filter(|d| !d.info.kind.pad()).and_then(|d| {
                                let s = &self.sessions[&d.identity].current().settings;
                                s.reading(Role::Steering, &d.axes).map(|r| {
                                    r.physical_input * f32::from(s.rotation.physical) * 0.5
                                })
                            });
                            let previous = self.prefs.appearance.clone();
                            self.editor
                                .show(ui, &mut self.prefs.appearance, selected, angle);
                            if previous != self.prefs.appearance {
                                theme::apply(ui.ctx(), &self.prefs.appearance);
                            }
                        } else if self.page == Page::Preferences {
                            profile_ui::preferences(ui, &mut self.profiles);
                            let old = self.desktop.options.clone();
                            theme::card(ui, |ui| {
                                ui.heading(tr("Praca w tle", "Background operation"));
                                self.desktop.settings(
                                    ui,
                                    if selected.is_some_and(|d| !d.info.kind.pad()) {
                                        &self.selected
                                    } else {
                                        ""
                                    },
                                );
                            });
                            if old != self.desktop.options {
                                self.profiles.save_options(self.desktop.options.clone());
                            }
                            if let Some(e) = &self.scanner.error {
                                ui.colored_label(warning(), e);
                            }
                        } else if self.page == Page::About {
                            profile_ui::about(ui);
                        } else if let Some(d) = selected {
                            self.content(ui, d, &state);
                        } else {
                            self.wizard = Wizard::Choose;
                            if self.page == Page::Diagnostics && !self.selected.is_empty() {
                                ui.colored_label(
                                    ui.visuals().error_fg_color,
                                    tr(
                                        "Błąd wejścia · odłączono kontroler",
                                        "Input Error · controller disconnected",
                                    ),
                                );
                            }
                            ui.heading(tr("Oczekiwanie na kontroler", "Waiting for controller"));
                            ui.label(tr(
                                "Podłącz kontroler lub wybierz go z listy.",
                                "Connect a controller or select one from the list.",
                            ));
                            ui.horizontal_wrapped(|ui| {
                                if ui.add(theme::primary(Page::Details.label())).clicked() {
                                    self.navigate(Page::Details, self.role);
                                }
                                if ui.button(tr("Odśwież", "Refresh")).clicked() {
                                    self.monitor.refresh();
                                }
                            });
                            for error in &state.errors {
                                ui.colored_label(warning(), error.to_string());
                            }
                        }
                    });
                });
            });
        // Commit a slider drag once on release instead of writing every frame.
        if !ui.input(|i| i.pointer.primary_down()) {
            self.flush();
        }
    }
}

fn main() -> eframe::Result {
    let arg = std::env::args_os().nth(1);
    if arg.as_ref().is_some_and(|s| s == "--version" || s == "-V") {
        println!("{TITLE} {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    let mut profiles = profiles::Profiles::load();
    let command = arg.as_deref().and_then(|a| a.to_str()).unwrap_or("");
    let show = command == "--show";
    let transfer = matches!(command, "--import-config" | "--export-config");
    if command == "--check-idle" {
        if let Err(e) = idle::compare(&std::env::args().nth(2).unwrap_or_default(), &mut profiles) {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return Ok(());
    }
    i18n::set(profiles.language());
    if command == "--list" {
        if let Err(error) = input::list()
            && error.kind() != std::io::ErrorKind::BrokenPipe
        {
            eprintln!(
                "{} — {error}",
                tr("Nie udało się wypisać urządzeń", "Could not list devices")
            );
            std::process::exit(1);
        }
        return Ok(());
    }
    let lock_path = std::env::var_os("XDG_RUNTIME_DIR")
        .map(|p| std::path::PathBuf::from(p).join("swcc.lock"))
        .or_else(|| {
            profiles
                .path()
                .and_then(|p| p.parent())
                .map(|p| p.join("swcc.lock"))
        });
    let Some(path) = lock_path else {
        eprintln!("{}", tr("Brak katalogu blokady", "No lock directory"));
        std::process::exit(1)
    };
    let _lock = match std::fs::create_dir_all(path.parent().unwrap()).and_then(|_| {
        std::fs::File::options()
            .create(true)
            .append(true)
            .open(&path)
    }) {
        Ok(file) => match file.try_lock() {
            Ok(()) => file,
            Err(std::fs::TryLockError::WouldBlock) => {
                if transfer {
                    eprintln!("Close ApexInput first");
                    std::process::exit(1);
                }
                if show && let Err(e) = instance::show(&path) {
                    eprintln!("{e}");
                }
                eprintln!("{}", tr("Program już działa", "Already running"));
                return Ok(());
            }
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1)
            }
        },
        Err(e) => {
            eprintln!("{} — {e}", path.display());
            std::process::exit(1)
        }
    };
    if transfer {
        let Some(file) = std::env::args_os().nth(2) else {
            eprintln!("Missing file");
            std::process::exit(2)
        };
        if let Err(e) = profiles.transfer(std::path::Path::new(&file), command == "--import-config")
        {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return Ok(());
    }
    let listener = instance::Listener::start(&path)
        .map_err(|e| eprintln!("{e}"))
        .ok();
    let monitor = Monitor::start();
    let mut desktop = desktop::Desktop::new(
        profiles.options(),
        profiles.path(),
        monitor.emergency_stop(),
    );
    if show || listener.is_none() {
        desktop.hidden = false;
    }
    let app = std::rc::Rc::new(std::cell::RefCell::new(App::new(
        listener, profiles, desktop, monitor,
    )));
    loop {
        {
            let mut app = app.borrow_mut();
            while app.desktop.hidden && !app.desktop.quit {
                match app
                    .desktop
                    .rx
                    .recv_timeout(std::time::Duration::from_millis(200))
                {
                    Ok(a) => app.action(a),
                    Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                        app.action(desktop::Action::Online(false))
                    }
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                }
                app.tick();
            }
            if app.desktop.quit {
                return Ok(());
            }
        }
        // Recreate the native window on demand. Wayland has no portable set_visible(false).
        let window = Window(app.clone());
        eframe::run_native(
            TITLE,
            eframe::NativeOptions {
                run_and_return: true,
                viewport: egui::ViewportBuilder::default()
                    .with_icon(
                        eframe::icon_data::from_png_bytes(include_bytes!("../packaging/swcc.png"))
                            .expect("app icon"),
                    )
                    .with_inner_size([1060., 760.])
                    .with_min_inner_size([720., 510.]),
                ..Default::default()
            },
            Box::new(move |cc| {
                let appearance = window.0.borrow().prefs.appearance.clone();
                theme::apply(&cc.egui_ctx, &appearance);
                let mut app = window.0.borrow_mut();
                app.editor = Default::default();
                app.editor.load(&cc.egui_ctx, &appearance);
                drop(app);
                Ok(Box::new(window))
            }),
        )?;
        if !app.borrow().desktop.hidden {
            return Ok(());
        }
    }
}
struct Window(std::rc::Rc<std::cell::RefCell<App>>);
impl eframe::App for Window {
    fn logic(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        let mut app = self.0.borrow_mut();
        app.tick();
        if std::mem::take(&mut app.desktop.focus) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        if app.desktop.quit || app.desktop.hidden {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        let minimized = ctx.input(|i| i.viewport().minimized == Some(true));
        ctx.request_repaint_after(std::time::Duration::from_millis(
            if minimized
                || matches!(
                    app.page,
                    Page::About | Page::Preferences | Page::Profiles | Page::Details
                )
                || app.selected.is_empty()
            {
                200
            } else {
                32
            },
        ));
    }
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        self.0.borrow_mut().render(ui)
    }
}
