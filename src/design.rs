use super::*;
use std::{
    collections::BTreeSet,
    time::{Duration, Instant},
};
const LINE: Color32 = Color32::from_rgb(46, 48, 57);
const MUTED: Color32 = Color32::from_rgb(144, 149, 167);
const RAIL: Color32 = Color32::from_rgb(20, 21, 26);
pub struct Design {
    logo: Option<TextureHandle>,
    pub saved: Option<Instant>,
    stars: BTreeSet<String>,
    favorites: bool,
    sort: usize,
    compact: bool,
    section: u8,
    entered: Instant,
}
impl Design {
    pub fn new() -> Self {
        let (compact, sort): (bool, usize) = std::fs::read(crate::install::data("view.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        Self {
            logo: None,
            saved: None,
            stars: std::fs::read(crate::install::data("favorites.json"))
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or_default(),
            favorites: false,
            sort: sort.min(3),
            compact,
            section: 0,
            entered: Instant::now(),
        }
    }
}
pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}
pub fn style(ctx: &Context, mut style: Style) {
    let mut fonts = FontDefinitions::default();
    let dir =
        PathBuf::from(std::env::var_os("WINDIR").unwrap_or("C:\\Windows".into())).join("Fonts");
    for (name, file) in [("ui", "segoeui.ttf"), ("weight", "seguisb.ttf")] {
        if let Ok(bytes) = std::fs::read(dir.join(file)) {
            fonts
                .font_data
                .insert(name.into(), FontData::from_owned(bytes).into());
        }
    }
    let regular = fonts.families.get_mut(&FontFamily::Proportional).unwrap();
    if fonts.font_data.contains_key("ui") {
        regular.insert(0, "ui".into());
    }
    let mut strong = regular.clone();
    if fonts.font_data.contains_key("weight") {
        strong.insert(0, "weight".into());
    }
    fonts
        .families
        .insert(FontFamily::Name("semibold".into()), strong);
    ctx.set_fonts(fonts);
    style.animation_time = 0.16;
    style.visuals.selection.bg_fill = Color32::from_rgb(61, 82, 48);
    style.visuals.widgets.hovered.bg_stroke = Stroke::new(1_f32, Color32::from_gray(89));
    style.visuals.widgets.hovered.weak_bg_fill = LINE;
    style.visuals.widgets.inactive.corner_radius = 8.into();
    style.visuals.widgets.hovered.corner_radius = 8.into();
    style.visuals.window_corner_radius = 12.into();
    style.visuals.window_stroke = Stroke::new(1_f32, LINE);
    style.spacing.combo_width = 100.;
    ctx.set_style(style);
}
fn box_at(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}
fn caption(p: &Painter, r: Rect, s: &str, size: f32, c: Color32, strong: bool) {
    let font = if strong {
        bold(size)
    } else {
        FontId::proportional(size)
    };
    let mut job = eframe::egui::text::LayoutJob::simple_singleline(s.into(), font, c);
    job.wrap.max_width = r.width().max(1.);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let g = p.layout_job(job);
    let y = r.center().y - g.size().y * 0.5;
    p.galley(pos2(r.left(), y), g, c);
}
pub(super) fn icon(p: &Painter, m: Pos2, id: &str, c: Color32, k: f32) {
    let v = |x: f32, y: f32| m + vec2(x, y) * k;
    let stroke = Stroke::new(1.65 * k, c);
    let path = |a: &[(f32, f32)]| {
        p.add(Shape::line(
            a.iter().map(|(x, y)| v(*x, *y)).collect(),
            stroke,
        ));
    };
    let outline = |x, y, w, h| {
        p.rect_stroke(
            Rect::from_min_size(v(x, y), vec2(w, h) * k),
            2.,
            stroke,
            StrokeKind::Inside,
        );
    };
    match id {
        "library" => {
            outline(-10., -9., 20., 18.);
            icon(p, m, "play", c, k * 0.54);
        }
        "grid" => {
            for x in [-9., 1.] {
                for y in [-9., 1.] {
                    outline(x, y, 8., 8.);
                }
            }
        }
        "list" => {
            for y in [-6., 0., 6.] {
                path(&[(-4., y), (9., y)]);
                p.circle_filled(v(-8., y), 1.3 * k, c);
            }
        }
        "play" => {
            p.add(Shape::convex_polygon(
                vec![v(-5., -8.), v(8., 0.), v(-5., 8.)],
                c,
                Stroke::NONE,
            ));
        }
        "star" | "filled" => {
            let mut pts: Vec<_> = (0..10)
                .map(|i| {
                    m + Vec2::angled(std::f32::consts::PI * (i as f32 / 5. - 0.5))
                        * k
                        * if i % 2 == 0 { 10. } else { 5. }
                })
                .collect();
            if id == "filled" {
                for i in 0..10 {
                    p.add(Shape::convex_polygon(
                        vec![m, pts[i], pts[(i + 1) % 10]],
                        c,
                        Stroke::NONE,
                    ));
                }
            }
            pts.push(pts[0]);
            p.add(Shape::line(pts, stroke));
        }
        "settings" => {
            for (x, y) in [(-3., -6.), (4., 0.), (-3., 6.)] {
                path(&[(-10., y), (x - 2., y)]);
                path(&[(x + 2., y), (10., y)]);
                p.circle_stroke(v(x, y), 2.1 * k, stroke);
            }
        }
        "folder" => {
            path(&[
                (-10., 7.),
                (-10., -8.),
                (-3., -8.),
                (0., -5.),
                (9., -5.),
                (9., 7.),
                (-10., 7.),
                (-10., -2.),
                (9., -2.),
            ]);
        }
        "quit" => {
            path(&[(0., -10.), (0., 1.)]);
            p.add(Shape::line(
                (0..32)
                    .map(|i| m + Vec2::angled(-0.98 + 5.10 * i as f32 / 31.) * 8.6 * k)
                    .collect(),
                stroke,
            ));
        }
        "search" => {
            p.circle_stroke(v(-2., -2.), 6.5 * k, stroke);
            path(&[(3., 3.), (9., 9.)]);
        }
        "stop" => {
            p.rect_filled(Rect::from_center_size(m, Vec2::splat(12. * k)), 3., c);
        }
        "monitor" => {
            outline(-10., -8., 20., 14.);
            path(&[(0., 6.), (0., 9.)]);
            path(&[(-5., 9.), (5., 9.)]);
        }
        "sound" => {
            path(&[
                (-10., -3.),
                (-6., -3.),
                (-1., -8.),
                (-1., 8.),
                (-6., 3.),
                (-10., 3.),
                (-10., -3.),
            ]);
            path(&[(3., -4.), (5., 0.), (3., 4.)]);
            path(&[(7., -7.), (10., 0.), (7., 7.)]);
        }
        "keys" => {
            outline(-11., -7., 22., 14.);
            for x in [-7., -2., 3., 7.] {
                path(&[(x, -3.), (x, -1.)]);
            }
            path(&[(-6., 3.), (6., 3.)]);
        }
        "bell" => {
            path(&[
                (-9., 5.),
                (-6., 1.),
                (-6., -4.),
                (-4., -7.),
                (0., -9.),
                (4., -7.),
                (6., -4.),
                (6., 1.),
                (9., 5.),
                (-9., 5.),
            ]);
            path(&[(-2., 8.), (0., 9.), (2., 8.)]);
        }
        "update" => {
            path(&[(0., -10.), (0., 3.), (-5., -2.)]);
            path(&[(0., 3.), (5., -2.)]);
            path(&[(-8., 3.), (-8., 8.), (8., 8.), (8., 3.)]);
        }
        "close" => {
            path(&[(-5., -5.), (5., 5.)]);
            path(&[(-5., 5.), (5., -5.)]);
        }
        _ => {}
    }
}
fn tool(ui: &mut Ui, r: Rect, key: &str, id: &str, hint: &str, on: bool) -> bool {
    let res = ui
        .interact(r, ui.id().with(key), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let a = ui.ctx().animate_bool_with_time(res.id, res.hovered(), 0.14);
    let p = ui.painter();
    let selected = ui
        .ctx()
        .animate_bool_with_time(res.id.with("selected"), on, 0.2);
    if selected > 0. || a > 0. {
        p.rect_filled(
            r,
            10.,
            INPUT
                .gamma_multiply(a)
                .lerp_to_gamma(Color32::from_rgb(46, 58, 39), selected),
        );
    }
    icon(
        p,
        r.center(),
        id,
        if on {
            GREEN
        } else if res.hovered() {
            WHITE
        } else {
            DIM
        },
        if r.width() > 40. {
            1.04 + 0.09 * a + 0.05 * selected
        } else {
            0.87 + 0.05 * a
        },
    );
    res.on_hover_text(hint).clicked()
}
impl App {
    pub fn dashboard(&mut self, ctx: &Context) {
        CentralPanel::default()
            .frame(Frame::new().fill(BG))
            .show(ctx, |ui| {
                let bounds = ui.max_rect();
                let w = bounds.width();
                let h = bounds.height();
                let p = ui.painter().clone();
                p.rect_filled(box_at(0., 0., 78., h), 0., RAIL);
                p.vline(77., 0.0..=h, Stroke::new(1_f32, LINE));
                let logo = box_at(20., 23., 38., 38.);
                let tex = self.design.logo.get_or_insert_with(|| {
                    ctx.load_texture(
                        "Flick",
                        ColorImage::from_rgba_unmultiplied([128, 128], brand_pixels()),
                        TextureOptions::LINEAR,
                    )
                });
                p.image(
                    tex.id(),
                    logo,
                    Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
                    WHITE,
                );
                let section = if self.settings_page {
                    2
                } else if self.design.favorites {
                    1
                } else {
                    0
                };
                for (i, (id, title)) in [
                    ("library", "Library"),
                    ("star", "Favorites"),
                    ("settings", "Settings"),
                ]
                .iter()
                .enumerate()
                {
                    let r = box_at(16., 99. + i as f32 * 56., 46., 46.);
                    if tool(ui, r, id, id, title, section == i) {
                        self.settings_page = i == 2;
                        if i == 2 && self.available.is_some() {
                            self.tab = 5;
                        }
                        self.design.favorites = i == 1;
                        self.query.clear();
                    }
                    if i == 2 && self.available.is_some() {
                        p.circle_filled(r.right_top() + vec2(-4., 4.), 4., GREEN);
                    }
                }
                if tool(
                    ui,
                    box_at(16., h - 129., 46., 46.),
                    "directory",
                    "folder",
                    "Open clips folder",
                    false,
                ) {
                    open(&self.dir)
                }
                if tool(
                    ui,
                    box_at(16., h - 70., 46., 46.),
                    "quit",
                    "quit",
                    "Quit Flick",
                    false,
                ) {
                    if let Some(t) = &self.tray {
                        t.exit()
                    } else {
                        ctx.send_viewport_cmd(ViewportCommand::Close)
                    }
                }
                let margin = if w < 950. { 22. } else { 32. };
                let body = Rect::from_min_max(pos2(78. + margin, 24.), pos2(w - margin, h - 125.));
                let section = if self.settings_page {
                    2
                } else if self.design.favorites {
                    1
                } else {
                    0
                };
                if self.design.section != section as u8 {
                    self.design.section = section as u8;
                    self.design.entered = Instant::now();
                }
                let t = (self.design.entered.elapsed().as_secs_f32() / 0.29).min(1.);
                if t < 1. {
                    ctx.request_repaint();
                }
                let area = body.translate(vec2(14., 7.) * (1. - t).powi(3));
                ui.scope_builder(
                    UiBuilder::new()
                        .max_rect(area)
                        .layout(Layout::top_down(Align::Min)),
                    |ui| {
                        ui.set_clip_rect(area);
                        ui.set_opacity(1. - 0.75 * (1. - t).powi(2));
                        if self.settings_page {
                            self.preferences(ui)
                        } else {
                            self.gallery(ui)
                        }
                    },
                );
                self.transport(ui, box_at(body.left(), h - 106., body.width(), 84.));
            });
    }
    fn transport(&mut self, ui: &mut Ui, r: Rect) {
        let p = ui.painter().clone();
        let y = r.center().y;
        p.rect_filled(r, 17., PANEL);
        p.rect_stroke(r, 17., Stroke::new(1_f32, LINE), StrokeKind::Inside);
        let center = pos2(r.left() + 45., y);
        let ready = self.active && !self.waiting && self.picture && self.secs >= self.c.capacity();
        let color = if self.bad {
            Color32::LIGHT_RED
        } else if ready {
            GREEN
        } else if self.active || self.waiting {
            PURPLE
        } else {
            MUTED
        };
        p.circle_stroke(center, 23., Stroke::new(3_f32, INPUT));
        let fraction = ui.ctx().animate_value_with_time(
            ui.id().with("progress"),
            self.secs.min(self.c.capacity()) as f32 / self.c.capacity() as f32,
            0.24,
        );
        if fraction > 0. {
            p.add(Shape::line(
                (0..=64)
                    .map(|i| {
                        center
                            + Vec2::angled(
                                std::f32::consts::TAU * (fraction * i as f32 / 64. - 0.25),
                            ) * 23.
                    })
                    .collect(),
                Stroke::new(3_f32, color),
            ));
        }
        p.text(
            center,
            Align2::CENTER_CENTER,
            format!("{}s", self.secs),
            bold(13.),
            WHITE,
        );
        let saved = self
            .design
            .saved
            .is_some_and(|s| s.elapsed() < Duration::from_secs(3));
        if saved {
            let age = self.design.saved.unwrap().elapsed().as_secs_f32();
            let t = (age / 0.75).min(1.);
            if t < 1. {
                ui.ctx().request_repaint_after(Duration::from_millis(16));
                let fade = (1. - t).powi(2);
                p.circle_stroke(
                    center,
                    24. + 12. * (1. - fade),
                    Stroke::new(2. * fade, GREEN.gamma_multiply(fade)),
                );
                p.rect_stroke(
                    r,
                    17.,
                    Stroke::new(1.5_f32, GREEN.gamma_multiply(fade)),
                    StrokeKind::Inside,
                );
            } else {
                ui.ctx()
                    .request_repaint_after(Duration::from_secs_f32((3. - age).max(0.01)));
            }
        }
        let status = if self.bad {
            "Check capture"
        } else if self.saving {
            "Saving clip…"
        } else if !self.loaded {
            "Preparing capture…"
        } else if self.waiting {
            "Applying settings…"
        } else if saved {
            "Clip saved"
        } else if ready {
            "Replay ready"
        } else if self.active {
            if self.picture {
                "Replay active"
            } else {
                "Waiting for video"
            }
        } else {
            "Waiting for source"
        };
        let x = r.left() + 84.;
        p.circle_filled(pos2(x + 4., y - 11.), 3.8, color);
        p.text(
            pos2(
                x + 16.,
                y - 12.
                    + if saved {
                        8. * (1.
                            - (self.design.saved.unwrap().elapsed().as_secs_f32() / 0.32).min(1.))
                        .powi(3)
                    } else {
                        0.
                    },
            ),
            Align2::LEFT_CENTER,
            status,
            bold(16.),
            if saved { GREEN } else { WHITE },
        );
        let source = if self.c.screen {
            self.c.label.split("  ·").next().unwrap_or_default()
        } else {
            self.focused
                .as_deref()
                .unwrap_or_else(|| self.c.label.split("  ·").next().unwrap_or_default())
        };
        let (_, height) = RESOLUTIONS[self.c.q];
        let fps = self.c.fps;
        let detail = if self.bad || saved || !self.active || self.waiting {
            self.note.clone()
        } else {
            format!(
                "{source}   /   {height}p {fps} fps   /   {} s   /   {}",
                self.c.seconds,
                self.encoder.map_or("Starting", |m| m.name())
            )
        };
        let end = r.right() - 206.;
        let meta = box_at(x, y + 1., end - x, 24.);
        caption(&p, meta, &detail, 13., DIM, false);
        let region = box_at(x, y - 30., end - x, 60.);
        if ui
            .interact(region, ui.id().with("source"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(format!("{detail}\nOpen capture settings"))
            .clicked()
        {
            self.settings_page = true;
            self.tab = 0;
        }
        let action = box_at(r.right() - 182., y - 23., 162., 46.);
        let ok = self.active && !self.waiting && self.picture && self.secs > 0 && !self.saving;
        let result = ui.interact(
            action,
            ui.id().with("save"),
            if ok { Sense::click() } else { Sense::hover() },
        );
        let hover = ui
            .ctx()
            .animate_bool_with_time(result.id, ok && result.hovered(), 0.14);
        let a = action.expand(hover * 1.5);
        p.rect_filled(a, 11., if ok { GREEN } else { INPUT });
        let col = if ok { BG } else { DIM };
        let index = LENGTHS
            .iter()
            .position(|&s| s == self.c.seconds)
            .unwrap_or(0);
        let shortcut = self.c.keys[index].label();
        let key = self.active && self.registered[index] && !self.saving && shortcut.len() <= 8;
        let title = if self.saving {
            "Saving…"
        } else if self.active {
            "Save clip"
        } else if self.waiting {
            "Starting…"
        } else {
            "Waiting for source"
        };
        p.text(
            a.center()
                - vec2(
                    if key {
                        if shortcut.len() > 3 {
                            35.
                        } else {
                            20.
                        }
                    } else {
                        0.
                    },
                    0.,
                ),
            Align2::CENTER_CENTER,
            title,
            bold(15.),
            col,
        );
        if key {
            let kw = if shortcut.len() > 3 { 66. } else { 34. };
            let keybox = Rect::from_center_size(pos2(a.right() - 12. - kw / 2., y), vec2(kw, 23.));
            p.rect_stroke(
                keybox,
                5.,
                Stroke::new(1_f32, col.gamma_multiply(0.6)),
                StrokeKind::Inside,
            );
            p.text(
                keybox.center(),
                Align2::CENTER_CENTER,
                &shortcut,
                bold(12.),
                col,
            );
        }
        if ok
            && result
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(format!("Save the last {} seconds", self.c.seconds))
                .clicked()
        {
            let _ = self.tx.send(Cmd::Save);
        }
    }
}

fn size(n: u64) -> String {
    if n >= 1_000_000_000 {
        format!("{:.1} GB", n as f64 / 1e9)
    } else {
        format!("{:.1} MB", n as f64 / 1e6)
    }
}
fn age(c: &Clip) -> String {
    let n = c.time.elapsed().unwrap_or_default().as_secs();
    match n {
        0..=59 => "Just now".into(),
        60..=3599 => format!("{} min ago", n / 60),
        3600..=86399 => format!("{} hr ago", n / 3600),
        86400..=172799 => "Yesterday".into(),
        _ => format!("{} days ago", n / 86400),
    }
}
fn clip_key(c: &Clip) -> String {
    c.path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string()
}
impl App {
    fn gallery(&mut self, ui: &mut Ui) {
        let w = ui.available_width();
        let (head, _) = ui.allocate_exact_size(vec2(w, 49.), Sense::hover());
        let p = ui.painter().clone();
        p.text(
            head.left_center(),
            Align2::LEFT_CENTER,
            if self.design.favorites {
                "Favorites"
            } else {
                "Library"
            },
            bold(31.),
            WHITE,
        );
        let search = box_at(
            head.right() - if w < 800. { 224. } else { 278. },
            head.top() + 5.,
            if w < 800. { 224. } else { 278. },
            39.,
        );
        p.rect_filled(search, 10., PANEL);
        p.rect_stroke(search, 10., Stroke::new(1_f32, LINE), StrokeKind::Inside);
        icon(
            &p,
            search.left_center() + vec2(20., 0.),
            "search",
            MUTED,
            0.83,
        );
        ui.scope_builder(
            UiBuilder::new()
                .max_rect(search.shrink2(vec2(37., 7.)))
                .layout(Layout::left_to_right(Align::Center)),
            |ui| {
                let res = ui.add(
                    TextEdit::singleline(&mut self.query)
                        .frame(false)
                        .desired_width(ui.available_width())
                        .hint_text(if w < 800. {
                            "Search clips"
                        } else {
                            "Search clips or programs"
                        }),
                );
                if ui.input(|i| i.modifiers.ctrl && i.key_pressed(Key::F)) {
                    res.request_focus();
                }
                if res.has_focus() {
                    p.rect_stroke(search, 10., Stroke::new(1_f32, GREEN), StrokeKind::Inside);
                }
            },
        );
        if !self.query.is_empty()
            && tool(
                ui,
                box_at(search.right() - 35., search.top() + 3., 32., 32.),
                "clear",
                "close",
                "Clear search",
                false,
            )
        {
            self.query.clear();
        }
        let mut games = std::collections::BTreeMap::new();
        for clip in &self.clips {
            *games.entry(clip.game.clone()).or_insert(0usize) += 1;
        }
        if self.filter.as_ref().is_some_and(|s| !games.contains_key(s)) {
            self.filter = None;
        }
        let fw = if w < 800. { 154. } else { 202. };
        let fr = box_at(search.left() - fw - 10., search.top(), fw, 39.);
        ui.scope_builder(
            UiBuilder::new()
                .max_rect(fr)
                .layout(Layout::left_to_right(Align::Center)),
            |ui| {
                ui.spacing_mut().interact_size.y = 39.;
                let current = self.filter.as_deref().unwrap_or("Filter by game");
                ComboBox::from_id_salt("game-filter")
                    .width(fw)
                    .height(310.)
                    .truncate()
                    .selected_text(text(
                        current,
                        14.,
                        if self.filter.is_some() { GREEN } else { WHITE },
                    ))
                    .show_ui(ui, |ui| {
                        ui.set_min_width(196.);
                        ui.selectable_value(&mut self.filter, None, "All games & apps");
                        ui.separator();
                        for (name, n) in games {
                            ui.selectable_value(
                                &mut self.filter,
                                Some(name.clone()),
                                format!("{name}    ·    {n}"),
                            );
                        }
                    });
            },
        );
        let q = self.query.to_lowercase();
        let mut items: Vec<_> = self
            .clips
            .iter_mut()
            .filter(|c| {
                self.filter.as_ref().is_none_or(|s| *s == c.game)
                    && (!self.design.favorites || self.design.stars.contains(&clip_key(c)))
                    && (q.is_empty()
                        || c.title.to_lowercase().contains(&q)
                        || c.detail.to_lowercase().contains(&q))
            })
            .collect();
        let total = items.iter().map(|c| c.bytes).sum::<u64>();
        let (bar, _) = ui.allocate_exact_size(vec2(w, 47.), Sense::hover());
        let count = items.len();
        p.text(
            bar.left_center(),
            Align2::LEFT_CENTER,
            format!(
                "{count} {}    ·    {}",
                if count == 1 { "clip" } else { "clips" },
                size(total)
            ),
            FontId::proportional(14.),
            DIM,
        );
        let original = (self.design.compact, self.design.sort);
        let choices = ["Newest first", "Oldest first", "Name", "Largest first"];
        let x = bar.right() - 80.;
        let y = bar.center().y - 17.;
        ui.scope_builder(
            UiBuilder::new()
                .max_rect(box_at(x - 150., y, 130., 34.))
                .layout(Layout::left_to_right(Align::Center)),
            |ui| {
                ui.spacing_mut().interact_size.y = 32.;
                ComboBox::from_id_salt("sort")
                    .width(134.)
                    .selected_text(choices[self.design.sort])
                    .show_ui(ui, |ui| {
                        for (i, v) in choices.iter().enumerate() {
                            ui.selectable_value(&mut self.design.sort, i, *v);
                        }
                    });
            },
        );
        for (i, id) in ["grid", "list"].iter().enumerate() {
            if tool(
                ui,
                box_at(x + i as f32 * 42., y, 37., 34.),
                id,
                id,
                if i == 0 { "Grid view" } else { "List view" },
                self.design.compact == (i == 1),
            ) {
                self.design.compact = i == 1;
            }
        }
        let view = (self.design.compact, self.design.sort);
        if view != original
            && std::fs::write(
                crate::install::data("view.json"),
                serde_json::to_vec(&view).unwrap(),
            )
            .is_err()
        {
            self.bad = true;
            self.note = "Could not save your library layout.".into();
        }
        match self.design.sort {
            1 => items.reverse(),
            2 => items.sort_by_cached_key(|c| c.title.to_lowercase()),
            3 => items.sort_by_key(|c| std::cmp::Reverse(c.bytes)),
            _ => {}
        }
        ui.add_space(6.);
        if items.is_empty() {
            let m = ui.available_rect_before_wrap().center() - vec2(0., 39.);
            for i in 0..3 {
                let r = Rect::from_center_size(
                    m - vec2(0., (2 - i) as f32 * 12.),
                    vec2(82. + i as f32 * 15., 70.),
                );
                p.rect_filled(
                    r,
                    12.,
                    [
                        Color32::from_rgb(39, 44, 37),
                        Color32::from_rgb(62, 78, 49),
                        PANEL,
                    ][i],
                );
                p.rect_stroke(
                    r,
                    12.,
                    Stroke::new(1_f32, Color32::from_rgb(81, 96, 67)),
                    StrokeKind::Inside,
                );
            }
            icon(
                &p,
                m,
                if !q.is_empty() {
                    "search"
                } else if self.design.favorites {
                    "star"
                } else {
                    "play"
                },
                GREEN,
                1.56,
            );
            let (h, d) = if self.filter.is_some() {
                (
                    "No matching clips",
                    "Choose All games & apps or change your search.",
                )
            } else if !q.is_empty() {
                ("No matching clips", "Try another title or program.")
            } else if self.design.favorites {
                (
                    "No favorites yet",
                    "Star a clip in your library to keep it here.",
                )
            } else {
                (
                    "Ready for your first clip",
                    "Use Save clip or a shortcut from Settings.",
                )
            };
            p.text(
                m + vec2(0., 70.),
                Align2::CENTER_CENTER,
                h,
                bold(22.),
                WHITE,
            );
            p.text(
                m + vec2(0., 101.),
                Align2::CENTER_CENTER,
                d,
                FontId::proportional(15.),
                DIM,
            );
            return;
        }
        let compact = self.design.compact;
        let cols = if compact {
            1
        } else {
            ((w + 18.) / 301.).floor().max(2.) as usize
        };
        let gap = 18.;
        let width = (w - 10. - gap * (cols - 1) as f32) / cols as f32;
        let ht = if compact { 88. } else { width * 9. / 16. + 68. };
        let mut star = None;
        ScrollArea::vertical()
            .id_salt((
                "clips",
                compact,
                self.design.favorites,
                &q,
                &self.filter,
                self.design.sort,
            ))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let start = ui.cursor().min;
                let rows = count.div_ceil(cols);
                let dy = ht + if compact { 9. } else { 14. };
                ui.allocate_space(vec2(w - 10., rows as f32 * dy));
                for (i, c) in items.iter_mut().enumerate() {
                    let r = Rect::from_min_size(
                        start + vec2((i % cols) as f32 * (width + gap), (i / cols) as f32 * dy),
                        vec2(width, ht),
                    );
                    if !ui.is_rect_visible(r) {
                        if c.thumb.is_some() && !ui.clip_rect().expand(450.).intersects(r) {
                            c.thumb = None;
                            c.requested = false;
                        }
                        continue;
                    }
                    if !c.requested {
                        let _ = self.jobs.send(c.path.clone());
                        c.requested = true;
                    }
                    let key = clip_key(c);
                    let favorite = self.design.stars.contains(&key);
                    let action = ui
                        .interact(r, ui.id().with(&key), Sense::click())
                        .on_hover_cursor(CursorIcon::PointingHand);
                    let hover =
                        ui.ctx()
                            .animate_bool_with_time(action.id, action.contains_pointer(), 0.15);
                    let page_age = self.design.entered.elapsed().as_secs_f32();
                    let delay = (i.min(8) as f32) * 0.024;
                    let lift = (1. - ((page_age - delay) / 0.28).clamp(0., 1.)).powi(3);
                    if lift > 0. {
                        ui.ctx().request_repaint();
                    }
                    let rr = r.translate(vec2(0., 14. * lift - hover * 3.));
                    let p = ui.painter().clone();
                    let thumb = if compact {
                        box_at(rr.left() + 10., rr.top() + 9., 124., 70.)
                    } else {
                        box_at(rr.left(), rr.top(), width, width * 9. / 16.)
                    };
                    p.rect_filled(
                        rr,
                        13.,
                        PANEL.lerp_to_gamma(Color32::from_rgb(38, 41, 49), hover),
                    );
                    if let Some(tex) = &c.thumb {
                        let delta = 0.024 * hover;
                        Image::new((tex.id(), thumb.size()))
                            .corner_radius(10)
                            .uv(Rect::from_min_max(
                                pos2(delta, delta),
                                pos2(1. - delta, 1. - delta),
                            ))
                            .paint_at(ui, thumb);
                    } else {
                        p.rect_filled(thumb, 10., INPUT);
                    }
                    if hover > 0.01 || c.thumb.is_none() {
                        let a = if c.thumb.is_none() { 1. } else { hover };
                        p.rect_filled(thumb, 10., Color32::from_black_alpha((55. * a) as u8));
                        p.circle_filled(
                            thumb.center(),
                            (if compact { 15. } else { 23. }) * (0.8 + a * 0.2),
                            GREEN.gamma_multiply(a),
                        );
                        icon(
                            &p,
                            thumb.center(),
                            "play",
                            BG.gamma_multiply(a),
                            if compact { 0.7 } else { 1. },
                        );
                    }
                    let time = thumb.right_bottom()
                        - if compact {
                            vec2(24., 14.)
                        } else {
                            vec2(35., 23.)
                        };
                    p.rect_filled(
                        Rect::from_center_size(
                            time,
                            if compact {
                                vec2(40., 18.)
                            } else {
                                vec2(48., 24.)
                            },
                        ),
                        5.,
                        Color32::from_black_alpha(205),
                    );
                    p.text(
                        time,
                        Align2::CENTER_CENTER,
                        format!("{}:{:02}", c.seconds / 60, c.seconds % 60),
                        bold(if compact { 11. } else { 13. }),
                        WHITE,
                    );
                    let sx = if compact {
                        rr.left() + 153.
                    } else {
                        rr.left() + 15.
                    };
                    let sy = if compact {
                        rr.top() + 19.
                    } else {
                        thumb.bottom() + 8.
                    };
                    let right = rr.right() - if compact { 188. } else { 15. };
                    let when = age(c);
                    let program = c.detail.split("  /").next().unwrap_or_default();
                    let stamp = if compact {
                        c.detail.clone()
                    } else {
                        format!("{program}   ·   {when}")
                    };
                    caption(
                        &p,
                        box_at(sx, sy, right - sx, 24.),
                        &c.title,
                        16.,
                        WHITE,
                        true,
                    );
                    caption(
                        &p,
                        box_at(sx, sy + 25., right - sx, 21.),
                        &stamp,
                        13.,
                        DIM,
                        false,
                    );
                    if compact {
                        p.text(
                            pos2(rr.right() - 71., sy + 12.),
                            Align2::RIGHT_CENTER,
                            &when,
                            FontId::proportional(13.),
                            DIM,
                        );
                        p.text(
                            pos2(rr.right() - 71., sy + 36.),
                            Align2::RIGHT_CENTER,
                            size(c.bytes),
                            FontId::proportional(13.),
                            MUTED,
                        );
                    }
                    let at = if compact {
                        rr.right_center() - vec2(32., 0.)
                    } else {
                        thumb.right_top() + vec2(-26., 26.)
                    };
                    let fav = Rect::from_center_size(at, Vec2::splat(33.));
                    let hit = ui
                        .interact(fav, action.id.with("star"), Sense::click())
                        .on_hover_cursor(CursorIcon::PointingHand);
                    if compact || favorite || hover > 0.05 || hit.hovered() {
                        if !compact {
                            p.circle_filled(at, 16., Color32::from_black_alpha(185));
                        }
                        icon(
                            &p,
                            at,
                            if favorite { "filled" } else { "star" },
                            if favorite || hit.hovered() {
                                GREEN
                            } else {
                                WHITE
                            },
                            0.88,
                        );
                    }
                    if hit.clicked() {
                        star = Some(key);
                    } else if action.clicked() {
                        open(&c.path)
                    }
                    hit.on_hover_text(if favorite {
                        "Remove favorite"
                    } else {
                        "Add to favorites"
                    });
                    if !action.hovered() {
                        continue;
                    }
                    action.on_hover_text(format!(
                        "{}\n{}  ·  {}",
                        c.title,
                        c.detail,
                        size(c.bytes)
                    ));
                }
            });
        if let Some(key) = star {
            if !self.design.stars.remove(&key) {
                self.design.stars.insert(key);
            }
            if std::fs::write(
                crate::install::data("favorites.json"),
                serde_json::to_vec(&self.design.stars).unwrap(),
            )
            .is_err()
            {
                self.bad = true;
                self.note = "Could not save favorites.".into();
            }
        }
    }
}
