use super::*;
pub enum ResultKind {
    Checked(Option<updates::Update>),
    Downloaded(updates::Ready),
}
impl App {
    pub fn check_updates(&mut self, ctx: &Context, download: bool) {
        if self.update_job.is_some() || self.ready.is_some() {
            return;
        }
        let release = self.available.clone();
        let (tx, rx) = channel();
        let cx = ctx.clone();
        self.update_job = Some(rx);
        self.update_note = if download {
            "Downloading and verifying…"
        } else {
            "Checking GitHub… "
        }
        .into();
        thread::spawn(move || {
            let r = if download {
                updates::fetch(release.unwrap()).map(ResultKind::Downloaded)
            } else {
                updates::check().map(ResultKind::Checked)
            };
            let _ = tx.send(r);
            cx.request_repaint();
        });
    }
    pub fn poll_update(&mut self) {
        let Some(job) = &self.update_job else { return };
        let result = match job.try_recv() {
            Ok(r) => r,
            Err(TryRecvError::Empty) => return,
            Err(_) => Err(anyhow::anyhow!("Check interrupted")),
        };
        self.update_job = None;
        match result {
            Ok(ResultKind::Checked(r)) => {
                self.update_note = r
                    .as_ref()
                    .map(|u| format!("Fynroll {} is available.", u.version))
                    .unwrap_or_else(|| "You’re up to date.".into());
                self.available = r;
            }
            Ok(ResultKind::Downloaded(r)) => {
                self.ready = Some(r);
                self.update_note = "Verified. Restart when you’re ready.".into();
            }
            Err(e) => self.update_note = e.to_string(),
        }
    }
    pub fn preferences(&mut self, ui: &mut Ui) {
        let w = ui.available_width();
        let side = if w < 800. { 168. } else { 205. };
        ui.horizontal(|ui| {
            ui.label(text("Settings", 31., WHITE).font(bold(31.)));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(text(
                    format!("Fynroll   /   {}", updates::VERSION),
                    13.,
                    DIM,
                ));
            });
        });
        ui.add_space(13.);
        let region = ui.available_rect_before_wrap();
        let left = Rect::from_min_size(region.min, vec2(side, region.height()));
        ui.scope_builder(UiBuilder::new().max_rect(left), |ui| {
            let entries = [
                ("Capture", "monitor"),
                ("Audio", "sound"),
                ("Shortcuts", "keys"),
                ("Notifications", "bell"),
                ("General", "settings"),
                ("Updates", "update"),
            ];
            for (i, (title, icon)) in entries.iter().enumerate() {
                if i == 0 || i == 4 {
                    if i == 4 {
                        ui.add_space(9.);
                    }
                    ui.label(
                        text(if i == 0 { "REPLAY" } else { "APPLICATION" }, 11., DIM)
                            .font(bold(11.)),
                    );
                }
                let (rect, res) = ui.allocate_exact_size(vec2(side, 42.), Sense::click());
                let res = res.on_hover_cursor(CursorIcon::PointingHand);
                if res.clicked() && self.tab != i {
                    self.tab = i;
                    self.tab_at = std::time::Instant::now();
                }
                let t = ui.ctx().animate_bool_with_time(res.id, self.tab == i, 0.18);
                let hover =
                    ui.ctx()
                        .animate_bool_with_time(res.id.with("hover"), res.hovered(), 0.14);
                let p = ui.painter();
                let fg = DIM.lerp_to_gamma(WHITE, hover).lerp_to_gamma(GREEN, t);
                p.rect_filled(
                    rect,
                    10.,
                    BG.lerp_to_gamma(PANEL, hover)
                        .lerp_to_gamma(Color32::from_rgb(39, 53, 35), t),
                );
                design::icon(p, rect.left_center() + vec2(23., 0.), icon, fg, 0.89);
                p.text(
                    rect.left_center() + vec2(45. + 2. * t, 0.),
                    Align2::LEFT_CENTER,
                    *title,
                    bold(15.),
                    fg,
                );
                if i == 5 && self.available.is_some() {
                    p.circle_filled(rect.right_center() - vec2(17., 0.), 4., GREEN);
                }
            }
        });
        let t = (self.tab_at.elapsed().as_secs_f32() / 0.22).min(1.);
        if t < 1. {
            ui.ctx().request_repaint();
        }
        let body = Rect::from_min_max(pos2(left.right() + 20., region.top()), region.max)
            .translate(vec2(0., 8. * (1. - t).powi(3)));
        ui.scope_builder(UiBuilder::new().max_rect(body).id_salt(("settings-tab",self.tab)),|ui|{
ui.set_opacity(1.-0.5*(1.-t).powi(2));
ScrollArea::vertical().id_salt(("content",self.tab)).auto_shrink([false,false]).show(ui,|ui|{
ui.set_width((ui.available_width()-12.).max(300.));
match self.tab{
0=>{panel(ui,|ui|self.controls(ui));panel(ui,|ui|self.video_controls(ui));}
1=>panel(ui,|ui|self.audio_controls(ui)),
2=>self.replay_keys(ui),
3=>self.notifications(ui),
4=>{self.startup.panel(ui);panel(ui,|ui|{
ui.label(text("Clip library",20.,WHITE).font(bold(20.)));
ui.label(text(self.dir.display().to_string(),14.,DIM));
if btn(ui,"Open clips folder",165.,36.,false).clicked(){open(&self.dir);}
ui.separator();
ui.label(text("Closing the window keeps replay running. Use Quit in the Windows tray to stop recording.",14.,DIM));
});}
_=>self.options(ui)
}
});
});
    }
    fn notifications(&mut self, ui: &mut Ui) {
        let feedback = &mut self.c.options.feedback;
        panel(ui, |ui| {
            switch(ui, "Clip sound", &mut feedback.enabled);
            ui.label(text("Play a confirmation when a clip is saved.", 13., DIM));
            ui.add_enabled_ui(feedback.enabled, |ui| {
                label(ui, "SOUND");
                feedback.tone = segments(ui, "tone", &["Chime", "Soft", "Ping"], feedback.tone);
                ui.add_space(5.);
                level(ui, "Volume", &mut feedback.volume);
            });
        });
        panel(ui, |ui| {
            switch(ui, "On-screen popup", &mut feedback.banner);
            ui.add_enabled_ui(feedback.banner, |ui| {
                label(ui, "POSITION");
                feedback.corner = segments(
                    ui,
                    "position",
                    &["Top right", "Top left", "Bottom right", "Bottom left"],
                    feedback.corner,
                );
                label(ui, "DURATION");
                feedback.duration = segments(
                    ui,
                    "duration",
                    &["Short", "Normal", "Long"],
                    feedback.duration,
                );
            });
        });
        ui.horizontal(|ui| {
            ui.add_enabled_ui(
                feedback.banner || (feedback.enabled && feedback.volume > 0),
                |ui| {
                    if btn(ui, "Preview", 118., 38., true).clicked() {
                        notify::show(
                            0,
                            if self.c.screen {
                                &self.c.label
                            } else {
                                &self.c.id
                            },
                            self.c.screen,
                            *feedback,
                        );
                    }
                },
            );
            if btn(ui, "Reset", 96., 38., false).clicked() {
                *feedback = Default::default();
            }
        });
    }
    fn replay_keys(&mut self, ui: &mut Ui) {
        Frame::new()
            .fill(PANEL)
            .corner_radius(16)
            .inner_margin(20)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(text("Replay shortcuts", 19., WHITE).font(bold(19.)));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button(text("Reset", 13., PURPLE)).clicked() {
                            self.c.keys = shortcuts::initial(30);
                            self.c.seconds = 30;
                        }
                    });
                });
                ui.label(text(
                    "Pick the Save button duration and set global shortcuts.",
                    13.,
                    DIM,
                ));
                ui.add_space(3.);
                let width = ui.available_width();
                let mods_width = (width - 159.).clamp(89., 152.);
                let key_width = width - 78. - mods_width;
                ui.horizontal(|ui| {
                    for (w, t) in [(62., "SAVE"), (mods_width, "MODIFIER"), (key_width, "KEY")] {
                        let (r, _) = ui.allocate_exact_size(vec2(w, 16.), Sense::hover());
                        ui.painter()
                            .text(r.left_center(), Align2::LEFT_CENTER, t, bold(11.), DIM);
                    }
                });
                for (i, seconds) in LENGTHS.into_iter().enumerate() {
                    let mut key = self.c.keys[i];
                    let assigned = key.code != 0;
                    let blocked = assigned
                        && self.active
                        && !self.waiting
                        && !self.rebinding
                        && !self.registered[i];
                    let filled = self.active && self.secs >= seconds && self.registered[i];
                    ui.push_id(("shortcut", i), |ui| {
                        ui.horizontal(|ui| {
                            let active = self.c.seconds == seconds;
                            let (r, res) = ui.allocate_exact_size(vec2(62., 34.), Sense::click());
                            let t = ui.ctx().animate_bool_with_time(res.id, active, 0.16);
                            let p = ui.painter();
                            p.rect_filled(r, 8., INPUT.lerp_to_gamma(GREEN, t));
                            p.text(
                                r.center(),
                                Align2::CENTER_CENTER,
                                format!("{seconds} s"),
                                bold(14.),
                                WHITE.lerp_to_gamma(BG, t),
                            );
                            if res
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .on_hover_text("Use for Save clip")
                                .clicked()
                            {
                                self.c.seconds = seconds;
                            }
                            ui.spacing_mut().interact_size.y = 34.;
                            ui.spacing_mut().combo_width = 60.;
                            ComboBox::from_id_salt("mods")
                                .width(mods_width)
                                .truncate()
                                .selected_text(text(
                                    shortcuts::MODS[key.mods as usize],
                                    13.,
                                    if key.mods == 0 { DIM } else { WHITE },
                                ))
                                .show_ui(ui, |ui| {
                                    for (j, name) in shortcuts::MODS.iter().enumerate() {
                                        let mut choice = key;
                                        choice.mods = j as u32;
                                        let taken = choice.code != 0
                                            && self
                                                .c
                                                .keys
                                                .iter()
                                                .enumerate()
                                                .any(|(idx, k)| idx != i && *k == choice);
                                        if ui
                                            .add_enabled(
                                                !taken,
                                                SelectableLabel::new(
                                                    choice.mods == key.mods,
                                                    *name,
                                                ),
                                            )
                                            .clicked()
                                        {
                                            key.mods = choice.mods;
                                            if !key.valid() {
                                                key.code = 0;
                                            }
                                            ui.close_menu();
                                        }
                                    }
                                });
                            let color = if blocked {
                                Color32::LIGHT_RED
                            } else if !assigned {
                                DIM
                            } else if filled {
                                GREEN
                            } else {
                                WHITE
                            };
                            ComboBox::from_id_salt("key")
                                .width(key_width)
                                .truncate()
                                .selected_text(text(
                                    if assigned { key.name() } else { "—".into() },
                                    14.,
                                    color,
                                ))
                                .show_ui(ui, |ui| {
                                    if ui.selectable_label(!assigned, "Clear").clicked() {
                                        key = Default::default();
                                    }
                                    for code in (0x70..=0x87).chain(65..=90).chain(48..=57) {
                                        let choice = shortcuts::Key {
                                            code,
                                            mods: key.mods,
                                        };
                                        if !choice.valid() {
                                            continue;
                                        }
                                        let used = self
                                            .c
                                            .keys
                                            .iter()
                                            .enumerate()
                                            .any(|(idx, k)| idx != i && *k == choice);
                                        if ui
                                            .add_enabled(
                                                !used,
                                                SelectableLabel::new(
                                                    key.code == code,
                                                    choice.name(),
                                                ),
                                            )
                                            .on_disabled_hover_text("Assigned to another duration")
                                            .clicked()
                                        {
                                            key = choice;
                                            ui.close_menu();
                                        }
                                    }
                                });
                        });
                        if blocked {
                            ui.label(text(
                                format!("{} is unavailable. Try another shortcut.", key.label()),
                                12.,
                                Color32::LIGHT_RED,
                            ));
                        }
                    });
                    self.c.keys[i] = key;
                }
                ui.add_space(2.);
                ui.label(text(
                    format!(
                        "History   {} / {} s    ·    Save   {} s",
                        self.secs.min(self.c.capacity()),
                        self.c.capacity(),
                        self.c.seconds
                    ),
                    13.,
                    PURPLE,
                ));
                ui.label(text(
                    "Use Ctrl or Alt to unlock letters and numbers.",
                    12.,
                    DIM,
                ));
            });
        ui.add_space(12.);
    }
    fn options(&mut self, ui: &mut Ui) {
        Frame::new().fill(PANEL).corner_radius(16).inner_margin(22).show(ui,|ui|{
 ui.set_width(ui.available_width());

ui.label(text(format!("Updates   /   Fynroll {}",updates::VERSION),20.,WHITE).font(bold(20.)));
if ui.checkbox(&mut self.auto_update,"Check GitHub at startup").changed(){
let ok=if self.auto_update{std::fs::remove_file(install::data("offline.flag"))}else{std::fs::write(install::data("offline.flag"),"Disable automatic checks")};
if ok.is_err(){self.auto_update=!self.auto_update;self.update_note="Could not save your update preference.".into();}
}
if !self.update_note.is_empty(){ui.label(text(&self.update_note,14.,if self.available.is_some(){GREEN}else{DIM}));}
ui.add_enabled_ui(self.update_job.is_none(),|ui|{
if self.ready.is_some(){
ui.label(text("Restart clears unsaved replay history. Saved clips and settings stay here.",14.,DIM));
ui.add_enabled_ui(!self.saving&&(!self.waiting||self.bad),|ui|{
if btn(ui,"Install and restart",185.,38.,true).clicked(){
match updates::prepare(self.ready.as_ref().unwrap()){
Ok(())=>{if let Some(t)=&self.tray{t.exit()}else{ui.ctx().send_viewport_cmd(ViewportCommand::Close)}},
Err(e)=>{self.update_note=e.to_string();self.ready=None;}
}
}
});
}else if self.available.is_some(){
if btn(ui,"Download update",185.,38.,true).clicked(){self.check_updates(ui.ctx(),true);}
}else if btn(ui,"Check for updates",185.,38.,true).clicked(){self.check_updates(ui.ctx(),false);}
});
if btn(ui,"Release notes",165.,34.,false).clicked(){open(std::path::Path::new(updates::PAGE));}
});
    }
}
fn panel(ui: &mut Ui, show: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(PANEL)
        .corner_radius(16)
        .inner_margin(22)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            show(ui);
        });
    ui.add_space(9.);
}
pub fn level(ui: &mut Ui, name: &str, value: &mut u8) {
    ui.horizontal(|ui| {
        ui.label(text(name, 14., WHITE));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(text(format!("{}%", *value), 14., GREEN).font(bold(14.)));
            ui.spacing_mut().slider_width = (ui.available_width() - 16.).clamp(128., 390.);
            ui.visuals_mut().selection.bg_fill = GREEN;
            ui.visuals_mut().widgets.inactive.fg_stroke.color = GREEN;
            ui.add(
                Slider::new(value, 0..=100)
                    .trailing_fill(true)
                    .show_value(false),
            );
        });
    });
}
pub fn switch(ui: &mut Ui, title: &str, state: &mut bool) {
    ui.horizontal(|ui| {
        ui.label(text(title, 19., WHITE).font(bold(19.)));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let (r, res) = ui.allocate_exact_size(vec2(45., 25.), Sense::click());
            if res.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                *state = !*state;
            }
            let t = ui
                .ctx()
                .animate_bool_with_time(ui.id().with(title), *state, 0.14);
            ui.painter()
                .rect_filled(r, 13., Color32::from_gray(74).lerp_to_gamma(GREEN, t));
            ui.painter().circle_filled(
                r.left_center() + vec2(12.5 + 20. * t, 0.),
                9.,
                WHITE.lerp_to_gamma(BG, t),
            );
        });
    });
}
