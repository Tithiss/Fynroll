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
        ui.label(text("Settings", 31., WHITE).font(bold(31.)));
        ui.add_space(12.);
        ScrollArea::vertical()
            .id_salt("preferences")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let width = (ui.available_width() - 30.) / 2.;
                ui.horizontal_top(|ui| {
                    Frame::new()
                        .fill(PANEL)
                        .corner_radius(16)
                        .inner_margin(22)
                        .show(ui, |ui| {
                            ui.vertical(|ui| {
                                ui.set_width(width - 44.);
                                self.controls(ui);
                            });
                        });
                    ui.add_space(4.);
                    ui.vertical(|ui| {
                        ui.set_width(width);
                        self.options(ui);
                    });
                });
            });
    }
    fn options(&mut self, ui: &mut Ui) {
        self.startup.panel(ui);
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
        ui.add_space(12.);
        Frame::new().fill(PANEL).corner_radius(16).inner_margin(22).show(ui,|ui|{
 ui.set_width(ui.available_width());
 ui.label(text("Playback",20.,WHITE).font(bold(20.)));
 ui.label(text("Change the source, audio, quality or replay length on the left. An active buffer starts over after a change.",14.,DIM));
 ui.add_space(6.);
 ui.label(text("F8    Save replay",15.,GREEN).strong());
 ui.label(text("Closing the window keeps Fynroll in the system tray. Use Quit to stop it completely.",14.,DIM));
 if btn(ui,"Open clips folder",162.,35.,false).clicked(){open(&self.dir);}
 });
    }
}
