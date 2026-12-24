use crate::fs::{self, Entry};
use lickintosh_ui::files::draw_glyph;
use lickintosh_ui::format::truncate;
use lickintosh_ui::theme::Palette;
use rust_glass::prelude::*;
use std::path::PathBuf;

pub struct Pane {
    pub cwd: PathBuf,
    pub entries: Vec<Entry>,
    pub selected: Option<usize>,
}

pub enum PaneEvent {
    None,
    Up,
    Open(usize),
    Select(usize),
    Transfer { moving: bool },
}

impl Pane {
    pub fn new(cwd: PathBuf, hidden: bool) -> Self {
        let mut p = Self { cwd, entries: Vec::new(), selected: None };
        p.reload(hidden);
        p
    }

    pub fn reload(&mut self, hidden: bool) {
        self.entries = fs::read_dir(&self.cwd, hidden).unwrap_or_default();
        self.selected = None;
    }

    pub fn selection(&self) -> Option<PathBuf> {
        self.selected.and_then(|i| self.entries.get(i)).map(|e| e.path.clone())
    }

    pub fn show(&self, ctx: &mut Context, area: Rect, top: f32, pal: &Palette, labels: [&str; 2]) -> PaneEvent {
        let mut event = PaneEvent::None;
        region(ctx, "second-pane", area, |ui| {
            ui.painter().line(vec2(area.min.x, area.min.y), vec2(area.min.x, area.max.y), 1.0, Color::black(0.12));
            let title = self.cwd.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "/".into());
            let title_l = ui.layout_text(&truncate(&title, 22), &TextStyle::new(13.0).weight(Weight::Semibold));
            let up = rect(area.min.x + 10.0, top, 26.0, 26.0);
            let up_res = ui.interact(Id::new("pane-up"), up, Sense::Click);
            let mut p = ui.painter();
            if up_res.hovered {
                p.fill(up, Corner::Radius(8.0), Color::black(0.06));
            }
            p.icon(up.center(), 13.0, Icon::ChevronUp, pal.text());
            p.text(vec2(up.max.x + 8.0, up.center().y - title_l.size.y * 0.5), &title_l, pal.text());
            if up_res.clicked() {
                event = PaneEvent::Up;
            }
            for (i, (label, moving)) in [(labels[0], false), (labels[1], true)].into_iter().enumerate() {
                let layout = ui.layout_text(label, &TextStyle::new(11.0));
                let r = rect(area.max.x - 160.0 + 76.0 * i as f32, top + 2.0, 72.0, 22.0);
                let res = ui.interact(Id::new(("pane-transfer", i)), r, Sense::Click);
                let enabled = self.selected.is_some();
                let mut p = ui.painter();
                p.fill(r, Corner::Capsule, Color::black(if res.hovered && enabled { 0.1 } else { 0.05 }));
                p.text_centered(r, &layout, if enabled { pal.text() } else { pal.text_secondary }, 1.0);
                if res.clicked() && enabled {
                    event = PaneEvent::Transfer { moving };
                }
            }
            let list = Rect { min: vec2(area.min.x + 4.0, top + 34.0), max: area.max };
            ui.in_rect(Id::new("pane-list"), list, |ui| {
                ui.spacing = 0.0;
                ScrollArea::new().id("pane-scroll").show_rows(ui, 28.0, self.entries.len(), |ui, range| {
                    ui.spacing = 0.0;
                    for i in range {
                        let e = &self.entries[i];
                        let layout = ui.layout_text(&truncate(&e.name, 40), &TextStyle::new(13.0));
                        let res = ui.allocate_response(vec2(ui.available_width() - 8.0, 28.0), Sense::Click);
                        let mut p = ui.painter();
                        let body = res.rect.shrink2(vec2(2.0, 1.0));
                        if self.selected == Some(i) {
                            p.fill(body, Corner::Radius(8.0), pal.selection);
                        } else if res.hovered {
                            p.fill(body, Corner::Radius(8.0), Color::black(0.04));
                        }
                        draw_glyph(&mut p, vec2(body.min.x + 16.0, res.rect.center().y), 17.0, e.kind, pal);
                        p.text(vec2(body.min.x + 32.0, res.rect.center().y - layout.size.y * 0.5), &layout, pal.text());
                        if res.double_clicked {
                            event = PaneEvent::Open(i);
                        } else if res.clicked() {
                            event = PaneEvent::Select(i);
                        }
                    }
                });
            });
        });
        event
    }
}
