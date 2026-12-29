//! Over the knobs of a plugin: its window, and which of them are seen.

use crate::hue;
use super::{Action, Screen};
use crate::rack::PAGE;
use crate::widgets::text;
use eframe::egui::*;

pub fn show(s: &mut Screen) {
    let id = s.id;
    let spec = s.module.spec();
    let Some(plugin) = &s.module.plugin else { return };
    let missing = spec.title.ends_with("(missing)");
    let row = s.rect.with_max_y(s.rect.top() + 24.0);
    let button = |ui: &mut Ui, rect: Rect, label: &str, name: String, on: bool| {
        let r = ui.interact(rect, Id::unique(("plugin", id, &name)), Sense::click());
        r.widget_info(|| WidgetInfo::labeled(Role::Button, true, &name));
        ui.painter().rect_filled(rect, 3.0, if on { hue::lit() } else { hue::pit() });
        ui.painter().rect_stroke(rect, 3.0, Stroke::new(1.0, if r.hovered() { hue::lit() } else { hue::gray(80) }), StrokeKind::Inside);
        text(ui, rect.center(), Align2::CENTER_CENTER, label, 11.0, if on { hue::pit() } else { hue::ink() });
        r.clicked()
    };
    let mut x = row.left() + 4.0;
    let broken = !missing && prodigee_plugins::is_broken(id);
    if broken {
        if button(s.ui, Rect::from_min_size(pos2(x, row.top() + 2.0), vec2(96.0, 20.0)), "Start again", format!("{id} start again"), true) {
            s.actions.push(Action::Restart(id.into()));
        }
        x += 108.0;
    } else if !missing {
        let open = prodigee_plugins::is_open(id);
        if button(s.ui, Rect::from_min_size(pos2(x, row.top() + 2.0), vec2(96.0, 20.0)), if open { "Close window" } else { "Open window" }, format!("{id} window"), open) {
            s.actions.push(Action::Window(id.into()));
        }
        x += 108.0;
    }
    let what = module_kind(&s.module.kind);
    let by = if plugin.vendor.is_empty() { what.to_string() } else { format!("{}  ·  {what}", plugin.vendor) };
    let say = if missing { format!("{by}  ·  It is not in this computer. The sound goes through, and what it had is kept in the song") } else if broken { format!("{by}  ·  It is not running. The sound goes through, and what it had is kept in the song") } else { by };
    text(s.ui, pos2(x, row.center().y), Align2::LEFT_CENTER, say, 11.0, hue::dim());

    let pages = spec.params.len().div_ceil(PAGE);
    if pages > 1 {
        let page = s.page.min(pages - 1);
        let right = row.right() - 4.0;
        let at = |n: f32| Rect::from_min_size(pos2(right - n, row.top() + 2.0), vec2(24.0, 20.0));
        if button(s.ui, at(24.0), ">", format!("{id} next knobs"), false) {
            s.choose((page + 1) % pages);
        }
        if button(s.ui, at(130.0), "<", format!("{id} knobs before"), false) {
            s.choose((page + pages - 1) % pages);
        }
        text(s.ui, pos2(right - 65.0, row.center().y), Align2::CENTER_CENTER, format!("{} of {pages}", page + 1), 11.0, hue::ink());
    }
}

fn module_kind(kind: &str) -> &'static str {
    let format = kind.split(':').next().unwrap_or("");
    prodigee_plugins::Format::ALL.into_iter().find(|f| f.key() == format).map_or("Plugin", |f| f.title())
}
