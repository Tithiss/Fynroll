use super::*;
impl App {
    pub fn check_updates(&mut self, automatic: bool) {
        self.available = None;
        match updates::check() {
            Ok(Some(r)) => {
                self.settings_page = true;
                self.update_note = format!("Fynroll {}  ·  Build {} is ready.", r.version, r.build);
                self.available = Some(r);
            }
            Ok(None) => self.update_note = "No newer local build found.".into(),
            Err(e) => {
                self.update_note = format!("Could not check Fynroll.exe. {e}");
                if automatic {
                    self.settings_page = true;
                }
            }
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
 ui.horizontal(|ui|{
 ui.label(text("Updates",20.,WHITE).font(bold(20.)));
 ui.with_layout(Layout::right_to_left(Align::Center),|ui|{ui.label(text("LOCAL ONLY",12.,GREEN).strong());});
 });
 ui.label(text(format!("Fynroll {}   /   Build {}",updates::VERSION,updates::BUILD),14.,DIM));
 ui.add_space(5.);
 ui.label(text("Check this folder for a newer copy of Fynroll.exe. No internet connection is needed.",14.,WHITE));
 ui.add_space(6.);
 if btn(ui,"Check for updates",175.,38.,self.available.is_none()).clicked(){self.check_updates(false);}
 if let Some(repo)=option_env!("GITHUB_REPOSITORY"){if btn(ui,"GitHub releases",175.,38.,false).clicked(){open(std::path::Path::new(&format!("https://github.com/{repo}/releases/latest")));}}
 if !self.update_note.is_empty(){ui.label(text(&self.update_note,14.,if self.available.is_some(){GREEN}else{DIM}));}
 if let Some(r)=&self.available{
 ui.separator();
 ui.label(text("Restarting clears unsaved replay history. Your saved clips and settings stay here.",14.,DIM));
 ui.add_enabled_ui(!self.saving&&!self.waiting,|ui|{
 if btn(ui,"Restart to update",175.,38.,true).clicked(){
 match updates::prepare(r){
 Ok(())=>{if let Some(t)=&self.tray{t.exit()}else{ui.ctx().send_viewport_cmd(ViewportCommand::Close)}},
 Err(e)=>self.update_note=e.to_string()
 }
 }});
 }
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
