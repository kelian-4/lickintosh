use crate::chrome;
use crate::format::truncate;
use crate::theme::Palette;
use rust_glass::prelude::*;

pub fn nav_buttons(ctx: &mut Context, id: &'static str, pos: Vec2, can_back: bool, can_forward: bool) -> (bool, bool) {
    let area = rect(pos.x, pos.y, 92.0, 40.0);
    let (mut back, mut forward) = (false, false);
    chrome::toolbar_group(ctx, id, area, |ui| {
        let text = ui.surface.text_color();
        for (i, (icon, enabled)) in [(Icon::ChevronLeft, can_back), (Icon::ChevronRight, can_forward)].into_iter().enumerate() {
            let half = rect(area.min.x + 46.0 * i as f32, area.min.y, 46.0, area.height());
            let res = ui.interact(Id::new((id, i)), half, Sense::Click);
            let hover = ui.ctx.animate_bool(Id::new((id, "hover", i)), res.hovered, Tuning::SNAP);
            let mut p = ui.painter();
            if enabled && hover > 0.01 {
                p.fill(half.shrink(3.0), Corner::Capsule, Color::black(0.07 * hover + if res.held { 0.07 } else { 0.0 }));
            }
            p.icon(half.center(), 16.0, icon, if enabled { text } else { text.alpha(0.3) });
            if enabled && res.clicked() {
                if i == 0 {
                    back = true;
                } else {
                    forward = true;
                }
            }
        }
    });
    (back, forward)
}

pub fn toolbar_title(ctx: &mut Context, id: &'static str, pos: Vec2, text: &str) {
    let style = TextStyle::new(ctx.theme.body_size).weight(Weight::Semibold);
    let mut width = 0.0;
    region(ctx, (id, "measure"), rect(pos.x, pos.y, 10.0, 10.0), |ui| {
        width = ui.layout_text(text, &style).size.x;
    });
    let area = rect(pos.x, pos.y, (width + 34.0).min(240.0), 40.0);
    chrome::toolbar_group(ctx, id, area, |ui| {
        let layout = ui.layout_text(&crate::format::truncate(text, 28), &style);
        let color = ui.surface.text_color();
        ui.painter().text_centered(area, &layout, color, 1.0);
    });
}

pub fn search_capsule(ctx: &mut Context, id: &'static str, area: Rect, text: &mut String, hint: &str, take_focus: bool) -> bool {
    let mut focused = false;
    let old = ctx.theme.control_height;
    ctx.theme.control_height = area.height();
    region(ctx, id, area, |ui| {
        ui.in_rect(Id::new((id, "field")), area, |ui| {
            let r = ui.add(TextEdit::new(text).hint(hint).search().width(area.width()));
            if take_focus {
                ui.ctx.set_focus(Some(r.id));
            }
            focused = r.focused || take_focus;
        });
    });
    ctx.theme.control_height = old;
    focused
}

pub fn segmented_capsule(ctx: &mut Context, id: &'static str, area: Rect, selected: &mut usize, labels: &[&str]) {
    let n = labels.len().max(1);
    let w = area.width() / n as f32;
    let dark = ctx.theme.dark;
    let lens = ctx.theme.lens;
    let mut picked = None;
    let mut held_any = false;
    let mut lens_rect = None;
    chrome::toolbar_group(ctx, id, area, |ui| {
        let text = ui.surface.text_color();
        let target = vec2(area.min.x + w * *selected as f32, 0.0);
        let spring = {
            let seen: bool = ui.ctx.get(Id::new((id, "thumb")).with("seen"));
            if !seen {
                ui.ctx.set(Id::new((id, "thumb")).with("seen"), true);
                ui.ctx.set(Id::new((id, "thumb")), rust_glass::animation::Spring2d::new(target));
            }
            ui.ctx.animate_vec2(Id::new((id, "thumb")), target, Tuning::PRESS)
        };
        let thumb = spring.value();
        let velocity = spring.velocity().x;
        let mut hits = Vec::new();
        for i in 0..n {
            let seg = rect(area.min.x + w * i as f32, area.min.y, w, area.height());
            hits.push(ui.interact(Id::new((id, i)), seg, Sense::Drag));
        }
        held_any = hits.iter().any(|r| r.held);
        let press = ui.ctx.animate_bool(Id::new((id, "press")), held_any, Tuning::PRESS);
        let stretch = (velocity * 0.0006).clamp(-0.3, 0.3).abs();
        let grow = 7.0 * press;
        let base = rect(thumb.x, area.min.y, w, area.height()).shrink(3.0);
        let big = Rect::from_center_size(base.center(), vec2(base.width() * (1.0 + stretch * 0.9) + grow * 2.0, base.height() * (1.0 - stretch * 0.25) + grow));
        if press > 0.35 {
            lens_rect = Some(big);
        } else {
            ui.painter().fill(base, Corner::Capsule, if dark { Color::white(0.2) } else { Color::black(0.08) });
        }
        if held_any && let Some(p) = ui.ctx.input.pointer {
            let idx = (((p.x - area.min.x) / w).floor().max(0.0) as usize).min(n - 1);
            picked = Some(idx);
        }
        for (i, label) in labels.iter().enumerate() {
            let seg = rect(area.min.x + w * i as f32, area.min.y, w, area.height());
            let on = *selected == i;
            let hover = ui.ctx.animate_bool(Id::new((id, "hover", i)), hits[i].hovered && !on, Tuning::SNAP);
            let strength = ui.ctx.animate_bool(Id::new((id, "on", i)), on, Tuning::SNAP);
            let layout = ui.layout_text(label, &TextStyle::new(ui.ctx.theme.body_size).weight(if on { Weight::Semibold } else { Weight::Medium }));
            let mut p = ui.painter();
            if hover > 0.01 {
                p.fill(seg.shrink(3.0), Corner::Capsule, Color::black(0.05 * hover));
            }
            let ink = text.alpha(0.55 + 0.45 * strength);
            if label.starts_with('@') {
                view_glyph(&mut p, seg.center(), label, ink);
            } else {
                p.text_centered(seg, &layout, ink, 1.0);
            }
            if hits[i].clicked() && picked.is_none() {
                picked = Some(i);
            }
        }
    });
    if let Some(r) = lens_rect {
        Panel::new((id, "lens"), r).corner(Corner::Capsule).material(lens).padding(0.0).order(Order::Popup).show(ctx, |_| {});
    }
    if let Some(i) = picked {
        *selected = i;
    }
}

pub fn menu_capsule(ctx: &mut Context, id: &'static str, area: Rect, icon: Icon, items: impl FnOnce(&mut Ui) -> bool) {
    let popup_id = Id::new((id, "popup"));
    let mut clicked = false;
    chrome::toolbar_group(ctx, id, area, |ui| {
        let text = ui.surface.text_color();
        let res = ui.interact(Id::new((id, "button")), area, Sense::Click);
        let hover = ui.ctx.animate_bool(Id::new((id, "hover")), res.hovered, Tuning::SNAP);
        let mut p = ui.painter();
        if hover > 0.01 {
            p.fill(area.shrink(3.0), Corner::Capsule, Color::black(0.07 * hover + if res.held { 0.07 } else { 0.0 }));
        }
        p.icon(area.center(), 17.0, icon, text);
        clicked = res.clicked();
    });
    if clicked {
        let open = ctx.popup_open(popup_id);
        ctx.set_popup(popup_id, !open);
    }
    if ctx.popup_open(popup_id) {
        let mut close = false;
        rust_glass::widgets::popup::popup(ctx, popup_id, area, 240.0, |ui| {
            close = items(ui);
        });
        if close {
            ctx.set_popup(popup_id, false);
        }
    }
}

pub enum TabEvent {
    Switch(usize),
    Close(usize),
}

pub fn tab_bar(ctx: &mut Context, id: &'static str, area: Rect, titles: &[String], active: usize, pal: &Palette, dark: bool) -> Option<TabEvent> {
    let n = titles.len();
    if n == 0 {
        return None;
    }
    let tw = (area.width() / n as f32).min(220.0);
    let mut event = None;
    region(ctx, id, area, |ui| {
        for i in 0..n {
            let r = rect(area.min.x + tw * i as f32, area.min.y, tw - 4.0, area.height());
            let res = ui.interact(Id::new((id, "tab", i)), r, Sense::Click);
            let layout = ui.layout_text(&titles[i], &TextStyle::new(12.0).weight(Weight::Medium));
            let closer = rect(r.max.x - 22.0, r.min.y + 4.0, 18.0, 18.0);
            let cres = ui.interact(Id::new((id, "close", i)), closer, Sense::Click);
            let mut p = ui.painter();
            if i == active {
                p.fill(r, Corner::Radius(10.0), if dark { Color::white(0.14) } else { Color::black(0.08) });
            } else if res.hovered {
                p.fill(r, Corner::Radius(10.0), Color::black(0.04));
            }
            p.text_centered(r, &layout, pal.text(), 1.0);
            if res.hovered || i == active {
                p.icon(closer.center(), 9.0, Icon::Close, pal.text_secondary);
            }
            if cres.clicked() {
                event = Some(TabEvent::Close(i));
            } else if res.clicked() {
                event = Some(TabEvent::Switch(i));
            }
        }
    });
    event
}

pub struct HeaderColumn<'a> {
    pub label: &'a str,
    pub x: f32,
}

pub fn sortable_header(ctx: &mut Context, id: &'static str, bar: Rect, columns: &[HeaderColumn], sort_col: usize, ascending: bool, pal: &Palette) -> Option<usize> {
    let mut clicked = None;
    region(ctx, id, bar, |ui| {
        ui.painter().fill(bar, 0.0, pal.window);
        ui.painter().line(vec2(bar.min.x, bar.max.y), vec2(bar.max.x, bar.max.y), 1.0, Color::black(0.1));
        for (i, col) in columns.iter().enumerate() {
            let layout = ui.layout_text(col.label, &TextStyle::new(12.0).weight(Weight::Semibold));
            let width = if i == 0 { 200.0 } else { layout.size.x + 24.0 };
            let r = rect(col.x - 4.0, bar.min.y, width, bar.height());
            let res = ui.interact(Id::new((id, "col", i)), r, Sense::Click);
            let mut p = ui.painter();
            p.text(vec2(col.x, bar.center().y - layout.size.y * 0.5), &layout, pal.text_secondary);
            if sort_col == i {
                let icon = if ascending { Icon::ChevronUp } else { Icon::ChevronDown };
                p.icon(vec2(col.x + layout.size.x + 10.0, bar.center().y), 10.0, icon, pal.text_secondary);
            }
            if res.clicked() {
                clicked = Some(i);
            }
        }
    });
    clicked
}

pub struct TextPrompt {
    pub value: String,
    pub error: bool,
    fresh: bool,
    select: bool,
}

impl TextPrompt {
    pub fn new(value: String) -> Self {
        Self { value, error: false, fresh: true, select: false }
    }
}

#[derive(PartialEq, Eq)]
pub enum PromptResult {
    Open,
    Commit,
    Cancel,
}

pub struct PromptLabels<'a> {
    pub title: &'a str,
    pub hint: &'a str,
    pub error: &'a str,
    pub ok: &'a str,
    pub cancel: &'a str,
}

pub fn text_prompt(ctx: &mut Context, id: &'static str, state: &mut TextPrompt, labels: &PromptLabels) -> PromptResult {
    let mut open = true;
    let mut commit = false;
    let mut cancel = false;
    modal(ctx, Id::new(id), &mut open, 380.0, |ui| {
        ui.heading(labels.title);
        ui.space(6.0);
        if state.select {
            let all = rust_glass::input::Modifiers { command: true, ..Default::default() };
            ui.ctx.input.keys.push((rust_glass::input::Key::Char('a'), all));
            state.select = false;
        }
        let r = ui.text_edit(&mut state.value, labels.hint);
        if state.fresh {
            ui.ctx.set_focus(Some(r.id));
            state.fresh = false;
            state.select = true;
        }
        if state.error {
            ui.secondary(labels.error);
        }
        ui.space(6.0);
        ui.horizontal_right(|ui| {
            if ui.button(labels.cancel).clicked() {
                cancel = true;
            }
            if ui.prominent_button(labels.ok).clicked() {
                commit = true;
            }
        });
        if ui.ctx.input.take_key(rust_glass::input::Key::Enter) {
            commit = true;
        }
    });
    if commit {
        PromptResult::Commit
    } else if cancel || !open {
        PromptResult::Cancel
    } else {
        PromptResult::Open
    }
}

pub fn empty_state(ctx: &mut Context, id: &'static str, area: Rect, text: &str) {
    region(ctx, id, area, |ui| {
        ui.in_rect(Id::new((id, "text")), rect(area.min.x, area.center().y - 20.0, area.width(), 40.0), |ui| {
            ui.align = Align::Center;
            ui.secondary(text);
        });
    });
}

pub fn path_bar(ctx: &mut Context, id: &'static str, area: Rect, segments: &[String], pal: &Palette) -> Option<usize> {
    let mut clicked = None;
    region(ctx, id, area, |ui| {
        ui.painter().fill(area, 0.0, pal.window);
        let mut x = area.min.x + 14.0;
        let last = segments.len().saturating_sub(1);
        for (i, seg) in segments.iter().enumerate() {
            let weight = if i == last { Weight::Semibold } else { Weight::Regular };
            let layout = ui.layout_text(seg, &TextStyle::new(12.0).weight(weight));
            let r = rect(x - 4.0, area.min.y, layout.size.x + 8.0, area.height());
            let res = ui.interact(Id::new((id, i)), r, Sense::Click);
            let mut p = ui.painter();
            if res.hovered {
                p.fill(r.shrink2(vec2(0.0, 4.0)), Corner::Radius(6.0), Color::black(0.06));
            }
            let color = if i == last { pal.text() } else { pal.text_secondary };
            p.text(vec2(x, area.center().y - layout.size.y * 0.5), &layout, color);
            x += layout.size.x + 6.0;
            if i != last {
                p.icon(vec2(x + 4.0, area.center().y), 9.0, Icon::ChevronRight, pal.text_secondary);
                x += 14.0;
            }
            if res.clicked() {
                clicked = Some(i);
            }
        }
    });
    clicked
}

pub fn status_bar(ctx: &mut Context, id: &'static str, area: Rect, text: &str, pal: &Palette) {
    region(ctx, id, area, |ui| {
        ui.painter().fill(area, 0.0, pal.window);
        let layout = ui.layout_text(text, &TextStyle::new(12.0));
        ui.painter().text_centered(area, &layout, pal.text_secondary, 1.0);
    });
}

pub fn info_dialog(ctx: &mut Context, id: &'static str, open: &mut bool, title: &str, rows: &[(String, String)]) {
    modal(ctx, Id::new(id), open, 440.0, |ui| {
        ui.heading(title);
        ui.space(8.0);
        for (k, v) in rows {
            let key_l = ui.layout_text(k, &TextStyle::new(13.0));
            let val_l = ui.layout_text(&truncate(v, 44), &TextStyle::new(13.0));
            let row = ui.allocate(vec2(ui.available_width(), 26.0));
            let mut p = ui.painter();
            let sec = Color::black(0.5);
            p.text(vec2(row.min.x, row.center().y - key_l.size.y * 0.5), &key_l, sec);
            p.text(vec2(row.min.x + 150.0, row.center().y - val_l.size.y * 0.5), &val_l, Color::black(0.88));
        }
    });
}

pub enum SidebarIcon {
    Builtin(Icon),
    Texture(crate::thumbs::Tex),
    Dot(Color),
}

pub enum SidebarItem<'a> {
    Header(&'a str),
    Row { icon: SidebarIcon, label: &'a str, ejectable: bool },
}

#[derive(Default)]
pub struct SidebarOut {
    pub clicked: Option<usize>,
    pub eject: Option<usize>,
    pub hovered: Option<usize>,
}

pub fn sidebar_list(ui: &mut Ui, selected: Option<usize>, items: &[SidebarItem], hint_color: Color) -> SidebarOut {
    let mut out = SidebarOut::default();
    let w = ui.available_width();
    let old = ui.spacing;
    ui.spacing = 0.0;
    let mut rects: Vec<Rect> = Vec::with_capacity(items.len());
    for item in items {
        match item {
            SidebarItem::Header(_) => {
                ui.space(8.0);
                rects.push(ui.allocate(vec2(w, 22.0)));
            }
            SidebarItem::Row { .. } => rects.push(ui.allocate(vec2(w, 28.0))),
        }
    }
    let accent = ui.ctx.theme.accent;
    let text_color = ui.surface.text_color();
    let strong = ui.surface.strong_fill_color();
    let soft = ui.surface.fill_color();
    let body = ui.ctx.theme.body_size;
    if let Some(sel) = selected.and_then(|s| rects.get(s).copied()) {
        let hl_id = Id::new("sidebar-highlight");
        let y = animate_pos(ui.ctx, hl_id, vec2(sel.min.y, sel.height()), Tuning::PRESS);
        let hl = rect(sel.min.x, y.x, sel.width(), y.y);
        ui.painter().fill(hl, Corner::Radius(8.0), strong);
    }
    for (i, (item, r)) in items.iter().zip(rects.iter()).enumerate() {
        match item {
            SidebarItem::Header(text) => {
                let layout = ui.layout_text(text, &TextStyle::new(11.0).weight(Weight::Semibold));
                ui.painter().text(vec2(r.min.x + 10.0, r.center().y - layout.size.y * 0.5), &layout, hint_color);
            }
            SidebarItem::Row { icon, label, ejectable } => {
                let res = ui.interact(Id::new(("sidebar-row", i)), *r, Sense::Press);
                let eject_rect = rect(r.max.x - 28.0, r.min.y + 4.0, 20.0, 20.0);
                let eject = if *ejectable { Some(ui.interact(Id::new(("eject", i)), eject_rect, Sense::Click)) } else { None };
                let on = selected == Some(i);
                let hover = ui.ctx.animate_bool(Id::new(("sidebar-hover", i)), res.hovered && !on, Tuning::SNAP);
                let tint = ui.ctx.animate_bool(Id::new(("sidebar-tint", i)), on, Tuning::SNAP);
                let layout = ui.layout_text(label, &TextStyle::new(body));
                let pointer_in = ui.ctx.input.pointer.map(|p| r.contains(p)).unwrap_or(false);
                let icon_color = text_color.lerp(accent, tint);
                let mut p = ui.painter();
                if hover > 0.01 {
                    p.fill(*r, Corner::Radius(8.0), fade(soft, hover));
                }
                match icon {
                    SidebarIcon::Dot(c) => p.fill(Rect::from_center_size(vec2(r.min.x + 17.0, r.center().y), vec2(10.0, 10.0)), Corner::Radius(5.0), *c),
                    SidebarIcon::Builtin(i) => p.icon(vec2(r.min.x + 17.0, r.center().y), 14.0, *i, icon_color),
                    SidebarIcon::Texture(t) => p.image(Rect::from_center_size(vec2(r.min.x + 17.0, r.center().y), vec2(16.0, 16.0)), 0.0, t.id, rect(0.0, 0.0, 1.0, 1.0), icon_color),
                }
                p.text(vec2(r.min.x + 32.0, r.center().y - layout.size.y * 0.5), &layout, text_color);
                if let Some(e) = &eject {
                    let c = eject_rect.center();
                    p.icon(vec2(c.x, c.y - 2.0), 11.0, Icon::ChevronUp, hint_color);
                    p.line(vec2(c.x - 5.0, c.y + 5.0), vec2(c.x + 5.0, c.y + 5.0), 1.6, hint_color);
                    if e.clicked() {
                        out.eject = Some(i);
                    }
                }
                if pointer_in {
                    out.hovered = Some(i);
                }
                if res.clicked && out.eject.is_none() {
                    out.clicked = Some(i);
                }
            }
        }
    }
    ui.spacing = old;
    out
}

pub fn animate_pos(ctx: &mut Context, id: Id, target: Vec2, tuning: Tuning) -> Vec2 {
    let seen_id = id.with("seen");
    let seen: bool = ctx.get(seen_id);
    if !seen {
        ctx.set(seen_id, true);
        ctx.set(id, rust_glass::animation::Spring2d::new(target));
    }
    ctx.animate_vec2(id, target, tuning).value()
}

pub fn fade(color: Color, amount: f32) -> Color {
    color.alpha(color.a * amount.clamp(0.0, 1.0))
}

fn view_glyph(p: &mut rust_glass::Painter, c: Vec2, name: &str, ink: Color) {
    let bar = |p: &mut rust_glass::Painter, x: f32, y: f32, w: f32, h: f32| p.fill(rect(c.x + x, c.y + y, w, h), Corner::Radius(1.2), ink);
    match name {
        "@grid" => {
            for (x, y) in [(-7.0, -7.0), (1.0, -7.0), (-7.0, 1.0), (1.0, 1.0)] {
                bar(p, x, y, 6.0, 6.0);
            }
        }
        "@list" => {
            for y in [-6.0, -1.0, 4.0] {
                bar(p, -8.0, y, 2.4, 2.0);
                bar(p, -3.5, y, 11.5, 2.0);
            }
        }
        "@columns" => {
            for x in [-8.0, -2.0, 4.0] {
                bar(p, x, -7.0, 4.4, 14.0);
            }
        }
        _ => {
            bar(p, -8.0, -7.0, 16.0, 9.0);
            for x in [-8.0, -2.0, 4.0] {
                bar(p, x, 4.0, 4.4, 3.4);
            }
        }
    }
}

pub fn icon_capsule(ctx: &mut Context, id: &'static str, area: Rect, icon: impl Into<Glyph>) -> bool {
    let glyph = icon.into();
    let mut clicked = false;
    chrome::toolbar_group(ctx, id, area, |ui| {
        let res = ui.interact(Id::new((id, "button")), area, Sense::Click);
        let color = ui.surface.text_color();
        let mut p = ui.painter();
        if res.hovered {
            p.fill(area.shrink(3.0), Corner::Capsule, Color::black(0.06));
        }
        draw_toolbar_glyph(&mut p, area.center(), 17.0, glyph, color);
        clicked = res.clicked();
    });
    clicked
}

pub fn breadcrumb_capsule(ctx: &mut Context, id: &'static str, area: Rect, segments: &[String]) -> Option<usize> {
    let mut clicked = None;
    chrome::toolbar_group(ctx, id, area, |ui| {
        let text = ui.surface.text_color();
        let layouts: Vec<_> = segments
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let weight = if i + 1 == segments.len() { Weight::Semibold } else { Weight::Regular };
                ui.layout_text(&truncate(s, 24), &TextStyle::new(13.0).weight(weight))
            })
            .collect();
        let mut first = layouts.len().saturating_sub(1);
        let mut used = layouts.last().map(|l| l.size.x).unwrap_or(0.0);
        while first > 0 && used + layouts[first - 1].size.x + 26.0 < area.width() - 32.0 {
            first -= 1;
            used += layouts[first].size.x + 26.0;
        }
        let mut x = area.min.x + 16.0;
        for i in first..layouts.len() {
            let w = layouts[i].size.x;
            let r = rect(x - 6.0, area.min.y + 6.0, w + 12.0, area.height() - 12.0);
            let res = ui.interact(Id::new((id, i)), r, Sense::Click);
            let mut p = ui.painter();
            if res.hovered {
                p.fill(r, Corner::Radius(8.0), Color::black(0.06));
            }
            let color = if i + 1 == layouts.len() { text } else { text.alpha(0.55) };
            p.text(vec2(x, area.center().y - layouts[i].size.y * 0.5), &layouts[i], color);
            x += w;
            if i + 1 < layouts.len() {
                p.icon(vec2(x + 13.0, area.center().y), 9.0, Icon::ChevronRight, text.alpha(0.4));
                x += 26.0;
            }
            if res.clicked() {
                clicked = Some(i);
            }
        }
    });
    clicked
}

pub enum ProgressAction {
    None,
    Toggle,
    Cancel,
}

pub fn progress_panel(ctx: &mut Context, id: &'static str, area: Rect, label: &str, fraction: f32, paused: bool) -> ProgressAction {
    let mut action = ProgressAction::None;
    Panel::new(id, area).corner(Corner::Radius(16.0)).padding(0.0).order(Order::Popup).show(ctx, |ui| {
        let text = ui.surface.text_color();
        let accent = ui.ctx.theme.accent;
        let layout = ui.layout_text(&truncate(label, 28), &TextStyle::new(12.0));
        let close = rect(area.max.x - 34.0, area.center().y - 12.0, 24.0, 24.0);
        let toggle = rect(area.max.x - 62.0, area.center().y - 12.0, 24.0, 24.0);
        let cancel = ui.interact(Id::new((id, "cancel")), close, Sense::Click);
        let pause = ui.interact(Id::new((id, "pause")), toggle, Sense::Click);
        let mut p = ui.painter();
        p.text(vec2(area.min.x + 14.0, area.min.y + 10.0), &layout, text);
        let track = rect(area.min.x + 14.0, area.max.y - 16.0, area.width() - 88.0, 6.0);
        p.fill(track, Corner::Radius(3.0), Color::black(0.12));
        p.fill(rect(track.min.x, track.min.y, track.width() * fraction.clamp(0.0, 1.0), 6.0), Corner::Radius(3.0), accent);
        let c = toggle.center();
        if paused {
            p.icon(c, 12.0, Icon::Play, text.alpha(0.7));
        } else {
            p.fill(rect(c.x - 4.5, c.y - 5.0, 3.0, 10.0), Corner::Radius(1.0), text.alpha(0.6));
            p.fill(rect(c.x + 1.5, c.y - 5.0, 3.0, 10.0), Corner::Radius(1.0), text.alpha(0.6));
        }
        p.icon(close.center(), 11.0, Icon::Close, text.alpha(0.6));
        if cancel.clicked() {
            action = ProgressAction::Cancel;
        } else if pause.clicked() {
            action = ProgressAction::Toggle;
        }
    });
    action
}

pub struct TreeRow {
    pub depth: usize,
    pub label: String,
    pub expanded: bool,
    pub selected: bool,
}

pub enum TreeEvent {
    Toggle(usize),
    Open(usize),
}

pub fn tree_list(ui: &mut Ui, rows: &[TreeRow]) -> Option<TreeEvent> {
    let mut event = None;
    ui.spacing = 0.0;
    let w = ui.available_width();
    for (i, row) in rows.iter().enumerate() {
        let r = ui.allocate(vec2(w, 26.0));
        let x = r.min.x + 6.0 + 14.0 * row.depth as f32;
        let arrow = rect(x - 4.0, r.min.y + 4.0, 18.0, 18.0);
        let body = ui.interact(Id::new(("tree-row", i)), r, Sense::Click);
        let toggle = ui.interact(Id::new(("tree-arrow", i)), arrow, Sense::Click);
        let layout = ui.layout_text(&truncate(&row.label, 24), &TextStyle::new(13.0));
        let text = ui.surface.text_color();
        let strong = ui.surface.strong_fill_color();
        let mut p = ui.painter();
        if row.selected {
            p.fill(r, Corner::Radius(8.0), strong);
        }
        p.icon(arrow.center(), 9.0, if row.expanded { Icon::ChevronDown } else { Icon::ChevronRight }, text.alpha(0.55));
        p.icon(vec2(x + 24.0, r.center().y), 13.0, Icon::Folder, text.alpha(0.8));
        p.text(vec2(x + 36.0, r.center().y - layout.size.y * 0.5), &layout, text);
        if toggle.clicked() {
            event = Some(TreeEvent::Toggle(i));
        } else if body.clicked() {
            event = Some(TreeEvent::Open(i));
        }
    }
    event
}

pub fn plain_button(ui: &mut Ui, id: &'static str, area: Rect, icon: impl Into<Glyph>, active: bool) -> bool {
    let glyph = icon.into();
    let res = ui.interact(Id::new(id), area, Sense::Click);
    let text = ui.surface.text_color();
    let soft = ui.surface.strong_fill_color();
    let mut p = ui.painter();
    if active || res.hovered {
        p.fill(area, Corner::Radius(8.0), soft);
    }
    draw_toolbar_glyph(&mut p, area.center(), 14.0, glyph, text);
    res.clicked()
}

pub fn popup_menu(ctx: &mut Context, id: &'static str, toggle: bool, anchor: Rect, items: impl FnOnce(&mut Ui) -> bool) {
    let popup_id = Id::new((id, "popup"));
    if toggle {
        let open = ctx.popup_open(popup_id);
        ctx.set_popup(popup_id, !open);
    }
    if ctx.popup_open(popup_id) {
        let mut close = false;
        rust_glass::widgets::popup::popup(ctx, popup_id, anchor, 250.0, |ui| {
            close = items(ui);
        });
        if close {
            ctx.set_popup(popup_id, false);
        }
    }
}

pub fn button_pair(ctx: &mut Context, id: &'static str, area: Rect, icons: [Glyph; 2]) -> (bool, bool) {
    let mut clicked = [false; 2];
    chrome::toolbar_group(ctx, id, area, |ui| {
        let text = ui.surface.text_color();
        let w = area.width() * 0.5;
        for (i, icon) in icons.into_iter().enumerate() {
            let half = rect(area.min.x + w * i as f32, area.min.y, w, area.height());
            let res = ui.interact(Id::new((id, i)), half, Sense::Click);
            let mut p = ui.painter();
            if res.hovered {
                p.fill(half.shrink(3.0), Corner::Capsule, Color::black(0.07));
            }
            draw_toolbar_glyph(&mut p, half.center(), 16.0, icon, text);
            clicked[i] = res.clicked();
        }
    });
    (clicked[0], clicked[1])
}

#[derive(Clone, Copy)]
pub enum Glyph {
    Icon(Icon),
    Sidebar,
    Split,
}

impl From<Icon> for Glyph {
    fn from(icon: Icon) -> Self {
        Self::Icon(icon)
    }
}

pub fn draw_toolbar_glyph(p: &mut rust_glass::Painter, c: Vec2, size: f32, glyph: Glyph, ink: Color) {
    match glyph {
        Glyph::Icon(icon) => p.icon(c, size, icon, ink),
        Glyph::Sidebar | Glyph::Split => {
            p.stroke(rect(c.x - 8.0, c.y - 6.5, 16.0, 13.0), Corner::Radius(3.0), 1.4, ink);
            let x = if matches!(glyph, Glyph::Sidebar) { c.x - 2.5 } else { c.x };
            p.line(vec2(x, c.y - 6.5), vec2(x, c.y + 6.5), 1.4, ink);
        }
    }
}
