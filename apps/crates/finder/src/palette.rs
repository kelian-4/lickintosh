use lickintosh_ui::format::truncate_middle;
use lickintosh_ui::fuzzy;
use lickintosh_ui::theme::Palette;
use rust_glass::input::Key;
use rust_glass::prelude::*;
use std::path::PathBuf;

const WIDTH: f32 = 660.0;
const FIELD: f32 = 58.0;
const ROW: f32 = 46.0;

#[derive(Clone, Copy)]
pub enum Target {
    Folder(usize),
    Command(usize),
}

pub struct Launcher {
    query: String,
    selected: usize,
    fresh: bool,
    folders: Vec<PathBuf>,
}

pub enum LauncherEvent {
    Open,
    Closed,
    Folder(PathBuf),
    Command(usize),
}

impl Launcher {
    pub fn new(folders: Vec<PathBuf>) -> Self {
        Self { query: String::new(), selected: 0, fresh: true, folders }
    }

    fn results(&self, commands: &[(String, String)]) -> Vec<Target> {
        if self.query.trim().is_empty() {
            let folders = (0..self.folders.len().min(7)).map(Target::Folder);
            return folders.chain((0..commands.len().min(5)).map(Target::Command)).collect();
        }
        let mut scored: Vec<(i32, Target)> = Vec::new();
        for (i, path) in self.folders.iter().enumerate() {
            let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "/".into());
            let by_name = fuzzy::score(&self.query, &name);
            let by_path = fuzzy::score(&self.query, &path.to_string_lossy()).map(|s| s / 2 - 10);
            if let Some(s) = by_name.max(by_path) {
                scored.push((s, Target::Folder(i)));
            }
        }
        for (i, (label, _)) in commands.iter().enumerate() {
            if let Some(s) = fuzzy::score(&self.query, label) {
                scored.push((s, Target::Command(i)));
            }
        }
        scored.sort_by(|a, b| b.0.cmp(&a.0));
        scored.into_iter().map(|(_, t)| t).collect()
    }

    pub fn show(&mut self, ctx: &mut Context, pal: &Palette, commands: &[(String, String)], hint: &str) -> LauncherEvent {
        let screen = ctx.screen;
        let mut results = self.results(commands);
        let visible = (((screen.height() - 90.0 - FIELD - 40.0) / ROW).floor().max(1.0) as usize).min(results.len());
        if ctx.input.take_key(Key::Down) {
            self.selected = (self.selected + 1).min(results.len().saturating_sub(1));
        }
        if ctx.input.take_key(Key::Up) {
            self.selected = self.selected.saturating_sub(1);
        }
        let mut chosen = None;
        let mut close = ctx.input.take_key(Key::Escape);
        if ctx.input.take_key(Key::Enter) {
            chosen = results.get(self.selected).copied();
        }
        let width = WIDTH.min(screen.width() - 40.0);
        let height = FIELD + if visible > 0 { visible as f32 * ROW + 14.0 } else { 0.0 };
        let area = rect(screen.center().x - width * 0.5, 70.0, width, height);
        for step in 1..=8 {
            let grow = step as f32 * 2.5;
            ctx.background().fill(area.expand(grow), 22.0 + grow, Color::black(0.012));
        }
        let start = (self.selected + 1).saturating_sub(visible.max(1));
        let before = self.query.clone();
        region(ctx, "launcher", screen, |ui| {
            let outside = ui.interact(Id::new("launcher-outside"), screen, Sense::Click);
            let dark = ui.ctx.theme.dark;
            ui.painter().fill(screen, 0.0, Color::black(if dark { 0.35 } else { 0.12 }));
            ui.painter().fill(area, Corner::Radius(22.0), if dark { Color::hex(0x2A2A2C) } else { Color::WHITE });
            let inside = ui.ctx.input.pointer.map(|p| area.contains(p)).unwrap_or(false);
            if outside.clicked() && !inside {
                close = true;
            }
            let field = rect(area.min.x + 14.0, area.min.y + 11.0, area.width() - 28.0, 36.0);
            ui.in_rect(Id::new("launcher-field"), field, |ui| {
                let r = ui.add(TextEdit::new(&mut self.query).hint(hint).search().width(field.width()));
                if self.fresh {
                    ui.ctx.set_focus(Some(r.id));
                }
            });
            for (row, index) in (start..results.len()).take(visible).enumerate() {
                let target = results[index];
                let (title, detail) = match target {
                    Target::Folder(i) => {
                        let p = &self.folders[i];
                        let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "/".into());
                        (name, truncate_middle(&p.to_string_lossy(), 60))
                    }
                    Target::Command(i) => (commands[i].0.clone(), commands[i].1.clone()),
                };
                let r = rect(area.min.x + 8.0, area.min.y + FIELD + row as f32 * ROW, area.width() - 16.0, ROW);
                let res = ui.interact(Id::new(("launcher-row", row)), r, Sense::Click);
                let title_l = ui.layout_text(&title, &TextStyle::new(14.0).weight(Weight::Medium));
                let detail_l = ui.layout_text(&detail, &TextStyle::new(11.0));
                let mut p = ui.painter();
                if index == self.selected || res.hovered {
                    p.fill(r, Corner::Radius(12.0), pal.selection);
                }
                let icon = if matches!(target, Target::Folder(_)) { Icon::Folder } else { Icon::Flash };
                p.icon(vec2(r.min.x + 22.0, r.center().y), 18.0, icon, pal.accent);
                p.text(vec2(r.min.x + 44.0, r.min.y + 7.0), &title_l, pal.text());
                p.text(vec2(r.min.x + 44.0, r.min.y + 27.0), &detail_l, pal.text_secondary);
                if res.clicked() {
                    chosen = Some(target);
                }
            }
        });
        self.fresh = false;
        if self.query != before {
            self.selected = 0;
            results.clear();
            ctx.request_repaint();
        }
        match chosen {
            Some(Target::Folder(i)) => LauncherEvent::Folder(self.folders[i].clone()),
            Some(Target::Command(i)) => LauncherEvent::Command(i),
            None if close => LauncherEvent::Closed,
            None => LauncherEvent::Open,
        }
    }
}
