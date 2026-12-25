use crate::theme::Palette;
use rust_glass::context::HostCommand;
use rust_glass::prelude::*;
use std::process::Command;

pub const INSET: f32 = 8.0;
pub const SIDEBAR_WIDTH: f32 = 224.0;
pub const TOOLBAR_HEIGHT: f32 = 52.0;
pub const SIDEBAR_RADIUS: f32 = 26.0;

#[derive(Clone, Copy)]
pub struct Frame {
    pub screen: Rect,
    pub sidebar: Rect,
    pub content: Rect,
    pub toolbar_y: f32,
}

pub fn frame(screen: Rect) -> Frame {
    let sidebar = rect(INSET, INSET, SIDEBAR_WIDTH, screen.height() - 2.0 * INSET);
    let content = Rect { min: vec2(sidebar.max.x + INSET, 0.0), max: screen.max };
    Frame { screen, sidebar, content, toolbar_y: INSET + 2.0 }
}

pub fn background(ctx: &mut Context, palette: &Palette) {
    let screen = ctx.screen.expand(64.0);
    ctx.background().fill(screen, 0.0, palette.window);
}

fn hypr(args: &[&str]) {
    let _ = Command::new("hyprctl").arg("dispatch").args(args).spawn();
}

pub fn traffic_lights(ui: &mut Ui, origin: Vec2, labels: [&str; 3]) -> Option<usize> {
    let size = 12.0;
    let gap = 8.0;
    let colors = [Color::hex(0xFF5F57), Color::hex(0xFEBC2E), Color::hex(0x28C840)];
    let whole = rect(origin.x, origin.y, 3.0 * size + 2.0 * gap, size).expand(4.0);
    let group_hover = ui.interact(Id::new("lights-hover"), whole, Sense::Hover).hovered;
    let mut action = None;
    for (i, color) in colors.iter().enumerate() {
        let r = rect(origin.x + i as f32 * (size + gap), origin.y, size, size);
        let res = ui.interact(Id::new(("light", i)), r, Sense::Click);
        let fill = if res.held { color.lerp(Color::black(1.0), 0.2) } else { *color };
        let mut p = ui.painter();
        p.fill(r, Corner::Radius(size / 2.0), fill);
        p.stroke(r, Corner::Radius(size / 2.0), 0.5, Color::black(0.18));
        if group_hover {
            let glyph = match i {
                0 => Icon::Close,
                1 => Icon::Minus,
                _ => Icon::Plus,
            };
            p.icon(r.center(), 8.0, glyph, Color::black(0.55));
        }
        if res.clicked() {
            action = Some(i);
        }
        res.on_hover_text(ui, labels[i]);
    }
    action
}

pub fn window_action(ctx: &mut Context, index: usize) {
    match index {
        0 => ctx.host_commands.push(HostCommand::Close),
        1 => hypr(&["movetoworkspacesilent", "special:minimized"]),
        _ => hypr(&["fullscreen", "1"]),
    }
}

pub fn sidebar(ctx: &mut Context, id: &'static str, area: Rect, f: impl FnOnce(&mut Ui)) {
    let dark = ctx.theme.dark;
    let fill = crate::theme::palette(dark).sidebar;
    region(ctx, id, area, |ui| {
        let mut p = ui.painter();
        p.fill(area, Corner::Radius(SIDEBAR_RADIUS), fill);
        ui.in_rect(Id::new((id, "inner")), area.shrink(10.0), f);
    });
}

pub fn toolbar_group(ctx: &mut Context, id: &'static str, area: Rect, f: impl FnOnce(&mut Ui)) {
    let dark = ctx.theme.dark;
    let radius = area.height() * 0.5;
    if !dark {
        for step in 1..=5 {
            let grow = step as f32 * 1.6;
            let halo = Rect { min: vec2(area.min.x - grow, area.min.y - grow + 2.0), max: vec2(area.max.x + grow, area.max.y + grow + 2.0) };
            ctx.background().fill(halo, radius + grow, Color::black(0.012));
        }
    }
    region(ctx, id, area, |ui| {
        ui.painter().fill(area, Corner::Radius(radius), if dark { Color::hex(0x2C2C2E) } else { Color::WHITE });
        f(ui);
    });
}
