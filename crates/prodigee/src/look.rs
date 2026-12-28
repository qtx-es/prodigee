//! How everything looks: the letters, the colors and the icons. What is on is
//! amber; the rest is grey, so that the colors left are those of the modules.

use crate::widgets::*;
use eframe::egui::*;
use std::sync::Arc;

/// From the back to the front.
pub const DEEP: Color32 = Color32::from_rgb(15, 16, 18);
pub const PANEL: Color32 = Color32::from_rgb(26, 27, 30);
pub const RAISED: Color32 = Color32::from_rgb(40, 42, 46);
pub const HOT: Color32 = Color32::from_rgb(56, 58, 64);
pub const EDGE: Color32 = Color32::from_rgb(50, 52, 57);
pub const FAINT: Color32 = Color32::from_rgb(112, 114, 120);
/// Behind what is chosen.
pub const GLOW: Color32 = Color32::from_rgb(76, 57, 26);
pub const RED: Color32 = Color32::from_rgb(240, 78, 64);
pub const GREEN: Color32 = Color32::from_rgb(96, 206, 120);

const STRONG: &str = "strong";

/// For titles.
pub fn strong(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(STRONG.into()))
}

pub fn dress(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    for (name, data) in [
        ("inter", include_bytes!("../fonts/Inter-Regular.ttf").as_slice()),
        (STRONG, include_bytes!("../fonts/Inter-SemiBold.ttf").as_slice()),
        ("mono", include_bytes!("../fonts/JetBrainsMono-Medium.ttf").as_slice()),
    ] {
        fonts.font_data.insert(name.into(), Arc::new(FontData::from_static(data)));
    }
    // those that came stay behind, for the signs that these do not have
    let rest = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let with = |first: &str| std::iter::once(first.to_string()).chain(rest.iter().cloned()).collect::<Vec<_>>();
    fonts.families.insert(FontFamily::Name(STRONG.into()), with(STRONG));
    fonts.families.insert(FontFamily::Proportional, with("inter"));
    fonts.families.entry(FontFamily::Monospace).or_default().insert(0, "mono".into());
    ctx.set_fonts(fonts);

    ctx.set_theme(Theme::Dark);
    ctx.style_mut_of(Theme::Dark, |style| {
        for (which, font) in [
            (TextStyle::Small, FontId::proportional(10.5)),
            (TextStyle::Body, FontId::proportional(12.5)),
            (TextStyle::Button, FontId::proportional(12.5)),
            (TextStyle::Heading, strong(16.0)),
            (TextStyle::Monospace, FontId::monospace(12.5)),
        ] {
            style.text_styles.insert(which, font);
        }
        style.spacing.item_spacing = vec2(6.0, 4.0);
        style.spacing.button_padding = vec2(9.0, 4.0);
        style.spacing.interact_size.y = 24.0;
        style.spacing.menu_margin = Margin::same(8);
        style.spacing.window_margin = Margin::same(14);
        style.spacing.scroll = style::ScrollStyle { bar_width: 8.0, floating: true, floating_width: 4.0, dormant_handle_opacity: 0.35, ..style::ScrollStyle::floating() };
        style.interaction.tooltip_delay = 0.45;
        let v = &mut style.visuals;
        v.panel_fill = PANEL;
        v.window_fill = Color32::from_rgb(32, 33, 37);
        v.window_stroke = Stroke::new(1.0, EDGE);
        v.window_corner_radius = CornerRadius::same(10);
        v.menu_corner_radius = CornerRadius::same(8);
        v.window_shadow = Shadow { offset: [0, 12], blur: 32, spread: 0, color: Color32::from_black_alpha(140) };
        v.popup_shadow = Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(120) };
        v.extreme_bg_color = DEEP;
        v.faint_bg_color = Color32::from_rgb(31, 32, 36);
        v.selection.bg_fill = GLOW;
        v.selection.stroke = Stroke::new(1.0, LIT);
        v.override_text_color = None;
        let round = CornerRadius::same(5);
        let line = |c| Stroke::new(1.0, c);
        for (w, fill, border, ink) in [
            (&mut v.widgets.noninteractive, PANEL, EDGE, Color32::from_rgb(200, 200, 198)),
            (&mut v.widgets.inactive, RAISED, Color32::TRANSPARENT, INK),
            (&mut v.widgets.hovered, HOT, Color32::from_rgb(78, 80, 88), Color32::WHITE),
            (&mut v.widgets.active, Color32::from_rgb(66, 68, 76), LIT, Color32::WHITE),
            (&mut v.widgets.open, HOT, EDGE, INK),
        ] {
            (w.bg_fill, w.weak_bg_fill, w.bg_stroke, w.fg_stroke, w.corner_radius, w.expansion) = (fill, fill, line(border), line(ink), round, 0.0);
        }
    });
}

/// The ink that can be read over a color.
pub fn ink_on(color: Color32) -> Color32 {
    let light = 0.299 * color.r() as f32 + 0.587 * color.g() as f32 + 0.114 * color.b() as f32;
    if light > 140.0 { Color32::from_rgb(20, 20, 22) } else { Color32::WHITE }
}

pub fn mix(a: Color32, b: Color32, k: f32) -> Color32 {
    a.lerp_to_gamma(b, k)
}

#[derive(Clone, Copy, PartialEq)]
pub enum Icon {
    Play,
    Stop,
    Start,
    Record,
    Loop,
    Click,
    CountIn,
    Write,
    Undo,
    Redo,
    Rack,
    Mixer,
    Curve,
    Room,
    Cables,
    Tracks,
    Keys,
    Chat,
    Power,
    Arrow,
    Cut,
    Mute,
    Erase,
    Follow,
    Tall,
    Send,
    Close,
    Up,
    Down,
    Right,
    Wave,
    Drum,
}

/// Drawn with lines in a square of 16, so that it is sharp at any size.
pub fn icon(painter: &Painter, rect: Rect, which: Icon, color: Color32) {
    let k = rect.width().min(rect.height()) / 16.0;
    let at = |x: f32, y: f32| rect.center() + vec2(x - 8.0, y - 8.0) * k;
    let pen = Stroke::new((1.5 * k).max(1.0), color);
    let line = |points: &[(f32, f32)]| { painter.add(Shape::line(points.iter().map(|p| at(p.0, p.1)).collect(), pen)); };
    let solid = |points: &[(f32, f32)]| { painter.add(Shape::convex_polygon(points.iter().map(|p| at(p.0, p.1)).collect(), color, Stroke::NONE)); };
    let plate = |x: f32, y: f32, w: f32, h: f32| { painter.rect_filled(Rect::from_min_max(at(x, y), at(x + w, y + h)), k, color); };
    let frame = |x: f32, y: f32, w: f32, h: f32| { painter.rect_stroke(Rect::from_min_max(at(x, y), at(x + w, y + h)), 1.5 * k, pen, StrokeKind::Middle); };
    // in turns, from the right and down
    let arc = |x: f32, y: f32, r: f32, from: f32, to: f32| {
        painter.add(Shape::line((0..=20).map(|i| at(x, y) + Vec2::angled((from + (to - from) * i as f32 / 20.0) * std::f32::consts::TAU) * r * k).collect(), pen));
    };
    match which {
        Icon::Play => solid(&[(4.5, 2.5), (13.5, 8.0), (4.5, 13.5)]),
        Icon::Stop => plate(3.5, 3.5, 9.0, 9.0),
        Icon::Start => {
            plate(3.0, 3.5, 1.8, 9.0);
            solid(&[(13.0, 3.5), (13.0, 12.5), (6.0, 8.0)]);
        }
        Icon::Record => _ = painter.circle_filled(at(8.0, 8.0), 5.0 * k, color),
        Icon::Loop => {
            line(&[(12.5, 7.0), (12.5, 5.5), (11.5, 4.5), (3.0, 4.5)]);
            line(&[(3.5, 9.0), (3.5, 10.5), (4.5, 11.5), (13.0, 11.5)]);
            line(&[(5.2, 2.2), (2.8, 4.5), (5.2, 6.8)]);
            line(&[(10.8, 9.2), (13.2, 11.5), (10.8, 13.8)]);
        }
        Icon::Click => {
            line(&[(6.0, 2.5), (10.0, 2.5), (12.5, 13.5), (3.5, 13.5), (6.0, 2.5)]);
            line(&[(7.5, 10.5), (12.5, 4.0)]);
            line(&[(4.3, 10.5), (11.7, 10.5)]);
        }
        Icon::CountIn => {
            for (x, y) in [(2.5, 9.0), (5.5, 7.0), (8.5, 5.0)] {
                plate(x, y, 1.7, 13.0 - y);
            }
            solid(&[(11.2, 5.0), (15.2, 8.9), (11.2, 12.8)]);
        }
        Icon::Write => {
            line(&[(3.0, 13.0), (3.8, 9.8), (10.8, 2.8), (13.2, 5.2), (6.2, 12.2), (3.0, 13.0)]);
            line(&[(9.0, 4.6), (11.4, 7.0)]);
        }
        Icon::Undo => {
            line(&[(6.0, 3.0), (2.8, 6.2), (6.0, 9.4)]);
            line(&[(2.8, 6.2), (9.5, 6.2)]);
            arc(9.5, 9.4, 3.2, -0.25, 0.25);
            line(&[(9.5, 12.6), (6.0, 12.6)]);
        }
        Icon::Redo => {
            line(&[(10.0, 3.0), (13.2, 6.2), (10.0, 9.4)]);
            line(&[(13.2, 6.2), (6.5, 6.2)]);
            arc(6.5, 9.4, 3.2, 0.25, 0.75);
            line(&[(6.5, 12.6), (10.0, 12.6)]);
        }
        Icon::Rack => {
            for y in [2.5, 6.5, 10.5] {
                frame(2.5, y, 11.0, 3.0);
            }
        }
        Icon::Mixer => {
            for (x, y) in [(3.5, 9.5), (8.0, 5.0), (12.5, 8.0)] {
                line(&[(x, 2.5), (x, 13.5)]);
                plate(x - 1.8, y - 1.3, 3.6, 2.6);
            }
        }
        Icon::Curve => {
            line(&[(2.0, 11.5), (4.0, 11.0), (5.4, 8.0), (6.5, 4.6), (7.6, 4.6), (9.0, 8.0), (10.4, 9.6), (12.0, 9.2), (14.0, 6.5)]);
            line(&[(2.0, 14.0), (14.0, 14.0)]);
        }
        Icon::Room => {
            frame(2.5, 2.5, 11.0, 11.0);
            painter.circle_filled(at(8.0, 9.0), 1.6 * k, color);
            arc(8.0, 9.0, 4.0, 0.58, 0.92);
        }
        Icon::Cables => {
            painter.circle_stroke(at(3.6, 4.5), 1.9 * k, pen);
            painter.circle_stroke(at(12.4, 4.5), 1.9 * k, pen);
            line(&[(3.6, 6.5), (4.0, 9.6), (5.6, 11.9), (8.0, 12.7), (10.4, 11.9), (12.0, 9.6), (12.4, 6.5)]);
        }
        Icon::Tracks => {
            plate(2.0, 3.0, 6.0, 2.4);
            plate(6.0, 6.8, 8.0, 2.4);
            plate(3.5, 10.6, 5.5, 2.4);
        }
        Icon::Keys => {
            frame(2.0, 3.5, 12.0, 9.0);
            line(&[(6.0, 8.5), (6.0, 12.5)]);
            line(&[(10.0, 8.5), (10.0, 12.5)]);
            plate(5.0, 3.5, 2.0, 5.0);
            plate(9.0, 3.5, 2.0, 5.0);
        }
        Icon::Chat => line(&[(4.0, 3.0), (12.0, 3.0), (13.8, 4.8), (13.8, 9.2), (12.0, 11.0), (7.6, 11.0), (4.6, 13.8), (4.6, 11.0), (4.0, 11.0), (2.2, 9.2), (2.2, 4.8), (4.0, 3.0)]),
        Icon::Power => {
            arc(8.0, 8.6, 5.0, -0.13, 0.63);
            line(&[(8.0, 2.4), (8.0, 8.0)]);
        }
        Icon::Arrow => {
            solid(&[(4.0, 2.0), (4.0, 12.6), (6.9, 9.8)]);
            solid(&[(4.0, 2.0), (6.9, 9.8), (11.6, 9.4)]);
            line(&[(7.0, 9.6), (9.0, 13.8)]);
        }
        Icon::Cut => {
            painter.circle_stroke(at(4.6, 12.0), 1.9 * k, pen);
            painter.circle_stroke(at(11.4, 12.0), 1.9 * k, pen);
            line(&[(5.6, 10.4), (11.4, 2.4)]);
            line(&[(10.4, 10.4), (4.6, 2.4)]);
        }
        Icon::Mute => {
            solid(&[(2.0, 6.0), (4.6, 6.0), (4.6, 10.0), (2.0, 10.0)]);
            solid(&[(4.4, 6.0), (8.2, 2.8), (8.2, 13.2), (4.4, 10.0)]);
            line(&[(10.4, 6.0), (14.2, 10.0)]);
            line(&[(14.2, 6.0), (10.4, 10.0)]);
        }
        Icon::Erase => {
            line(&[(6.0, 12.6), (2.6, 9.2), (8.8, 3.0), (13.4, 7.6), (8.4, 12.6), (6.0, 12.6)]);
            line(&[(5.4, 6.4), (10.0, 11.0)]);
            line(&[(8.4, 12.6), (14.0, 12.6)]);
        }
        Icon::Follow => {
            line(&[(4.0, 2.5), (4.0, 13.5)]);
            line(&[(6.5, 8.0), (13.5, 8.0)]);
            line(&[(10.6, 5.0), (13.5, 8.0), (10.6, 11.0)]);
        }
        Icon::Tall => {
            line(&[(8.0, 2.5), (8.0, 13.5)]);
            line(&[(5.4, 5.0), (8.0, 2.4), (10.6, 5.0)]);
            line(&[(5.4, 11.0), (8.0, 13.6), (10.6, 11.0)]);
        }
        Icon::Send => {
            line(&[(8.0, 13.5), (8.0, 3.0)]);
            line(&[(3.6, 7.2), (8.0, 2.8), (12.4, 7.2)]);
        }
        Icon::Close => {
            line(&[(4.0, 4.0), (12.0, 12.0)]);
            line(&[(12.0, 4.0), (4.0, 12.0)]);
        }
        Icon::Up => line(&[(4.0, 10.0), (8.0, 6.0), (12.0, 10.0)]),
        Icon::Down => line(&[(4.0, 6.0), (8.0, 10.0), (12.0, 6.0)]),
        Icon::Right => line(&[(6.0, 4.0), (10.0, 8.0), (6.0, 12.0)]),
        Icon::Wave => {
            for (x, h) in [(2.5, 1.5), (4.7, 4.0), (6.9, 6.0), (9.1, 3.0), (11.3, 4.8), (13.5, 1.8)] {
                line(&[(x, 8.0 - h), (x, 8.0 + h)]);
            }
        }
        Icon::Drum => {
            painter.add(Shape::ellipse_stroke(at(8.0, 5.0), vec2(5.8, 2.4) * k, pen));
            line(&[(2.2, 5.0), (2.2, 11.0), (4.2, 12.7), (8.0, 13.4), (11.8, 12.7), (13.8, 11.0), (13.8, 5.0)]);
        }
    }
}

/// How a button is when it is on.
#[derive(Clone, Copy)]
pub struct Tint {
    pub fill: Color32,
    pub ink: Color32,
}

pub const ON: Tint = Tint { fill: GLOW, ink: LIT };

/// A button with an icon, and with its name beside it if `wide`. Who reads the
/// screen aloud always has the name.
pub fn button(ui: &mut Ui, which: Icon, name: &str, wide: bool, on: Option<Tint>, enabled: bool) -> Response {
    let tall = 28.0;
    let words = wide.then(|| ui.painter().layout_no_wrap(name.into(), FontId::proportional(12.5), Color32::PLACEHOLDER));
    let long = words.as_ref().map_or(30.0, |w| w.size().x + 37.0);
    let (rect, r) = ui.allocate_exact_size(vec2(long, tall), if enabled { Sense::click() } else { Sense::hover() });
    r.widget_info(|| WidgetInfo::selected(Role::Button, enabled, on.is_some(), name));
    if !ui.is_rect_visible(rect) {
        return r;
    }
    let hot = enabled && (r.hovered() || r.has_focus());
    let fill = match on {
        Some(t) if hot => mix(t.fill, Color32::WHITE, 0.08),
        Some(t) => t.fill,
        None if hot => HOT,
        None => Color32::TRANSPARENT,
    };
    ui.painter().rect_filled(rect, 6.0, fill);
    let ink = match on {
        Some(t) => t.ink,
        _ if !enabled => Color32::from_gray(78),
        _ if hot => Color32::WHITE,
        _ => Color32::from_rgb(190, 191, 194),
    };
    let center = if wide { pos2(rect.left() + 17.0, rect.center().y) } else { rect.center() };
    icon(ui.painter(), Rect::from_center_size(center, Vec2::splat(16.0)), which, ink);
    if let Some(words) = words {
        ui.painter().galley(pos2(rect.left() + 29.0, rect.center().y - words.size().y / 2.0), words, ink);
    }
    r
}

/// A dark well with what is written in it, like the display of a machine.
pub fn well(ui: &Ui, rect: Rect) {
    ui.painter().rect(rect, 6.0, DEEP, Stroke::new(1.0, EDGE), StrokeKind::Inside);
}

/// A small title over a group of things.
pub fn caption(ui: &mut Ui, text: &str) -> Response {
    ui.label(RichText::new(text).font(strong(10.5)).color(FAINT))
}

/// A window over the rest, in the middle until it is moved.
pub fn window<'a>(ctx: &Context, title: &'a str, open: &'a mut bool) -> Window<'a> {
    Window::new(RichText::new(title).font(strong(14.0))).id(Id::unique(("window", title))).pivot(Align2::CENTER_CENTER).default_pos(ctx.content_rect().center()).open(open).collapsible(false).resizable(false)
}

/// What a window is for: only one in each.
pub fn primary(ui: &mut Ui, name: &str, enabled: bool) -> Response {
    let words = RichText::new(name).font(strong(13.0));
    if !enabled {
        return ui.add_enabled(false, Button::new(words).min_size(vec2(0.0, 32.0)));
    }
    ui.scope(|ui| {
        ui.spacing_mut().button_padding.x = 16.0;
        ui.add(Button::new(words.color(ink_on(LIT))).fill(LIT).min_size(vec2(0.0, 32.0)))
    }).inner
}

/// One of a few, side by side in a well. Returns if it changed.
pub fn segments<T: Copy + PartialEq>(ui: &mut Ui, chosen: &mut T, all: &[(&str, T)]) -> bool {
    let before = *chosen;
    Frame::new().fill(DEEP).corner_radius(7).inner_margin(2).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for (name, value) in all {
                ui.selectable_value(chosen, *value, *name);
            }
        });
    });
    *chosen != before
}

/// Words that explain, under what they explain.
pub fn hint(ui: &mut Ui, text: impl Into<String>) -> Response {
    ui.add(Label::new(RichText::new(text).size(11.5).color(DIM)).wrap())
}
