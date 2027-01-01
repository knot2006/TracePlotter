//! Window geometry follows the captured legacy interface; the controller owns its data.
use super::*;

struct DraggedTab {
    session: String,
    grab_offset: f32,
}

struct TabVisual<'a> {
    session: &'a str,
    rect: egui::Rect,
    shapes: std::ops::Range<usize>,
}

impl Window {
    pub(super) fn sync_toolbar(&mut self, config: &Config) {
        self.host = config.host.clone();
        self.toolbar_protocol = config.protocol.clone();
        self.toolbar_port = config.port;
        self.toolbar_interval = config.interval_ms;
    }

    pub(super) fn tabs(
        &mut self,
        ui: &mut egui::Ui,
        snapshot: &Snapshot,
        session: &mut Session,
    ) -> bool {
        let mut changed = false;
        let tab_height = theme::tab_height(ui.ctx());
        // A hairline and some air set the tabs apart from the title bar's menus.
        let top = ui.cursor().min.y;
        ui.painter().hline(
            ui.max_rect().x_range(),
            top,
            egui::Stroke::new(1.0, palette(ui.ctx()).line),
        );
        egui::Frame::new()
            .inner_margin(egui::Margin {
                left: 8,
                right: 8,
                top: 6,
                bottom: 4,
            })
            .show(ui, |ui| {
                ui.spacing_mut().interact_size.y = tab_height;
                ui.style_mut()
                    .text_styles
                    .insert(egui::TextStyle::Button, egui::FontId::proportional(13.0));
                ui.horizontal(|ui| {
                    let strip_width = (ui.available_width() - 120.0).max(100.0);
                    let mut tab_rects = Vec::new();
                    let strip = egui::ScrollArea::horizontal()
                        .id_salt("tabs")
                        .max_width(strip_width)
                        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                let all = fixed_tab(
                                    ui,
                                    "All targets",
                                    session.active == "summary",
                                    false,
                                );
                                if all.clicked() {
                                    self.select(session, "summary".into());
                                    changed = true;
                                }
                                for trace in &snapshot.traces {
                                    let selected = session.active == trace.config.session_id;
                                    let dragging =
                                        egui::DragAndDrop::payload::<DraggedTab>(ui.ctx())
                                            .is_some_and(|drag| {
                                                drag.session == trace.config.session_id
                                            });
                                    let mut drag_started = false;
                                    let hover_id = ui
                                        .scope_id()
                                        .with(("target-tab-hover", &trace.config.session_id));
                                    let hovered = tab_hovered(ui, hover_id);
                                    let status = if trace.alerting {
                                        palette(ui.ctx()).bad
                                    } else if trace.paused {
                                        palette(ui.ctx()).warn
                                    } else {
                                        palette(ui.ctx()).good
                                    };
                                    // The plate is painted behind once the tab's size and hover are known.
                                    let plate = ui.painter().add(egui::Shape::Noop);
                                    let response = egui::Frame::new()
                                        .inner_margin(egui::Margin {
                                            left: 10,
                                            right: 4,
                                            top: 0,
                                            bottom: 0,
                                        })
                                        .show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 6.0;
                                                // The dot's slot is as tall as the tab, so that
                                                // it is centred on the tab and not on the row's
                                                // height before the tab is placed. The host's
                                                // digits sit one and a half pixels below the tab's
                                                // centre; lowered as much, the dot lines up with
                                                // them and covers whole pixels, not blurred halves.
                                                let (rect, _) = ui.allocate_exact_size(
                                                    egui::vec2(9.0, tab_height),
                                                    egui::Sense::hover(),
                                                );
                                                ui.painter().circle_filled(
                                                    rect.center() + egui::vec2(0.0, 1.5),
                                                    4.5,
                                                    status,
                                                );
                                                let mut name = egui::text::LayoutJob::default();
                                                let host = RichText::new(format!(
                                                    "{}  ",
                                                    trace.config.host
                                                ))
                                                .color(if selected || hovered || dragging {
                                                    palette(ui.ctx()).text
                                                } else {
                                                    palette(ui.ctx()).soft
                                                });
                                                for part in [
                                                    host,
                                                    RichText::new(short_protocol(&trace.config))
                                                        .size(12.0)
                                                        .color(if selected {
                                                            palette(ui.ctx()).soft
                                                        } else {
                                                            palette(ui.ctx()).muted
                                                        }),
                                                ] {
                                                    part.append_to(
                                                        &mut name,
                                                        ui.style(),
                                                        egui::FontSelection::Default,
                                                        egui::Align::Center,
                                                    );
                                                }
                                                let tab = ui
                                                    .add_sized(
                                                        [0.0, tab_height],
                                                        egui::Button::new(name)
                                                            .frame(false)
                                                            .sense(egui::Sense::click_and_drag()),
                                                    )
                                                    .on_hover_text("Drag to rearrange tabs");
                                                drag_started = tab.drag_started();
                                                if tab.clicked() {
                                                    self.select(
                                                        session,
                                                        trace.config.session_id.clone(),
                                                    );
                                                    changed = true;
                                                }
                                                if icon_button(
                                                    ui,
                                                    "×",
                                                    &format!("Close {}", trace.config.host),
                                                    24.0,
                                                )
                                                .clicked()
                                                {
                                                    self.erase(trace, false);
                                                }
                                            });
                                        })
                                        .response;
                                    ui.data_mut(|d| d.insert_temp(hover_id, response.rect));
                                    if drag_started {
                                        let grab_offset = ui
                                            .input(|i| i.pointer.press_origin())
                                            .map_or(response.rect.width() * 0.5, |p| {
                                                p.x - response.rect.left()
                                            });
                                        egui::DragAndDrop::set_payload(
                                            ui.ctx(),
                                            DraggedTab {
                                                session: trace.config.session_id.clone(),
                                                grab_offset,
                                            },
                                        );
                                    }
                                    ui.painter().set(
                                        plate,
                                        status_plate_shape(
                                            ui.ctx(),
                                            response.rect,
                                            selected,
                                            response.contains_pointer(),
                                            status,
                                        ),
                                    );
                                    let end = ui.ctx().graphics(|g| {
                                        g.get(ui.layer_id())
                                            .map_or(plate.0 + 1, |list| list.next_idx().0)
                                    });
                                    tab_rects.push(TabVisual {
                                        session: &trace.config.session_id,
                                        rect: response.rect,
                                        shapes: plate.0..end,
                                    });
                                    response
                                        .container_context_menu(|ui| self.target_menu(ui, trace));
                                }
                                if icon_button(ui, "+", "New target", tab_height).clicked() {
                                    self.host.clear();
                                    self.select(session, "summary".into());
                                    self.focus_host = true;
                                    changed = true;
                                }
                            });
                        });
                    if let Some(payload) = egui::DragAndDrop::payload::<DraggedTab>(ui.ctx())
                        && let Some(pointer) = ui.input(|i| i.pointer.interact_pos())
                        && let Some(from) = tab_rects
                            .iter()
                            .position(|tab| tab.session == payload.session)
                    {
                        let inside = strip.inner_rect.contains(pointer);
                        let next = tab_rects
                            .iter()
                            .enumerate()
                            .find(|(i, tab)| *i != from && pointer.x < tab.rect.center().x);
                        let before = next.map(|(_, tab)| tab.session.to_owned());
                        let to = next.map_or(tab_rects.len(), |(i, _)| i);
                        let to = if inside {
                            to - usize::from(from < to)
                        } else {
                            from
                        };
                        paint_tab_drag(
                            ui,
                            strip.inner_rect,
                            &tab_rects,
                            from,
                            to,
                            pointer.x - payload.grab_offset,
                        );
                        if inside && ui.input(|i| i.pointer.primary_released()) {
                            self.runtime
                                .command(Command::MoveTab(payload.session.clone(), before));
                            egui::DragAndDrop::clear_payload(ui.ctx());
                        }
                    } else {
                        for tab in &tab_rects {
                            ui.ctx().animate_value_with_time(
                                egui::Id::unique(("tab-slide", tab.session)),
                                0.0,
                                0.0,
                            );
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let settings =
                            fixed_tab(ui, "Settings", session.active == "settings", true);
                        if settings.clicked() {
                            // A second click closes Settings, back to the tab it was opened from.
                            let next = if session.active == "settings" {
                                self.before_settings
                                    .take()
                                    .unwrap_or_else(|| "summary".into())
                            } else {
                                "settings".into()
                            };
                            self.select(session, next);
                            changed = true;
                        }
                    });
                });
            });
        changed
    }

    fn toolbar_trace<'a>(&self, snapshot: &'a Snapshot) -> Option<&'a TraceView> {
        snapshot.traces.iter().find(|t| {
            t.config.host == self.host.trim()
                && t.config.protocol == self.toolbar_protocol
                && t.config.port == self.toolbar_port
        })
    }

    pub(super) fn toolbar(
        &mut self,
        ui: &mut egui::Ui,
        snapshot: &Snapshot,
        session: &mut Session,
    ) -> bool {
        let mut changed = false;
        egui::Frame::new()
            .inner_margin(egui::Margin::symmetric(12, 8))
            .show(ui, |ui| {
                let width = ui.available_width();
                let compact = width < 900.0;
                let inline_legend = width >= 1300.0;
                ui.spacing_mut().item_spacing = egui::vec2(12.0, 8.0);
                let host_width = if compact {
                    (width - 284.0).max(160.0)
                } else if inline_legend {
                    (width - 920.0).max(160.0)
                } else {
                    (width - 730.0).max(160.0)
                } + if self.toolbar_trace(snapshot).is_none() {
                    if inline_legend { 219.0 } else { 42.0 }
                } else {
                    0.0
                };
                ui.horizontal(|ui| {
                    changed |= self.target_controls(ui, snapshot, session, host_width);
                    if !compact {
                        self.interval_picker(ui, snapshot);
                        changed |= self.span_picker(ui, session);
                        if inline_legend {
                            self.latency_legend(ui, snapshot, session);
                        }
                    }
                });
                if compact {
                    ui.horizontal(|ui| {
                        self.interval_picker(ui, snapshot);
                        changed |= self.span_picker(ui, session);
                    });
                } else if !inline_legend
                    && self.toolbar_trace(snapshot).is_some()
                    && !session.hidden_columns.iter().any(|c| c == "bar")
                {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        self.latency_legend(ui, snapshot, session);
                    });
                }
            });
        changed
    }

    fn latency_legend(&self, ui: &mut egui::Ui, snapshot: &Snapshot, session: &Session) {
        if self.toolbar_trace(snapshot).is_some()
            && !session.hidden_columns.iter().any(|c| c == "bar")
        {
            let (rect, response) =
                ui.allocate_exact_size(egui::vec2(165.0, 22.0), egui::Sense::hover());
            let third = rect.width() / 3.0;
            ui.painter()
                .rect_filled(rect, 0.0, graphs::chart_surface(ui.ctx()));
            for (i, (color, text)) in [
                (palette(ui.ctx()).good, String::new()),
                (
                    palette(ui.ctx()).warn,
                    format!("{}ms", session.settings.warn_ms),
                ),
                (
                    palette(ui.ctx()).bad,
                    format!("{}ms", session.settings.bad_ms),
                ),
            ]
            .into_iter()
            .enumerate()
            {
                let chip = egui::Rect::from_min_size(
                    rect.left_top() + egui::vec2(i as f32 * third, 0.0),
                    egui::vec2(third, rect.height()),
                );
                ui.painter()
                    .rect_filled(chip, 0.0, color.gamma_multiply(ZONE_TINTS[i]));
                ui.painter().text(
                    chip.center(),
                    egui::Align2::CENTER_CENTER,
                    text,
                    egui::FontId::proportional(12.0),
                    color,
                );
            }
            response.on_hover_text(format!(
                "Latency bar zones: yellow from {} ms, red from {} ms",
                session.settings.warn_ms, session.settings.bad_ms
            ));
        }
    }

    fn target_controls(
        &mut self,
        ui: &mut egui::Ui,
        snapshot: &Snapshot,
        session: &mut Session,
        host_width: f32,
    ) -> bool {
        let mut changed = false;
        let input = ui.add_sized(
            [host_width, 32.0],
            egui::TextEdit::singleline(&mut self.host)
                .hint_text("Host or IP, e.g. 1.1.1.1")
                .align(egui::Align2::LEFT_CENTER),
        );
        input.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Host or IP"));
        if self.focus_host {
            input.request_focus();
            self.focus_host = false;
        }
        let old_protocol = self.toolbar_protocol.clone();
        ui.scope(|ui| {
            ui.spacing_mut().combo_width = 184.0;
            protocol(ui, &mut self.toolbar_protocol);
        });
        if self.toolbar_protocol != old_protocol {
            self.toolbar_port = match self.toolbar_protocol.as_str() {
                "udp" => 33434,
                "tcp" => 443,
                _ => 0,
            };
        }
        if matches!(self.toolbar_protocol.as_str(), "udp" | "tcp") {
            ui.add(egui::DragValue::new(&mut self.toolbar_port).range(1..=65535))
                .on_hover_text("Port");
        }
        let current = snapshot.traces.iter().find(|t| {
            t.config.host == self.host.trim()
                && t.config.protocol == self.toolbar_protocol
                && t.config.port == self.toolbar_port
        });
        let running = current.is_some_and(|t| !t.paused);
        let can_start = current.is_some() || !self.host.trim().is_empty();
        let start = ui
            .add_enabled_ui(can_start, |ui| {
                icon_button(
                    ui,
                    if running { "⏸" } else { "▶" },
                    if running {
                        "Pause"
                    } else if current.is_some() {
                        "Resume"
                    } else {
                        "Start trace"
                    },
                    34.0,
                )
            })
            .inner;
        if start.clicked() || (input.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
        {
            if let Some(trace) = current {
                self.runtime
                    .command(Command::Pause(trace.config.session_id.clone()));
            } else if !self.host.trim().is_empty() {
                let mut config = Config::new(self.host.clone(), &session.settings);
                config.protocol = self.toolbar_protocol.clone();
                config.port = self.toolbar_port;
                config.interval_ms = self.toolbar_interval;
                self.select(session, config.session_id.clone());
                self.runtime.command(Command::Open(config));
                changed = true;
            }
        }
        if let Some(trace) = current
            && icon_button(ui, "↻", "Restart trace and erase its history", 30.0).clicked()
        {
            self.erase(trace, true);
        }

        changed
    }

    fn interval_picker(&mut self, ui: &mut egui::Ui, snapshot: &Snapshot) {
        let current = self.toolbar_trace(snapshot);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.label("Interval");
            if interval_input(
                ui,
                "toolbar-interval",
                &mut self.interval_text,
                &mut self.toolbar_interval,
                130.0,
                &mut self.error,
            ) && let Some(trace) = current
            {
                let mut config = trace.config.clone();
                config.interval_ms = self.toolbar_interval;
                self.runtime.command(Command::Edit(config));
            }
        });
    }

    fn span_picker(&mut self, ui: &mut egui::Ui, session: &mut Session) -> bool {
        let mut changed = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.label("Time span");
            let presets = [
                30.0, 60.0, 300.0, 600.0, 1800.0, 3600.0, 21600.0, 86400.0, 604800.0, 2592000.0,
                0.0,
            ];
            let picked = match preset_input(
                ui,
                "span",
                "Time span",
                &mut self.span_text,
                span_label(session.span),
                150.0,
                "e.g. 1.5h",
                &presets.map(span_label),
            ) {
                Some(Picked::Preset(i)) => Some(presets[i]),
                Some(Picked::Typed(text)) => {
                    let span = logic::parse_span(&text);
                    if span.is_none() {
                        self.error =
                            Some("Enter a time span such as 30s, 5m, 1.5h, 2d or all.".into());
                    }
                    span
                }
                None => None,
            };
            if let Some(span) = picked.filter(|s| *s != session.span) {
                session.span = span;
                changed = true;
            }
        });
        changed
    }

    pub(super) fn summary(
        &mut self,
        ui: &mut egui::Ui,
        snapshot: &Snapshot,
        session: &mut Session,
    ) -> bool {
        let mut changed = false;
        egui::ScrollArea::both()
            .max_height((ui.available_height() - 260.0).max(64.0))
            .show(ui, |ui| {
                egui::Grid::new("summary")
                    .spacing([16.0, 10.0])
                    .min_row_height(32.0)
                    .show(ui, |ui| {
                        for label in [
                            "Compare",
                            "",
                            "Target",
                            "IP",
                            "Probe",
                            "Hops",
                            "Loss",
                            "Sent",
                            "Last",
                            "Avg",
                            "Min",
                            "Max",
                            "Jitter",
                            "Round-trip trend",
                        ] {
                            ui.strong(label);
                        }
                        ui.end_row();
                        let header_bottom = ui.cursor().min.y - 5.0;
                        let line_rect = ui.max_rect();
                        ui.painter().hline(
                            line_rect.left()..=line_rect.right().max(ui.min_rect().right()),
                            header_bottom,
                            egui::Stroke::new(1.0, palette(ui.ctx()).line),
                        );
                        for trace in &snapshot.traces {
                            let id = &trace.config.session_id;
                            let mut checked = session.compare.contains(id);
                            if ui
                                .checkbox(&mut checked, "")
                                .on_hover_text(format!("Compare {}", trace.config.host))
                                .changed()
                            {
                                session.compare.retain(|s| s != id);
                                if checked {
                                    session.compare.push(id.clone());
                                }
                                self.runtime
                                    .command(Command::Compare(session.compare.clone()));
                                changed = true;
                            }
                            if icon_button(
                                ui,
                                if trace.paused { "▶" } else { "⏸" },
                                &format!(
                                    "{} {}",
                                    if trace.paused { "Resume" } else { "Pause" },
                                    trace.config.host
                                ),
                                26.0,
                            )
                            .clicked()
                            {
                                self.runtime.command(Command::Pause(id.clone()));
                            }
                            let target = ui.link(&trace.config.host);
                            if target.clicked() {
                                self.select(session, id.clone());
                                changed = true;
                            }
                            target.context_menu(|ui| self.target_menu(ui, trace));
                            ui.label(&trace.addr);
                            ui.label(short_protocol(&trace.config));
                            ui.label(trace.rows.len().to_string());
                            ui.label(format!("{:.1}%", trace.total.loss_pct));
                            ui.label(trace.total.sent.to_string());
                            for value in [
                                trace.total.last,
                                trace.total.avg,
                                trace.total.min,
                                trace.total.max,
                                trace.total.jitter,
                            ] {
                                ui.label(value.map_or_else(|| "–".into(), |v| format!("{v:.1}")));
                            }
                            spark(ui, &trace.spark);
                            ui.end_row();
                        }
                    });
            });
        changed |= self.recent_incidents(ui, snapshot, session);
        changed
    }

    /// Alert windows that overlap across targets, newest first, within the time span.
    fn recent_incidents(
        &mut self,
        ui: &mut egui::Ui,
        snapshot: &Snapshot,
        session: &mut Session,
    ) -> bool {
        let latest = snapshot.traces.iter().map(|t| t.to).fold(0.0, f64::max);
        let from = if session.span > 0.0 {
            latest - session.span
        } else {
            0.0
        };
        let entries = snapshot
            .traces
            .iter()
            .flat_map(|trace| {
                logic::incidents(&trace.events)
                    .into_iter()
                    .map(|incident| logic::TargetIncident {
                        incident,
                        target: trace.config.session_id.clone(),
                        observed_until: trace.to,
                    })
            })
            .filter(|e| e.incident.to.unwrap_or(e.observed_until) >= from)
            .collect();
        let groups = logic::correlate_incidents(entries);
        if groups.is_empty() {
            return false;
        }
        let mut changed = false;
        ui.add_space(8.0);
        egui::CollapsingHeader::new(format!("Recent alert incidents ({})", groups.len().min(10)))
            .id_salt("recent-incidents")
            .show(ui, |ui| {
                ui.weak("Overlapping alert windows across targets. Timing alone does not establish a shared cause.");
                for group in groups.iter().rev().take(10) {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!(
                            "{} · {:.0} s observed ·",
                            time::date_time(group.from),
                            group.to - group.from
                        ));
                        let mut shown = HashSet::new();
                        for entry in &group.entries {
                            if !shown.insert(&entry.target) {
                                continue;
                            }
                            if let Some(trace) =
                                snapshot.traces.iter().find(|t| t.config.session_id == entry.target)
                                && ui.link(&trace.config.host).clicked()
                            {
                                self.select(session, entry.target.clone());
                                changed = true;
                            }
                        }
                        if group.entries.iter().any(|e| e.incident.to.is_none()) {
                            ui.weak("· recovery not recorded for every target");
                        }
                    });
                }
            });
        changed
    }

    pub(super) fn period_bar(
        &mut self,
        ui: &mut egui::Ui,
        snapshot: &Snapshot,
        active: Option<&TraceView>,
        session: &mut Session,
    ) -> bool {
        let mut changed = false;
        egui::Frame::new()
            .inner_margin(egui::Margin::symmetric(0, 4))
            .show(ui, |ui| {
                ui.spacing_mut().interact_size.y = 24.0;
                ui.horizontal(|ui| {
                    ui.small(format!(
                        "{} – {}",
                        time::date_time(snapshot.plot_range[0]),
                        time::date_time(snapshot.plot_range[1])
                    ));
                    if let Some(period) = active.and_then(|t| t.details_period) {
                        ui.small(period.map_or_else(
                            || "· Reading detailed columns…".into(),
                            |(_, to)| format!("· Detailed columns updated {}", time::date_time(to)),
                        ));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add_space(4.0);
                        if let Some(trace) = active {
                            let layout_short = match session.trace_layout {
                                model::TraceLayout::Table => "Table",
                                model::TraceLayout::Stacked => "Stacked",
                                model::TraceLayout::Split => "Split",
                            };
                            changed |= layout_menu(
                                ui,
                                RichText::new(format!("Layout: {layout_short}")).small(),
                                &mut session.trace_layout,
                            );
                            let count = logic::group_events(&trace.events).len();
                            ui.menu_button(RichText::new(format!("Events ({count})")).small(), |ui| {
                                menu_rows(ui);
                                if ui.button("Event list…").clicked() {
                                    self.events_open = true;
                                    ui.close();
                                }
                                changed |= theme::menu_checkbox(ui, &mut session.show_events, "Show events")
                                    .on_hover_text("Mark route changes, alerts and recoveries on the latency graph")
                                    .changed();
                            });
                            if small_button(
                                ui,
                                    if trace.config.alert_latency_ms == 0
                                        && trace.config.alert_loss_pct == 0
                                    {
                                        "Alerts off"
                                    } else {
                                        "Alerts on"
                                    },
                                )
                                .clicked()
                            {
                                self.editing = Some((trace.config.clone(), false));
                            }
                        }
                        if small_button(
                            ui,
                            if session.settings.notifications {
                                "Notifications on"
                            } else {
                                "Notifications off"
                            },
                        )
                        .on_hover_text("Toggle desktop notifications for all targets. Events are still recorded.")
                        .clicked()
                        {
                            session.settings.notifications = !session.settings.notifications;
                            changed = true;
                        }
                        if self.end.is_some() && small_button(ui, "Live").clicked() {
                            self.end = None;
                            self.pinned = None;
                        }
                        if self.pinned.is_some() && small_button(ui, "Unpin").clicked() {
                            self.pinned = None;
                        }
                        if self.selected_event.is_some()
                            && small_button(ui, "Clear event").clicked()
                        {
                            self.selected_event = None;
                        }
                    });
                });
            });
        changed
    }

    pub(super) fn stacked_hops(
        &mut self,
        ui: &mut egui::Ui,
        trace: &TraceView,
        session: &mut Session,
        to: f64,
        budget: f32,
    ) -> bool {
        let mut changed = false;
        struct StackRow<'a> {
            ttl: u8,
            host: &'a str,
            addr: &'a str,
            stats: logic::Stats,
            values: &'a [app::SparkPoint],
        }
        let p = *palette(ui.ctx());
        let rows: Vec<StackRow<'_>> = trace
            .rows
            .iter()
            .map(|r| StackRow {
                ttl: r.ttl,
                host: if r.name.is_empty() {
                    r.addr.as_str()
                } else {
                    r.name.as_str()
                },
                addr: r.addr.as_str(),
                stats: r.stats,
                values: r.spark.as_slice(),
            })
            .chain(
                (session.show_round_trip || trace.rows.is_empty()).then_some(StackRow {
                    ttl: 0,
                    host: trace.config.host.as_str(),
                    addr: trace.addr.as_str(),
                    stats: trace.total,
                    values: trace.spark.as_slice(),
                }),
            )
            .collect();

        egui::Frame::new()
            .fill(p.inset)
            .stroke(egui::Stroke::new(1.0, p.line))
            .corner_radius(6)
            .inner_margin(egui::Margin::same(6))
            .show(ui, |ui| {
                // Top synchronized hover readout strip.
                egui::Frame::new()
                    .fill(p.raised)
                    .corner_radius(4)
                    .inner_margin(egui::Margin::symmetric(8, 4))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 10.0;
                            if let Some(frac) = self.stacked_hover {
                                let spark_from = (to - trace.spark_span).max(0.0);
                                let ts = spark_from + (to - spark_from) * f64::from(frac);
                                ui.label(
                                    RichText::new(time::date_time(ts))
                                        .small()
                                        .strong()
                                        .monospace()
                                        .color(p.text),
                                );
                            } else {
                                ui.label(
                                    RichText::new(
                                        "Hover any hop graph for a synchronized crosshair across all hops",
                                    )
                                    .small()
                                    .color(p.muted),
                                );
                            }
                        });
                    });

                ui.add_space(4.0);
                let scroll_budget = (budget - 44.0).max(60.0);
                let mut next_hover: Option<f32> = None;

                let max_meta = (ui.available_width() * 0.65).max(180.0);
                let min_meta = 160.0_f32.min(max_meta);
                let meta_w = self
                    .stacked_meta_width
                    .or(session.stacked_meta_width)
                    .unwrap_or(270.0)
                    .clamp(min_meta, max_meta);
                let scroll = egui::ScrollArea::vertical()
                    .id_salt("stacked-hops-scroll")
                    .max_height(scroll_budget)
                    .min_scrolled_height(scroll_budget)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        let row_h = 48.0;
                        for row in &rows {
                            let selected = self.selected.contains(&row.ttl);
                            let (row_rect, row_resp) = ui.allocate_exact_size(
                                egui::vec2(ui.available_width(), row_h),
                                egui::Sense::click(),
                            );
                            if selected {
                                ui.painter().rect_filled(
                                    row_rect,
                                    3.0,
                                    p.accent.gamma_multiply(0.10),
                                );
                            }
                            ui.painter().hline(
                                row_rect.x_range(),
                                row_rect.bottom(),
                                egui::Stroke::new(1.0, p.line.gamma_multiply(0.75)),
                            );

                            let meta_rect = egui::Rect::from_min_max(
                                row_rect.min,
                                egui::pos2(row_rect.left() + meta_w, row_rect.bottom()),
                            );
                            ui.painter().vline(
                                meta_rect.right(),
                                row_rect.y_range(),
                                egui::Stroke::new(1.0, p.line),
                            );

                            let tag = if row.ttl == 0 {
                                "RT".to_owned()
                            } else {
                                row.ttl.to_string()
                            };
                            ui.painter().circle_filled(
                                egui::pos2(meta_rect.left() + 18.0, meta_rect.center().y),
                                10.0,
                                latency_color(ui.ctx(), row.stats.avg, &session.settings),
                            );
                            ui.painter().text(
                                egui::pos2(meta_rect.left() + 18.0, meta_rect.center().y),
                                egui::Align2::CENTER_CENTER,
                                &tag,
                                egui::FontId::proportional(12.0),
                                ui.visuals().extreme_bg_color,
                            );

                            let host_rect = egui::Rect::from_min_max(
                                egui::pos2(meta_rect.left() + 36.0, meta_rect.top() + 4.0),
                                egui::pos2(meta_rect.right() - 78.0, meta_rect.bottom() - 4.0),
                            );
                            let mut host_ui = ui.new_child(
                                egui::UiBuilder::new()
                                    .max_rect(host_rect)
                                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
                            );
                            host_ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 1.0;
                                if row.host != row.addr {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(row.host).strong().color(p.text),
                                        )
                                        .truncate()
                                        .selectable(false),
                                    );
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(row.addr)
                                                .small()
                                                .monospace()
                                                .color(p.muted),
                                        )
                                        .truncate()
                                        .selectable(false),
                                    );
                                } else {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(row.addr)
                                                .strong()
                                                .monospace()
                                                .color(p.text),
                                        )
                                        .truncate()
                                        .selectable(false),
                                    );
                                }
                            });

                            let stats_rect = egui::Rect::from_min_max(
                                egui::pos2(meta_rect.right() - 74.0, meta_rect.top() + 4.0),
                                egui::pos2(meta_rect.right() - 8.0, meta_rect.bottom() - 4.0),
                            );
                            let mut stats_ui = ui.new_child(
                                egui::UiBuilder::new()
                                    .max_rect(stats_rect)
                                    .layout(egui::Layout::right_to_left(egui::Align::Center)),
                            );
                            stats_ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 1.0;
                                ui.with_layout(
                                    egui::Layout::top_down(egui::Align::Max),
                                    |ui| {
                                        let last_str = row.stats.last.map_or_else(
                                            || "LOSS".into(),
                                            |v| {
                                                if v < 10.0 {
                                                    format!("{v:.1} ms")
                                                } else {
                                                    format!("{v:.0} ms")
                                                }
                                            },
                                        );
                                        let last_color = row.stats.last.map_or(p.bad, |v| {
                                            latency_color(ui.ctx(), Some(v), &session.settings)
                                        });
                                        ui.label(
                                            RichText::new(last_str)
                                                .small()
                                                .strong()
                                                .monospace()
                                                .color(last_color),
                                        );
                                        let loss_color = if row.stats.loss_pct >= 10.0 {
                                            p.bad
                                        } else if row.stats.loss_pct > 0.0 {
                                            p.warn
                                        } else {
                                            p.muted
                                        };
                                        ui.label(
                                            RichText::new(format!("{:.0}%", row.stats.loss_pct))
                                                .small()
                                                .monospace()
                                                .color(loss_color),
                                        );
                                    },
                                );
                            });

                            let graph_rect = egui::Rect::from_min_max(
                                egui::pos2(meta_rect.right() + 6.0, row_rect.top() + 4.0),
                                egui::pos2(row_rect.right() - 6.0, row_rect.bottom() - 4.0),
                            );
                            if graph_rect.width() > 4.0
                                && let Some(pos) = row_resp.hover_pos()
                                && graph_rect.contains(pos)
                            {
                                next_hover = Some(
                                    ((pos.x - graph_rect.left()) / graph_rect.width())
                                        .clamp(0.0, 1.0),
                                );
                            }
                            draw_hop_spark(
                                ui.painter(),
                                ui.ctx(),
                                graph_rect,
                                row.values,
                                trace.spark_slots,
                                &session.settings,
                                session.graph_style,
                                self.stacked_hover,
                                true,
                            );
                            if let Some(frac) = self.stacked_hover
                                && !egui::Popup::is_any_open(ui.ctx())
                                && !row.values.is_empty()
                                && ui.clip_rect().contains(graph_rect.center())
                            {
                                let (slot, index) =
                                    spark_hover_slot(frac, row.values.len(), trace.spark_slots);
                                let cap = trace.spark_slots.max(row.values.len()).max(1);
                                let cx = graph_rect.left()
                                    + slot as f32 / cap.saturating_sub(1).max(1) as f32
                                        * graph_rect.width();
                                let tip = match index.map(|i| row.values[i]) {
                                    Some(app::SparkPoint::Reply(v)) => {
                                        let text = if v < 10.0 {
                                            format!("{v:.1} ms")
                                        } else {
                                            format!("{v:.0} ms")
                                        };
                                        let color =
                                            latency_color(ui.ctx(), Some(v), &session.settings);
                                        Some((text, color))
                                    }
                                    Some(app::SparkPoint::Loss) => Some(("LOSS".to_owned(), p.bad)),
                                    Some(app::SparkPoint::Empty) | None => None,
                                };
                                if let Some((text, color)) = tip {
                                    let flip = cx + 84.0 > graph_rect.right();
                                    let (anchor, pivot) = if flip {
                                        (
                                            egui::pos2(cx - 8.0, graph_rect.center().y),
                                            egui::Align2::RIGHT_CENTER,
                                        )
                                    } else {
                                        (
                                            egui::pos2(cx + 8.0, graph_rect.center().y),
                                            egui::Align2::LEFT_CENTER,
                                        )
                                    };
                                    egui::Area::new(ui.scope_id().with(("stacked-tip", row.ttl)))
                                        .order(egui::Order::Tooltip)
                                        .interactable(false)
                                        .fixed_pos(anchor)
                                        .pivot(pivot)
                                        .show(ui.ctx(), |ui| {
                                            egui::Frame::popup(ui.style())
                                                .fill(p.raised)
                                                .inner_margin(egui::Margin::symmetric(7, 3))
                                                .show(ui, |ui| {
                                                    ui.style_mut().wrap_mode =
                                                        Some(egui::TextWrapMode::Extend);
                                                    ui.label(RichText::new(text).color(color));
                                                });
                                        });
                                }
                            }

                            if row_resp.clicked() {
                                self.selected = vec![row.ttl];
                            }
                        }
                    });

                let divider_x = scroll.inner_rect.left() + meta_w;
                let splitter_rect = egui::Rect::from_center_size(
                    egui::pos2(divider_x, scroll.inner_rect.center().y),
                    egui::vec2(8.0, scroll.inner_rect.height()),
                );
                let splitter = ui.interact(
                    splitter_rect,
                    ui.scope_id().with("stacked-meta-splitter"),
                    egui::Sense::click_and_drag(),
                );
                if splitter.hovered() || splitter.dragged() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                    ui.painter().vline(
                        divider_x,
                        scroll.inner_rect.y_range(),
                        egui::Stroke::new(2.0, p.accent),
                    );
                }
                if splitter.double_clicked() {
                    self.stacked_meta_width = None;
                    session.stacked_meta_width = None;
                    changed = true;
                } else if splitter.dragged() {
                    self.stacked_meta_width =
                        Some((meta_w + splitter.drag_delta().x).clamp(min_meta, max_meta));
                } else if splitter.drag_stopped()
                    && let Some(w) = self.stacked_meta_width.take()
                {
                    session.stacked_meta_width = Some(w);
                    changed = true;
                }

                if self.stacked_hover != next_hover {
                    self.stacked_hover = next_hover;
                    ui.ctx().request_repaint();
                }
            });
        changed
    }

    /// Every grouped event of the open tab, newest first, with alert incidents above them.
    /// Clicking an event shows its moment on the graph; the list stays open for the next.
    pub(super) fn event_list(
        &mut self,
        ctx: &egui::Context,
        trace: &TraceView,
        [from, to]: [f64; 2],
        span: &mut f64,
    ) {
        let all = logic::group_events(&trace.events);
        let kinds = [
            (None, "All"),
            (Some("route"), "Route changes"),
            (Some("alert"), "Alerts"),
            (Some("recover"), "Recoveries"),
        ];
        let mut open = self.events_open;
        let mut jump = None;
        egui::Window::new(format!("Events — {}", trace.config.host))
            .id(egui::Id::unique("event-list"))
            .open(&mut open)
            .collapsible(false)
            .default_size([780.0, 480.0])
            .min_size([420.0, 240.0])
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (kind, label) in kinds {
                        let count = all
                            .iter()
                            .filter(|e| kind.is_none_or(|k| e["kind"] == k))
                            .count();
                        if ui
                            .selectable_label(
                                self.events_filter == kind,
                                format!("{label} ({count})"),
                            )
                            .clicked()
                        {
                            self.events_filter = kind;
                        }
                    }
                    ui.separator();
                    ui.checkbox(&mut self.events_in_period, "Only the displayed period");
                });
                let incidents: Vec<_> = logic::incidents(&trace.events)
                    .into_iter()
                    .filter(|i| i.from <= to && i.to.unwrap_or(to) >= from)
                    .collect();
                if !incidents.is_empty() {
                    ui.add_space(4.0);
                    egui::CollapsingHeader::new(format!(
                        "Alert incidents in the displayed period ({})",
                        incidents.len()
                    ))
                    .id_salt("event-list-incidents")
                    .default_open(true)
                    .show(ui, |ui| {
                        for incident in incidents {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(time::date_time(incident.from))
                                        .monospace()
                                        .color(palette(ui.ctx()).soft),
                                );
                                ui.label(match incident.to {
                                    Some(end) => {
                                        format!("{:.0} s until recovery", end - incident.from)
                                    }
                                    None => "no recovery recorded".into(),
                                });
                                ui.weak(incident.text);
                            });
                        }
                    });
                }
                ui.separator();
                let shown: Vec<&Value> = all
                    .iter()
                    .rev()
                    .filter(|e| self.events_filter.is_none_or(|k| e["kind"] == k))
                    .filter(|e| {
                        !self.events_in_period
                            || (from..=to).contains(&e["t"].as_f64().unwrap_or(0.0))
                    })
                    .collect();
                if shown.is_empty() {
                    ui.add_space(12.0);
                    ui.weak(if all.is_empty() {
                        "No route changes or alerts recorded yet."
                    } else {
                        "No events match this filter."
                    });
                    return;
                }
                ui.weak("Click an event to show its moment on the graph.");
                ui.add_space(2.0);
                let ctx = ui.ctx().clone();
                egui_extras::TableBuilder::new(ui)
                    .id_salt("event-list-table")
                    .striped(true)
                    .sense(egui::Sense::click())
                    .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                    .column(egui_extras::Column::exact(150.0))
                    .column(egui_extras::Column::exact(120.0))
                    .column(egui_extras::Column::remainder().clip(true))
                    .header(22.0, |mut row| {
                        for title in ["Time", "Type", "Details"] {
                            row.col(|ui| {
                                ui.label(
                                    RichText::new(title).small().color(palette(ui.ctx()).muted),
                                );
                            });
                        }
                    })
                    .body(|body| {
                        body.rows(26.0, shown.len(), |mut row| {
                            let event = shown[row.index()];
                            let chosen = self
                                .selected_event
                                .as_ref()
                                .is_some_and(|s| graphs::same_event(s, event));
                            row.set_selected(chosen);
                            let color = graphs::event_color(&ctx, event);
                            let label = logic::event_label(event);
                            let (kind, details) = match label.split_once(": ") {
                                Some((kind, details)) => (kind.to_owned(), details.to_owned()),
                                None => (label.clone(), String::new()),
                            };
                            // Selectable text would take the click from the row.
                            row.col(|ui| {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(time::date_time(
                                            event["t"].as_f64().unwrap_or(0.0),
                                        ))
                                        .monospace()
                                        .color(palette(ui.ctx()).soft),
                                    )
                                    .selectable(false),
                                );
                            });
                            row.col(|ui| {
                                let (rect, _) = ui.allocate_exact_size(
                                    egui::vec2(14.0, 14.0),
                                    egui::Sense::hover(),
                                );
                                ui.painter().circle_filled(rect.center(), 4.0, color);
                                ui.add(
                                    egui::Label::new(RichText::new(kind).color(color))
                                        .selectable(false),
                                );
                            });
                            row.col(|ui| {
                                ui.add(egui::Label::new(details).truncate().selectable(false));
                            });
                            if row.response().on_hover_text(&label).clicked() {
                                jump = Some(event.clone());
                            }
                        });
                    });
            });
        self.events_open = open;
        if let Some(event) = jump {
            self.jump_to_event(trace, span, event);
        }
    }

    pub(super) fn history_slider(
        &mut self,
        ui: &mut egui::Ui,
        snapshot: &Snapshot,
        session: &Session,
    ) {
        let (first, last) = graphs::navigation(snapshot);
        if last <= first {
            return;
        }
        egui::Frame::new()
            .inner_margin(egui::Margin::symmetric(0, 5))
            .show(ui, |ui| {
                let mut end = self.end.unwrap_or(last);
                ui.spacing_mut().slider_width = ui.available_width();
                // Green while following live data, the accent while looking back in history.
                let strength = if theme::current(ui.ctx()).is_glass() {
                    1.0
                } else {
                    0.75
                };
                let fill = if self.end.is_none() {
                    palette(ui.ctx()).good.gamma_multiply(strength)
                } else {
                    palette(ui.ctx()).accent.gamma_multiply(strength)
                };
                // With less history than the time span there is nothing to scroll back to, and
                // egui centres the handle of an empty range, so the range is widened to keep the
                // handle at the live end and the slider is disabled.
                let oldest = (first + session.span).min(last);
                let response = filled_slider(
                    ui,
                    egui::Slider::new(&mut end, oldest.min(last - 1.0)..=last),
                    session.span > 0.0 && oldest < last,
                    fill,
                )
                .on_hover_text("History position");
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Slider, true, "History position")
                });
                if response.changed() {
                    self.end = (end < last).then_some(end);
                }
            });
    }

    /// Settings as MonoCode lays them out: sections listed on the left, one page each, with
    /// grouped rows that put the name and its explanation beside the control.
    pub(super) fn settings(&mut self, ui: &mut egui::Ui, session: &mut Session) -> bool {
        let mut changed = false;
        let height = ui.available_height();
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let nav = egui::Frame::new()
                .fill(ui.visuals().panel_fill)
                .inner_margin(egui::Margin::symmetric(8, 12))
                .show(ui, |ui| {
                    ui.set_width(200.0);
                    ui.set_min_height(height - 24.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        for (index, (title, _)) in SETTINGS_PAGES.iter().enumerate() {
                            if nav_row(ui, title, self.settings_page == index).clicked() {
                                self.settings_page = index;
                            }
                        }
                    });
                });
            // The wheel scrolls the page from anywhere on the settings tab, the navigation
            // included, and the area fills the tab so the space below a short page reacts too.
            let mut area = egui::ScrollArea::vertical()
                .id_salt(("settings-scroll", self.settings_page))
                .auto_shrink([false, false])
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden);
            if nav.response.contains_pointer() {
                let wheel = ui.input(|i| i.smooth_scroll_delta.y);
                if wheel != 0.0 {
                    area = area.vertical_scroll_offset((self.settings_scroll - wheel).max(0.0));
                }
            }
            let shown = area.show(ui, |ui| {
                // The page is centred in the space beside the navigation. The scroll area
                // takes the row's horizontal layout, so the page sets its own.
                let width = (ui.available_width() - 64.0).clamp(240.0, 720.0);
                let side = ((ui.available_width() - width) / 2.0).max(0.0);
                ui.vertical(|ui| {
                    ui.add_space(28.0);
                    ui.horizontal(|ui| {
                        ui.add_space(side);
                        ui.vertical(|ui| {
                            ui.set_width(width);
                            let (title, description) = SETTINGS_PAGES[self.settings_page];
                            page_header(ui, title, description);
                            changed |= self.settings_body(ui, session);
                            ui.add_space(32.0);
                        });
                    });
                });
            });
            self.settings_scroll = shown.state.clamped_offset().y;
        });
        changed
    }

    fn settings_body(&mut self, ui: &mut egui::Ui, session: &mut Session) -> bool {
        let mut changed = false;
        let s = &mut session.settings;
        match self.settings_page {
            0 => {
                settings_group(ui, "Probe", "", |ui| {
                    setting(
                        ui,
                        "Packet type",
                        "",
                        |ui| protocol(ui, &mut s.protocol),
                        &mut changed,
                    );
                    setting(
                        ui,
                        "Interval",
                        "",
                        |ui| {
                            interval_input(
                                ui,
                                "default-interval",
                                &mut self.default_interval_text,
                                &mut s.interval_ms,
                                150.0,
                                &mut self.error,
                            )
                        },
                        &mut changed,
                    );
                    changed |= number_setting(
                        ui,
                        "Wait for replies",
                        "At least the interval",
                        &mut s.timeout_ms,
                        100..=10000,
                        " ms",
                    );
                    changed |= number_setting(
                        ui,
                        "Packet size",
                        "The whole IP packet; TCP ignores it",
                        &mut s.packet_size,
                        48..=1024,
                        " bytes",
                    );
                });
                settings_group(
                    ui,
                    "Alerts",
                    "Raised when the round trip's latest probes go over a limit. 0 switches a limit off.",
                    |ui| {
                        changed |= number_setting(
                            ui,
                            "Average latency over",
                            "",
                            &mut s.alert_latency_ms,
                            0..=60000,
                            " ms",
                        );
                        changed |= number_setting(
                            ui,
                            "Packet loss of at least",
                            "",
                            &mut s.alert_loss_pct,
                            0..=100,
                            " %",
                        );
                        changed |= number_setting(
                            ui,
                            "Over the last",
                            "An alert waits until it has this much",
                            &mut s.alert_seconds,
                            1..=3600,
                            " s",
                        );
                    },
                );
            }
            1 => {
                settings_group(
                    ui,
                    "",
                    "Changes apply immediately and are remembered.",
                    |ui| {
                        setting(
                            ui,
                            "Theme",
                            "Dark uses neutral panels; Glass uses charcoal and green accents.",
                            |ui| {
                                let previous = session.theme;
                                egui::ComboBox::from_id_salt("native-theme-choice")
                                    .selected_text(session.theme.label())
                                    .show_ui(ui, |ui| {
                                        for theme in [Theme::Dark, Theme::Glass] {
                                            ui.selectable_value(
                                                &mut session.theme,
                                                theme,
                                                theme.label(),
                                            );
                                        }
                                    })
                                    .response
                                    .widget_info(|| {
                                        egui::WidgetInfo::labeled(
                                            egui::Role::ComboBox,
                                            true,
                                            "Theme",
                                        )
                                    });
                                if session.theme != previous {
                                    apply_theme(ui.ctx(), session.theme);
                                    theme::set_transparency(
                                        ui.ctx(),
                                        if session.theme == Theme::Dark {
                                            session.dark_transparency
                                        } else {
                                            session.transparency
                                        },
                                    );
                                    ui.ctx().request_repaint();
                                }
                                session.theme != previous
                            },
                            &mut changed,
                        );
                        setting(
                            ui,
                            "Transparency",
                            "How much of the desktop shows through. Windows 11 and KDE Plasma blur it.",
                            |ui| {
                                ui.spacing_mut().slider_width = 160.0;
                                // The slider follows the value already applied, not the
                                // saved session, which catches up only after a save.
                                let mut percent = (1.0 - theme::opacity(ui.ctx())) * 100.0;
                                // The setting's row lays out from the right: the value, then the slider.
                                ui.label(format!("{percent:.0} %"));
                                let response = filled_slider(
                                    ui,
                                    egui::Slider::new(&mut percent, 0.0..=70.0),
                                    true,
                                    palette(ui.ctx()).accent,
                                );
                                response.widget_info(|| {
                                    egui::WidgetInfo::labeled(
                                        egui::Role::Slider,
                                        true,
                                        "Transparency",
                                    )
                                });
                                if response.changed() {
                                    theme::set_transparency(ui.ctx(), percent / 100.0);
                                }
                                // A drag is saved once, when it ends, rather than every frame.
                                let done = response.drag_stopped()
                                    || (response.changed() && !response.dragged());
                                if done {
                                    if session.theme == Theme::Dark {
                                        session.dark_transparency = 1.0 - theme::opacity(ui.ctx());
                                    } else {
                                        session.transparency = 1.0 - theme::opacity(ui.ctx());
                                    }
                                }
                                done
                            },
                            &mut changed,
                        );
                        setting(
                            ui,
                            "Graph style",
                            "How latency and jitter samples are drawn, including exports.",
                            |ui| {
                                let previous = session.graph_style;
                                egui::ComboBox::from_id_salt("native-graph-style")
                                    .selected_text(session.graph_style.label())
                                    .show_ui(ui, |ui| {
                                        for style in [
                                            model::GraphStyle::Steps,
                                            model::GraphStyle::Straight,
                                            model::GraphStyle::Dots,
                                        ] {
                                            ui.selectable_value(
                                                &mut session.graph_style,
                                                style,
                                                style.label(),
                                            );
                                        }
                                    })
                                    .response
                                    .widget_info(|| {
                                        egui::WidgetInfo::labeled(
                                            egui::Role::ComboBox,
                                            true,
                                            "Graph style",
                                        )
                                    });
                                session.graph_style != previous
                            },
                            &mut changed,
                        );
                    },
                );
                settings_group(
                    ui,
                    "Latency colours",
                    "Where the table, the bars and the graphs turn from green to yellow and from yellow to red.",
                    |ui| {
                        changed |=
                            number_setting(ui, "Yellow from", "", &mut s.warn_ms, 1..=10000, " ms");
                        changed |=
                            number_setting(ui, "Red from", "", &mut s.bad_ms, 2..=60000, " ms");
                    },
                );
                s.bad_ms = s.bad_ms.max(s.warn_ms + 1);
            }
            2 => {
                settings_group(ui, "Hop list", "", |ui| {
                    changed |= switch_setting(
                        ui,
                        "Show Round trip row",
                        "Show a separate RT summary row below the hops in table and stacked views.",
                        &mut session.show_round_trip,
                    );
                });
                settings_group(ui, "Compare graph", "", |ui| {
                    changed |= switch_setting(
                        ui,
                        "Loss bars in each target's colour",
                        "Otherwise red, as on a hop's graph",
                        &mut s.loss_by_target,
                    );
                });
                settings_group(
                    ui,
                    "Hop table columns",
                    "Also under View > Columns and a right-click on the table's header.",
                    |ui| {
                        for (id, label) in COLUMNS {
                            let mut visible = !session.hidden_columns.iter().any(|c| c == id);
                            if switch_setting(
                                ui,
                                label,
                                column_title(id).unwrap_or(""),
                                &mut visible,
                            ) {
                                session.hidden_columns.retain(|c| c != id);
                                if !visible {
                                    session.hidden_columns.push(id.into());
                                }
                                changed = true;
                            }
                        }
                    },
                );
            }
            3 => {
                settings_group(ui, "", "", |ui| {
                    changed |= switch_setting(
                        ui,
                        "Desktop notifications",
                        "For alerts and route changes. Both are listed under Events of their tab either way.",
                        &mut s.notifications,
                    );
                });
            }
            4 => {
                settings_group(ui, "", "", |ui| {
                    changed |= number_setting(
                        ui,
                        "Keep per target",
                        "Every round, on disk; older days are deleted",
                        &mut s.history_days,
                        1..=365,
                        " days",
                    );
                });
                settings_note(
                    ui,
                    "A day of history takes about 35 MB per target at an interval of one second. The newest day is held in the window; older periods are read from disk when the time span reaches them.",
                );
            }
            5 => {
                let before = self.background;
                ui.add_enabled_ui(self.tray.is_some(), |ui| {
                    settings_group(ui, "", "", |ui| {
                        switch_setting(
                            ui,
                            "Close to tray",
                            "The window's × button keeps monitoring running",
                            &mut self.background.close_to_tray,
                        );
                        switch_setting(
                            ui,
                            "Minimize to tray",
                            "Minimizing hides the window to the tray",
                            &mut self.background.minimize_to_tray,
                        );
                    });
                });
                if (before.close_to_tray, before.minimize_to_tray)
                    != (
                        self.background.close_to_tray,
                        self.background.minimize_to_tray,
                    )
                    && let Err(e) = self.background.save()
                {
                    self.error = Some(format!("Background setting was not changed: {e}"));
                    self.background = before;
                }
                if cfg!(windows) {
                    let mut startup = self.startup;
                    ui.add_enabled_ui(tray::startup_available(), |ui| {
                        settings_group(ui, "Start at sign-in", "", |ui| {
                            if switch_setting(ui, "Start when I sign in to Windows", "Restores running targets in the tray. Re-enable if you move the portable exe. Unavailable in demo mode.", &mut startup) {
                                match tray::set_startup(startup) {
                                    Ok(()) => self.startup = tray::startup(),
                                    Err(e) => self.error = Some(format!("Background setting was not changed: {e}")),
                                }
                            }
                        });
                    });
                }
                if self.tray.is_none() {
                    settings_note(
                        ui,
                        "The system tray is unavailable on this desktop. Closing the window exits the app.",
                    );
                } else if tray::wayland() {
                    settings_note(
                        ui,
                        "On Wayland the window is minimized rather than hidden, as Wayland does not let apps hide their windows.",
                    );
                }
            }
            6 => {
                let address = self.runtime.read().mcp_url.clone();
                settings_group(ui, "", "", |ui| {
                    changed |= switch_setting(
                        ui,
                        "Allow AI agents to connect",
                        "Tools > AI agents turns this on and off as well",
                        &mut session.mcp,
                    );
                    changed |= number_setting(
                        ui,
                        "Port",
                        "On the loopback address only",
                        &mut s.mcp_port,
                        1024..=65535,
                        "",
                    );
                    setting(
                        ui,
                        "Address",
                        "",
                        |ui| {
                            ui.label(
                                RichText::new(address.as_deref().unwrap_or("Not running"))
                                    .monospace()
                                    .color(palette(ui.ctx()).soft),
                            );
                            false
                        },
                        &mut changed,
                    );
                });
            }
            7 => {
                settings_group(ui, "", "", |ui| {
                    setting(
                        ui,
                        "Raw sockets",
                        if is_elevated() {
                            "TracePlotter may open them"
                        } else {
                            "Not allowed yet"
                        },
                        |ui| {
                            if is_elevated() {
                                ui.label(RichText::new("Allowed").color(palette(ui.ctx()).good));
                            } else if ui
                                .add_enabled(
                                    !self.busy && can_elevate(),
                                    egui::Button::new("Allow and restart…"),
                                )
                                .clicked()
                            {
                                self.runtime.command(Command::Save);
                                self.save_window(ui.ctx());
                                self.job(ui.ctx(), || Job::Restart(spawn_elevated()));
                            }
                            false
                        },
                        &mut changed,
                    );
                });
            }
            _ => {
                settings_group(ui, "", "", |ui| {
                    changed |= switch_setting(
                        ui,
                        "Check for updates at startup",
                        "",
                        &mut session.check_updates,
                    );
                    setting(
                        ui,
                        concat!("TracePlotter ", env!("CARGO_PKG_VERSION")),
                        "Native egui preview",
                        |ui| {
                            if ui
                                .add_enabled(!self.busy, egui::Button::new("Check for updates…"))
                                .clicked()
                            {
                                self.update_check(ui.ctx(), UpdateCheck::Manual);
                            }
                            false
                        },
                        &mut changed,
                    );
                });
                settings_group(ui, "Reset", "", |ui| {
                    setting(
                        ui,
                        "Restore default settings",
                        "Probe, display, alert and history settings; targets stay",
                        |ui| {
                            let reset = ui
                                .add(egui::Button::new(
                                    RichText::new("Restore defaults").color(palette(ui.ctx()).bad),
                                ))
                                .clicked();
                            if reset {
                                s.clone_from(&Session::default().settings);
                            }
                            reset
                        },
                        &mut changed,
                    );
                });
            }
        }
        changed
    }
}

fn icon_button(ui: &mut egui::Ui, glyph: &str, label: &str, size: f32) -> egui::Response {
    let vector = matches!(glyph, "⏸" | "▶" | "↻" | "×");
    // Start or resume is filled with the accent, pause with amber while a trace runs; the
    // restart arrow is amber too, as it erases history.
    let fill = match glyph {
        "⏸" => Some(palette(ui.ctx()).warn),
        "▶" => Some(palette(ui.ctx()).accent),
        _ => None,
    };
    let button = egui::Button::new(
        RichText::new(if vector { "" } else { glyph }).size(if glyph == "×" {
            16.0
        } else {
            14.0
        }),
    )
    // New target sits among the tabs, so it takes their rounded-square plate.
    .corner_radius(if glyph == "+" { 6 } else { size as u8 / 2 })
    .frame(glyph != "×");
    // The frameless close cross takes the tab's height, so it shares the tab's centre.
    let height = if glyph == "×" {
        theme::tab_height(ui.ctx())
    } else {
        size
    };
    // A button is otherwise at least as tall as the theme's controls, which would stretch a
    // small round button, such as the summary's, into a pill.
    let response = ui
        .scope(|ui| {
            ui.spacing_mut().interact_size = egui::vec2(size, height);
            ui.spacing_mut().button_padding = egui::Vec2::ZERO;
            if let Some(fill) = fill {
                let widgets = &mut ui.visuals_mut().widgets;
                for (state, brightness) in [
                    (&mut widgets.inactive, 0.0),
                    (&mut widgets.hovered, 0.20),
                    (&mut widgets.active, 0.32),
                ] {
                    state.weak_bg_fill = fill.lerp_to_gamma(Color32::WHITE, brightness);
                    state.bg_stroke = egui::Stroke::NONE;
                }
            } else if glyph == "↻" {
                let highlight = palette(ui.ctx()).text;
                let widgets = &mut ui.visuals_mut().widgets;
                for (state, strength) in [(&mut widgets.hovered, 0.18), (&mut widgets.active, 0.26)]
                {
                    state.weak_bg_fill = highlight.gamma_multiply(strength);
                    state.bg_stroke = egui::Stroke::NONE;
                }
            } else if glyph == "+" {
                let resting = plate_fill(ui.ctx(), false, false);
                let highlight = palette(ui.ctx()).text;
                let widgets = &mut ui.visuals_mut().widgets;
                widgets.inactive.weak_bg_fill = resting;
                widgets.inactive.bg_stroke = egui::Stroke::NONE;
                for (state, strength) in [(&mut widgets.hovered, 0.12), (&mut widgets.active, 0.18)]
                {
                    state.weak_bg_fill = highlight.gamma_multiply(strength);
                    state.bg_stroke = egui::Stroke::NONE;
                }
            }
            ui.add_sized([size, height], button)
        })
        .inner;
    let center = response.rect.center();
    let color = match glyph {
        _ if fill.is_some() => palette(ui.ctx()).surface,
        "↻" => palette(ui.ctx()).warn,
        _ => ui.visuals().text_color(),
    };
    if glyph == "⏸" {
        for x in [-3.5, 3.5] {
            ui.painter().rect_filled(
                egui::Rect::from_center_size(center + egui::vec2(x, 0.0), egui::vec2(3.0, 11.0)),
                0.0,
                color,
            );
        }
    } else if glyph == "▶" {
        ui.painter().add(egui::Shape::convex_polygon(
            vec![
                center + egui::vec2(-4.0, -6.0),
                center + egui::vec2(6.0, 0.0),
                center + egui::vec2(-4.0, 6.0),
            ],
            color,
            egui::Stroke::NONE,
        ));
    } else if glyph == "×" {
        let color = if response.hovered() {
            palette(ui.ctx()).text
        } else {
            palette(ui.ctx()).muted
        };
        for d in [egui::vec2(3.5, 3.5), egui::vec2(3.5, -3.5)] {
            ui.painter()
                .line_segment([center - d, center + d], egui::Stroke::new(1.5, color));
        }
    } else if glyph == "↻" {
        let points = (0..20)
            .map(|i| {
                let angle = 0.4 + i as f32 / 19.0 * 5.1;
                center + egui::vec2(angle.cos(), angle.sin()) * 7.0
            })
            .collect();
        ui.painter()
            .add(egui::Shape::line(points, egui::Stroke::new(1.5, color)));
        ui.painter().line_segment(
            [
                center + egui::vec2(2.0, -8.0),
                center + egui::vec2(7.0, -5.0),
            ],
            egui::Stroke::new(1.5, color),
        );
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    response.on_hover_text(label)
}
/// The probe interval as a typed field with the usual presets, as the toolbar, the
/// defaults for new targets and the probe dialog all offer it. Returns whether it changed.
pub(super) fn interval_input(
    ui: &mut egui::Ui,
    id: &str,
    text: &mut String,
    value: &mut u64,
    width: f32,
    error: &mut Option<String>,
) -> bool {
    let presets = [500, 1000, 2500, 5000, 10000];
    let before = *value;
    match preset_input(
        ui,
        id,
        "Interval",
        text,
        interval_label(*value),
        width,
        "e.g. 750ms",
        &presets.map(interval_label),
    ) {
        Some(Picked::Preset(i)) => *value = presets[i],
        Some(Picked::Typed(typed)) => match logic::parse_interval(&typed) {
            Some(ms) => *value = ms,
            None => *error = Some("Enter an interval such as 750ms or 2s.".into()),
        },
        None => {}
    }
    *value != before
}
enum Picked {
    Preset(usize),
    Typed(String),
}
/// A field to type in with a ▾ list of presets, as the legacy `<input list>`. It shows
/// `shown` until it is edited; typed text is returned once Enter or a click elsewhere
/// commits it, so the caller parses it.
#[allow(clippy::too_many_arguments)]
fn preset_input(
    ui: &mut egui::Ui,
    id: &str,
    name: &str,
    text: &mut String,
    shown: String,
    width: f32,
    hint: &str,
    presets: &[String],
) -> Option<Picked> {
    let mut picked = None;
    let visuals = ui.visuals().widgets.inactive;
    let frame = egui::Frame::new()
        .fill(ui.visuals().extreme_bg_color)
        .stroke(visuals.bg_stroke)
        .corner_radius(visuals.corner_radius)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let height = ui.spacing().interact_size.y;
            // Settings aligns controls from the right, but a preset field always puts its
            // text first and its arrow last, just like the same control in the toolbar.
            ui.allocate_ui_with_layout(
                egui::vec2(width, height),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.add_space(8.0);
                    let field = ui.add_sized(
                        [width - 34.0, height],
                        egui::TextEdit::singleline(text)
                            .id_salt(id)
                            .hint_text(hint)
                            .frame(egui::Frame::NONE)
                            .align(egui::Align2::LEFT_CENTER),
                    );
                    field.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::Role::TextInput, true, name)
                    });
                    // Escape gives up the edit; the field shows `shown` again on the next frame.
                    if field.lost_focus() && !ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        if *text != shown {
                            picked = Some(Picked::Typed(text.trim().to_owned()));
                        }
                    } else if !field.has_focus() {
                        *text = shown.clone();
                    }
                    let (rect, arrow) =
                        ui.allocate_exact_size(egui::vec2(26.0, height), egui::Sense::click());
                    let c = rect.center();
                    ui.painter().add(egui::Shape::convex_polygon(
                        vec![
                            c + egui::vec2(-4.5, -2.5),
                            c + egui::vec2(4.5, -2.5),
                            c + egui::vec2(0.0, 3.0),
                        ],
                        if arrow.hovered() {
                            palette(ui.ctx()).text
                        } else {
                            palette(ui.ctx()).soft
                        },
                        egui::Stroke::NONE,
                    ));
                    arrow.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::Role::Button, true, "Presets")
                    });
                    (field, arrow)
                },
            )
            .inner
        });
    let (field, arrow) = frame.inner;
    // As an HTML input with a datalist: the presets open on a click into the field as well
    // as on the arrow. They stay open while the pointer is over them, so a pick still lands
    // after the field has lost focus, and close on a click elsewhere, Escape or a pick.
    let state = field.id.with("presets");
    let (mut open, list): (bool, Option<egui::Rect>) =
        ui.data(|d| d.get_temp(state)).unwrap_or_default();
    if arrow.clicked() {
        open = !open;
    } else if field.clicked() || field.gained_focus() {
        open = true;
    }
    // The pointer's own position: the list is on a layer above this one, which
    // `rect_contains_pointer` would count as covering it.
    let over_list = list.is_some_and(|r| {
        ui.input(|i| i.pointer.interact_pos())
            .is_some_and(|p| r.contains(p))
    });
    if ui.input(|i| i.key_pressed(egui::Key::Escape))
        || (ui.input(|i| i.pointer.any_pressed())
            && !frame.response.contains_pointer()
            && !over_list)
    {
        open = false;
    }
    let mut keep_open = open;
    let popup_frame = theme::dropdown_frame(ui);
    let popup_width = frame.response.rect.width();
    let list = egui::Popup::from_response(&frame.response)
        .id(state.with("popup"))
        .kind(egui::PopupKind::Menu)
        .layout(egui::Layout::top_down_justified(egui::Align::Min))
        .close_behavior(egui::PopupCloseBehavior::IgnoreClicks)
        .open_bool(&mut keep_open)
        .width(popup_width)
        .frame(popup_frame)
        .show(|ui| {
            theme::dropdown_rows(ui);
            ui.set_width((popup_width - popup_frame.total_margin().sum().x).max(0.0));
            for (i, preset) in presets.iter().enumerate() {
                if ui.selectable_label(*preset == shown, preset).clicked() {
                    picked = Some(Picked::Preset(i));
                }
            }
        })
        .map(|r| r.response.rect);
    if let Some(Picked::Preset(i)) = picked {
        // The field then loses focus; with the pick as its text, that is not a new entry.
        text.clone_from(&presets[i]);
        open = false;
        field.surrender_focus();
    }
    ui.data_mut(|d| d.insert_temp(state, (open && keep_open, list)));
    picked
}
/// MonoCode's title tabs dim together at rest and use a neutral selected plate.
fn plate_fill(ctx: &egui::Context, selected: bool, hovered: bool) -> Color32 {
    let strength = if selected {
        0.10
    } else if hovered {
        0.07
    } else {
        0.04 * 0.65
    };
    palette(ctx).text.gamma_multiply(strength)
}

/// Layout stays fixed during a drag so shifted neighbors cannot change the drop threshold.
fn paint_tab_drag(
    ui: &egui::Ui,
    clip: egui::Rect,
    tabs: &[TabVisual<'_>],
    from: usize,
    to: usize,
    left: f32,
) {
    let source = &tabs[from];
    let left = left.clamp(
        tabs[0].rect.left(),
        tabs[tabs.len() - 1].rect.right() - source.rect.width(),
    );
    let delta = egui::vec2(left - source.rect.left(), 0.0);
    let lifted = source.rect.translate(delta);
    let painter = ui
        .ctx()
        .layer_painter(egui::LayerId::new(
            egui::Order::Tooltip,
            egui::Id::unique("dragged-target-tab"),
        ))
        .with_clip_rect(clip);
    painter.rect_filled(
        lifted.translate(egui::vec2(0.0, 2.0)),
        6.0,
        Color32::from_black_alpha(65),
    );
    painter.rect(
        lifted,
        6.0,
        palette(ui.ctx()).raised,
        egui::Stroke::new(1.0, palette(ui.ctx()).edge),
        egui::StrokeKind::Inside,
    );
    let mut lifted_shapes = Vec::new();
    for (i, tab) in tabs.iter().enumerate() {
        let shift = if i > from && i <= to {
            -(source.rect.width() + 6.0)
        } else if i >= to && i < from {
            source.rect.width() + 6.0
        } else {
            0.0
        };
        let shift = ui.ctx().animate_value_with_time(
            egui::Id::unique(("tab-slide", tab.session)),
            shift,
            0.12,
        );
        ui.ctx().graphics_mut(|g| {
            let list = g.entry(ui.layer_id());
            for index in tab.shapes.clone() {
                list.mutate_shape(egui::layers::ShapeIdx(index), |shape| {
                    if i == from {
                        // Reuse the actual tab's plate, text, status and close icon on top.
                        let mut lifted_shape =
                            std::mem::replace(&mut shape.shape, egui::Shape::Noop);
                        lifted_shape.translate(delta);
                        lifted_shapes.push(lifted_shape);
                    } else {
                        shape.shape.translate(egui::vec2(shift, 0.0));
                    }
                });
            }
        });
    }
    painter.extend(lifted_shapes);
}

fn tab_hovered(ui: &egui::Ui, id: egui::Id) -> bool {
    ui.data(|d| d.get_temp::<egui::Rect>(id))
        .is_some_and(|rect| ui.rect_contains_pointer(rect))
}

/// The status wash fades across the plate while selection and hover stay distinct.
fn status_plate_shape(
    ctx: &egui::Context,
    rect: egui::Rect,
    selected: bool,
    hovered: bool,
    color: Color32,
) -> egui::Shape {
    let strength = if selected {
        0.24
    } else if hovered {
        0.17
    } else {
        0.09
    };
    let mut tint = egui::epaint::Mesh::default();
    let tint_at = |pos: egui::Pos2| {
        let progress = ((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
        color.gamma_multiply(egui::lerp(strength..=0.015, progress))
    };
    tint.colored_vertex(rect.center(), tint_at(rect.center()));
    let radius = 6.0_f32.min(rect.width() * 0.5).min(rect.height() * 0.5);
    for (corner, center) in [
        rect.right_top() + egui::vec2(-radius, radius),
        rect.right_bottom() + egui::vec2(-radius, -radius),
        rect.left_bottom() + egui::vec2(radius, -radius),
        rect.left_top() + egui::vec2(radius, radius),
    ]
    .into_iter()
    .enumerate()
    {
        for step in 0..=8 {
            let angle = (corner as f32 - 1.0 + step as f32 / 8.0) * std::f32::consts::FRAC_PI_2;
            let pos = center + radius * egui::vec2(angle.cos(), angle.sin());
            tint.colored_vertex(pos, tint_at(pos));
        }
    }
    let count = tint.vertices.len() as u32 - 1;
    for index in 1..=count {
        tint.add_triangle(0, index, index % count + 1);
    }
    egui::Shape::Vec(vec![
        plate_shape(ctx, rect, selected, hovered),
        egui::Shape::mesh(tint),
    ])
}
/// History and transparency share a rail whose fill ends at the circular handle's centre.
fn filled_slider(
    ui: &mut egui::Ui,
    slider: egui::Slider<'_>,
    enabled: bool,
    fill: Color32,
) -> egui::Response {
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = 20.0;
        ui.visuals_mut().selection.bg_fill = fill;
        // egui extends a rounded rail's fill by its corner radius. Keep that overhang out of
        // the translucent handle, without changing the surrounding controls' rounded corners.
        ui.visuals_mut().widgets.inactive.corner_radius = egui::CornerRadius::ZERO;
        if theme::current(ui.ctx()).is_glass() {
            let handle = palette(ui.ctx()).text;
            let widgets = &mut ui.visuals_mut().widgets;
            // The rail and the resting handle share this fill, so the rim is what marks the handle.
            widgets.inactive.bg_fill = handle.gamma_multiply(0.16);
            widgets.inactive.fg_stroke = egui::Stroke::new(2.0, handle);
            for state in [&mut widgets.hovered, &mut widgets.active] {
                state.bg_fill = handle;
                state.bg_stroke = egui::Stroke::NONE;
            }
        }
        ui.add_enabled(enabled, slider.show_value(false).trailing_fill(true))
    })
    .inner
}
/// A neutral rounded plate shared by target and fixed tabs.
fn plate_shape(
    ctx: &egui::Context,
    rect: egui::Rect,
    selected: bool,
    hovered: bool,
) -> egui::Shape {
    egui::epaint::RectShape::new(
        rect,
        6.0,
        plate_fill(ctx, selected, hovered),
        egui::Stroke::NONE,
        egui::StrokeKind::Inside,
    )
    .into()
}
/// All targets or Settings: a plate with its mark, as the targets' tabs have.
fn fixed_tab(ui: &mut egui::Ui, label: &str, selected: bool, gear: bool) -> egui::Response {
    let hover_id = ui.scope_id().with(("fixed-tab-hover", label));
    let hovered = tab_hovered(ui, hover_id);
    let plate = ui.painter().add(egui::Shape::Noop);
    let text = RichText::new(format!("     {label}")).color(if selected || hovered {
        palette(ui.ctx()).text
    } else {
        palette(ui.ctx()).soft
    });
    let response = ui
        .scope(|ui| {
            let response = ui.add_sized(
                [
                    if gear { 104.0 } else { 120.0 },
                    theme::tab_height(ui.ctx()),
                ],
                egui::Button::new(text).frame(false),
            );
            tab_icon(ui, &response, label, gear);
            response
        })
        .inner;
    ui.data_mut(|d| d.insert_temp(hover_id, response.rect));
    ui.painter().set(
        plate,
        plate_shape(ui.ctx(), response.rect, selected, response.hovered()),
    );
    response
}
/// A list or gear mark at the left of a fixed tab, painted because the bundled fonts
/// have no such glyphs.
fn tab_icon(ui: &egui::Ui, response: &egui::Response, label: &str, gear: bool) {
    // The padding that makes room for the mark is not part of the accessible name.
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Tab, true, label));
    let color = ui.style().interact(response).text_color();
    let center = egui::pos2(response.rect.left() + 16.0, response.rect.center().y);
    let stroke = egui::Stroke::new(1.5, color);
    if gear {
        for i in 0..8 {
            let angle = i as f32 * std::f32::consts::FRAC_PI_4;
            let dir = egui::vec2(angle.cos(), angle.sin());
            ui.painter().line_segment(
                [center + dir * 4.0, center + dir * 6.5],
                egui::Stroke::new(2.0, color),
            );
        }
        ui.painter().circle_stroke(center, 4.0, stroke);
    } else {
        for y in [-4.0, 0.0, 4.0] {
            ui.painter()
                .hline(center.x - 5.5..=center.x + 5.5, center.y + y, stroke);
        }
    }
}
pub(super) fn short_protocol(config: &Config) -> String {
    match config.protocol.as_str() {
        "winicmp" => {
            if cfg!(windows) {
                "ICMP·WIN".into()
            } else {
                "ICMP·PING".into()
            }
        }
        "icmp" => "ICMP".into(),
        _ => format!("{}:{}", config.protocol.to_uppercase(), config.port),
    }
}
fn interval_label(ms: u64) -> String {
    format!(
        "{} {}",
        ms as f64 / 1000.0,
        if ms == 1000 { "second" } else { "seconds" }
    )
}
/// The sections of Settings, in their navigation order, with each page's description.
const SETTINGS_PAGES: [(&str, &str); 9] = [
    (
        "New targets",
        "What a new tab starts with. Open tabs keep their own: change those in the toolbar and under Trace.",
    ),
    (
        "Appearance",
        "The theme, transparency, graph style and latency colours.",
    ),
    (
        "Display",
        "The comparison graph and the hop table's columns.",
    ),
    ("Notifications", "Desktop notifications for this computer."),
    (
        "History",
        "How long every target's rounds are kept on disk.",
    ),
    (
        "Background monitoring",
        "Monitoring and alerts continue while the window is hidden. Reopen it from the tray icon. File > Exit and stop monitoring, or the tray's exit item, ends the app.",
    ),
    (
        "AI agents",
        "Lets AI agents on this computer read the traces, start new ones and pause them, through an MCP server on the loopback address. Web pages and other machines cannot reach it.",
    ),
    (
        "Raw sockets",
        if cfg!(windows) {
            "ICMP (raw socket), UDP and TCP need Administrator rights. ICMP (Windows API) does not."
        } else {
            "ICMP (raw socket), UDP and TCP use raw sockets, which Linux allows with CAP_NET_RAW. ICMP (ping socket) does not."
        },
    ),
    ("Updates", "Releases are published on the project page."),
];

/// A section in the settings navigation: clear at rest, lit on hover, filled when chosen.
fn nav_row(ui: &mut egui::Ui, title: &str, selected: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(184.0, 30.0), egui::Sense::click());
    let fill = if selected {
        if theme::current(ui.ctx()) == Theme::Glass {
            ui.visuals().selection.bg_fill
        } else {
            palette(ui.ctx()).text.gamma_multiply(0.10)
        }
    } else if response.hovered() {
        palette(ui.ctx()).text.gamma_multiply(0.05)
    } else {
        Color32::TRANSPARENT
    };
    let glass = theme::current(ui.ctx()).is_glass();
    let stroke = if selected && glass {
        egui::Stroke::new(1.0, palette(ui.ctx()).accent.gamma_multiply(0.7))
    } else {
        egui::Stroke::NONE
    };
    ui.painter()
        .rect(rect, 6.0, fill, stroke, egui::StrokeKind::Inside);
    ui.painter().text(
        rect.left_center() + egui::vec2(10.0, 0.0),
        egui::Align2::LEFT_CENTER,
        title,
        egui::FontId::proportional(14.0),
        if selected && glass {
            palette(ui.ctx()).accent_light
        } else if selected || response.hovered() {
            palette(ui.ctx()).text
        } else {
            palette(ui.ctx()).soft
        },
    );
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, selected, title));
    response
}

fn page_header(ui: &mut egui::Ui, title: &str, description: &str) {
    ui.label(
        RichText::new(title)
            .size(20.0)
            .color(palette(ui.ctx()).text),
    );
    ui.add_space(6.0);
    ui.label(
        RichText::new(description)
            .size(13.0)
            .color(palette(ui.ctx()).muted),
    );
    ui.add_space(8.0);
}

/// A titled box of rows: a faint fill and hairline border, as MonoCode's settings groups.
fn settings_group(ui: &mut egui::Ui, title: &str, note: &str, rows: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(16.0);
    if !title.is_empty() {
        ui.label(
            RichText::new(title)
                .size(13.0)
                .color(palette(ui.ctx()).text),
        );
    }
    if !note.is_empty() {
        ui.label(
            RichText::new(note)
                .size(12.0)
                .color(palette(ui.ctx()).muted),
        );
    }
    if !title.is_empty() || !note.is_empty() {
        ui.add_space(8.0);
    }
    egui::Frame::new()
        // Glass sinks its groups a shade below the panel, as cards set into a frosted pane.
        .fill(if theme::current(ui.ctx()) == Theme::Glass {
            Color32::from_black_alpha(56)
        } else {
            palette(ui.ctx()).text.gamma_multiply(0.03)
        })
        .stroke(egui::Stroke::new(
            1.0,
            palette(ui.ctx()).text.gamma_multiply(0.10),
        ))
        .corner_radius(12)
        .inner_margin(egui::Margin::symmetric(16, 0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            rows(ui);
        });
}

fn settings_note(ui: &mut egui::Ui, text: &str) {
    ui.add_space(14.0);
    ui.label(
        RichText::new(text)
            .size(12.0)
            .color(palette(ui.ctx()).muted),
    );
}

/// An on/off switch: the accent when on, a grey track when off.
fn switch(ui: &mut egui::Ui, on: &mut bool, label: &str) -> egui::Response {
    let (rect, mut response) = ui.allocate_exact_size(egui::vec2(36.0, 20.0), egui::Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let t = ui.ctx().animate_bool_responsive(response.id, *on);
    let track = if ui.is_enabled() {
        palette(ui.ctx())
            .text
            .gamma_multiply(0.2)
            .lerp_to_gamma(palette(ui.ctx()).accent, t)
    } else {
        palette(ui.ctx()).text.gamma_multiply(0.1)
    };
    ui.painter().rect_filled(rect, 10.0, track);
    let x = egui::lerp(rect.left() + 10.0..=rect.right() - 10.0, t);
    // Glass greys the knob while off, so on and off differ by more than the track.
    let knob = if theme::current(ui.ctx()).is_glass() {
        palette(ui.ctx()).muted.lerp_to_gamma(Color32::WHITE, t)
    } else {
        palette(ui.ctx()).text
    };
    ui.painter()
        .circle_filled(egui::pos2(x, rect.center().y), 8.0, knob);
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Switch, ui.is_enabled(), *on, label)
    });
    response
}

fn switch_setting(ui: &mut egui::Ui, label: &str, note: &str, on: &mut bool) -> bool {
    let mut changed = false;
    setting(
        ui,
        label,
        note,
        |ui| switch(ui, on, label).changed(),
        &mut changed,
    );
    changed
}

/// One row of a settings group: the name and its explanation on the left, the control on
/// the right, and a hairline above every row but the first.
fn setting(
    ui: &mut egui::Ui,
    label: &str,
    note: &str,
    widget: impl FnOnce(&mut egui::Ui) -> bool,
    changed: &mut bool,
) {
    if ui.cursor().min.y > ui.max_rect().min.y + 1.0 {
        let y = ui.cursor().min.y;
        ui.painter().hline(
            ui.max_rect().x_range(),
            y,
            egui::Stroke::new(1.0, palette(ui.ctx()).text.gamma_multiply(0.05)),
        );
    }
    ui.add_space(12.0);
    let label_width = (ui.available_width() - 200.0).max(120.0);
    // The row is as tall as its text, at least a control's height, and both sides are
    // centred in it, so a label lines up with its control.
    let note_height = if note.is_empty() {
        0.0
    } else {
        2.0 + ui
            .painter()
            .layout(
                note.into(),
                egui::FontId::proportional(12.0),
                palette(ui.ctx()).muted,
                label_width,
            )
            .size()
            .y
    };
    let label_height = ui
        .painter()
        .layout(
            label.into(),
            egui::FontId::proportional(13.0),
            palette(ui.ctx()).text,
            label_width,
        )
        .size()
        .y;
    let height = (label_height + note_height).max(28.0);
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), height),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            // Given its full height, the text block centres in the row like the control.
            let label_response = ui
                .allocate_ui(egui::vec2(label_width, label_height + note_height), |ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        let response = ui.label(
                            RichText::new(label)
                                .size(13.0)
                                .color(palette(ui.ctx()).text),
                        );
                        if !note.is_empty() {
                            ui.label(
                                RichText::new(note)
                                    .size(12.0)
                                    .color(palette(ui.ctx()).muted),
                            );
                        }
                        response
                    })
                    .inner
                })
                .inner;
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                *changed |= widget(ui);
            })
            .response
            .labelled_by(label_response.id);
        },
    );
    ui.add_space(12.0);
}

fn number_setting<T: egui::emath::Numeric>(
    ui: &mut egui::Ui,
    label: &str,
    note: &str,
    value: &mut T,
    range: std::ops::RangeInclusive<T>,
    suffix: &str,
) -> bool {
    let mut changed = false;
    setting(
        ui,
        label,
        note,
        |ui| {
            ui.spacing_mut().interact_size.y = 24.0;
            let response = ui.add(egui::DragValue::new(value).range(range).suffix(suffix));
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, label));
            response.changed()
        },
        &mut changed,
    );
    changed
}
