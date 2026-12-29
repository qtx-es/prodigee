//! The themes: every color of the window comes from here, and with them how things
//! are made, solid or of light. What draws asks for a color by what it is for.
//! Those of the person are text files in the folder `themes` of the configuration.

use eframe::egui::Color32;
use crate::dress::Dress;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// How things are made.
#[derive(Clone, Copy, PartialEq, Debug, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Form {
    /// Cases with their ears, caps that are seen from above.
    Solid,
    /// Panes of dark glass, thin lines, and light only where something is.
    Light,
    /// Wood, metal and bakelite, and each module with its own dress.
    Machine,
}

macro_rules! colors {
    ($($(#[$about:meta])* $name:ident: $solid:expr, $light:expr, $machine:expr;)*) => {
        #[derive(Clone, PartialEq, Debug)]
        struct Colors { $($name: Color32,)* }

        $($(#[$about])* pub fn $name() -> Color32 { NOW.get().colors.$name })*

        impl Colors {
            const SOLID: Colors = Colors { $($name: hex($solid),)* };
            const LIGHT: Colors = Colors { $($name: hex($light),)* };
            const MACHINE: Colors = Colors { $($name: hex($machine),)* };

            fn each(&self) -> Vec<(&'static str, Color32)> {
                vec![$((stringify!($name), self.$name),)*]
            }

            fn put(&mut self, name: &str, color: Color32) -> bool {
                match name {
                    $(stringify!($name) => self.$name = color,)*
                    _ => return false,
                }
                true
            }
        }
    };
}

pub const fn hex(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

// what it is, in Default, in Aphelion and in Walnut
colors! {
    /// The back of everything.
    deep: 0x0F1012, 0x04060A, 0x0F0C0A;
    /// Behind the controls and the screens.
    pit: 0x131417, 0x070A10, 0x15110E;
    panel: 0x1A1B1E, 0x090C12, 0x1D1814;
    /// Menus and windows.
    window: 0x202125, 0x0E121A, 0x27211B;
    raised: 0x282A2E, 0x151A25, 0x342C24;
    hot: 0x383A40, 0x212938, 0x473C31;
    edge: 0x323439, 0x1D2431, 0x3D342A;
    /// The box of a module.
    case: 0x1E1F22, 0x0C1017, 0x282420;
    faint: 0x707278, 0x77839B, 0x928573;
    dim: 0xA2A4AA, 0xA4AFC4, 0xBBAE9A;
    ink: 0xECECE9, 0xE6ECF8, 0xF3E9D6;
    /// The ink of what is under the pointer.
    bright: 0xFFFFFF, 0xFFFFFF, 0xFFF8EA;
    /// What is on.
    lit: 0xFFB02E, 0xBBCBFF, 0xFFB757;
    /// What is on and is big, as a step or a bar.
    full: 0xFFB02E, 0x7C93F2, 0xE9A040;
    /// The light around what is on; only the form of light has it.
    halo: 0xFFB02E, 0x5478FF, 0xFF8A2A;
    /// Behind what is chosen.
    glow: 0x4C391A, 0x182249, 0x4E3110;
    /// The cap of a knob, when it has no reason to be of another color.
    cap: 0x3A3C41, 0x10151F, 0x1D1916;
    red: 0xF04E40, 0xFF6478, 0xF4654F;
    green: 0x60CE78, 0x72E8C0, 0x93C878;
    /// The three parts of a meter.
    fine: 0x54C46C, 0x6E90FF, 0xA9C46C;
    warm: 0xFFB02E, 0xDCE6FF, 0xFFB757;
    loud: 0xF44E3E, 0xFF6478, 0xF0604A;
    /// The lines of a screen, and what sounds behind them.
    grid: 0x282A2E, 0x151B27, 0x2C251F;
    sound: 0x2E465A, 0x22306A, 0x57462F;
}

#[derive(Clone, PartialEq, Debug)]
pub struct Theme {
    pub name: String,
    pub about: String,
    pub form: Form,
    colors: Colors,
    /// The colors that are written where they are drawn stay as they are.
    still: bool,
    /// What the module that is being drawn wears.
    dress: Option<&'static Dress>,
}

impl Theme {
    /// What it looks like in a small place: its back, its ink and its light.
    pub fn sample(&self) -> [Color32; 4] {
        [self.colors.case, self.colors.dim, self.colors.lit, self.colors.halo]
    }

    /// All of it as a file, to make another one from it.
    pub fn written(&self, name: &str) -> String {
        let colors: serde_json::Map<String, serde_json::Value> = self.colors.each().into_iter().map(|(name, c)| (name.into(), format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b()).into())).collect();
        let form = match self.form { Form::Solid => "solid", Form::Light => "light", Form::Machine => "machine" };
        serde_json::to_string_pretty(&serde_json::json!({ "name": name, "about": format!("Made from {}", self.name), "form": form, "colors": colors })).unwrap_or_default()
    }
}

pub const DEFAULT: &str = "Default";

static SOLID: Theme = Theme { name: String::new(), about: String::new(), form: Form::Solid, colors: Colors::SOLID, still: true, dress: None };

thread_local! {
    // the window is drawn by only one thread
    static NOW: Cell<&'static Theme> = const { Cell::new(&SOLID) };
}

pub fn light() -> bool {
    NOW.get().form == Form::Light
}

pub fn machine() -> bool {
    NOW.get().form == Form::Machine
}

/// What the module that is being drawn wears.
pub fn dress() -> Option<&'static Dress> {
    NOW.get().dress
}

/// While it is kept, what is drawn belongs to a module; then all is as before.
pub struct Worn(&'static Theme);

impl Drop for Worn {
    fn drop(&mut self) {
        NOW.set(self.0);
    }
}

/// In a theme of machines, the lights of a module are those of its lamp.
pub fn put_on(kind: &str) -> Option<Worn> {
    thread_local! {
        static MADE: RefCell<HashMap<(usize, usize), &'static Theme>> = RefCell::default();
    }
    let now = NOW.get();
    if now.form != Form::Machine {
        return None;
    }
    let dress = crate::dress::of(kind);
    let key = (std::ptr::from_ref(now) as usize, std::ptr::from_ref(dress) as usize);
    let own = MADE.with(|m| *m.borrow_mut().entry(key).or_insert_with(|| {
        let lamp = dress.lamp;
        let dark = |k: f32| Color32::BLACK.lerp_to_gamma(lamp, k);
        let colors = Colors { lit: lamp, full: dark(0.88), halo: lamp, glow: dark(0.3), sound: dark(0.36), warm: lamp, ..now.colors.clone() };
        Box::leak(Box::new(Theme { colors, dress: Some(dress), ..now.clone() }))
    }));
    NOW.set(own);
    Some(Worn(now))
}

/// From now on, everything is drawn with this one.
pub fn wear(theme: &'static Theme) {
    NOW.set(theme);
}

/// Those of the program, and then those of the person.
pub fn all(folder: Option<&Path>) -> (Vec<&'static Theme>, Vec<String>) {
    let own = |name: &str, about: &str, theme: Theme| Theme { name: name.into(), about: about.into(), ..theme };
    let mut themes = vec![
        own(DEFAULT, "Dark metal and amber", SOLID.clone()),
        own("Aphelion", "Far from the sun: dark glass, thin lines, and light only where something is", Theme { form: Form::Light, colors: Colors::LIGHT, still: false, ..SOLID.clone() }),
        own("Walnut", "Machines of wood, metal and bakelite: each module has its own dress, its lamp and its sign", Theme { form: Form::Machine, colors: Colors::MACHINE, still: false, ..SOLID.clone() }),
    ];
    let mut wrong = Vec::new();
    let mut files: Vec<PathBuf> = folder.and_then(|f| std::fs::read_dir(f).ok()).into_iter().flatten().flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "json")).collect();
    files.sort();
    for file in files {
        let name = file.file_stem().map_or(String::new(), |n| n.to_string_lossy().into_owned());
        match std::fs::read_to_string(&file).map_err(|e| e.to_string()).and_then(|text| read(&name, &text, &themes)) {
            Ok(theme) if themes.iter().any(|t| t.name == theme.name) => wrong.push(format!("{name}: there is already one that is called {}", theme.name)),
            Ok(theme) => themes.push(theme),
            Err(e) => wrong.push(format!("{name}: {e}")),
        }
    }
    // there are few, and what is drawn keeps them until the end
    (themes.into_iter().map(|t| &*Box::leak(Box::new(t))).collect(), wrong)
}

/// The file of a theme: what it does not say is as in the one that it is like.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Written {
    name: Option<String>,
    #[serde(default)]
    about: String,
    like: Option<String>,
    form: Option<Form>,
    #[serde(default)]
    colors: std::collections::BTreeMap<String, String>,
}

fn read(file: &str, text: &str, others: &[Theme]) -> Result<Theme, String> {
    let w: Written = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let like = w.like.as_deref().unwrap_or(DEFAULT);
    let mut theme = others.iter().find(|t| t.name.eq_ignore_ascii_case(like)).ok_or(format!("there is no theme {like}"))?.clone();
    theme.name = w.name.filter(|n| !n.trim().is_empty()).unwrap_or(file.into());
    theme.about = w.about;
    theme.form = w.form.unwrap_or(theme.form);
    theme.still = false;
    for (name, color) in w.colors {
        let digits = color.strip_prefix('#').filter(|d| d.len() == 6 && d.is_ascii());
        let value = digits.and_then(|d| u32::from_str_radix(d, 16).ok()).ok_or(format!("{name} is not a color as #a1b2c3: {color}"))?;
        if !theme.colors.put(&name, hex(value)) {
            return Err(format!("there is no color {name}"));
        }
    }
    Ok(theme)
}

/// A gray of Default, as it is in this theme: between its back and its ink.
pub fn gray(n: u8) -> Color32 {
    let theme = NOW.get();
    if theme.still {
        return Color32::from_gray(n);
    }
    // by the middle, that has the tint of the theme; the dark ones of light are darker
    let c = &theme.colors;
    let at = (n as f32 / 255.0).powf(if theme.form == Form::Light { 1.2 } else { 1.0 });
    if at < 0.45 { c.deep.lerp_to_gamma(c.faint, at / 0.45) } else { c.faint.lerp_to_gamma(c.ink, (at - 0.45) / 0.55) }
}

/// A color of Default, as it is in this theme.
pub fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    let theme = NOW.get();
    let (most, least) = (r.max(g).max(b), r.min(g).min(b));
    if theme.still {
        Color32::from_rgb(r, g, b)
    } else if most - least <= 12 {
        gray(((r as u16 + g as u16 + b as u16) / 3) as u8)
    } else if theme.form == Form::Light {
        // the same family, a little colder; the blues, those of its light
        let to = if b == most { theme.colors.halo.lerp_to_gamma(theme.colors.lit, 0.5) } else { theme.colors.lit };
        Color32::from_rgb(r, g, b).lerp_to_gamma(to, if b == most { 0.36 } else { 0.22 })
    } else {
        Color32::from_rgb(r, g, b)
    }
}

/// Over the part of a strip that is off.
pub fn shadow() -> Color32 {
    let c = if light() { case() } else { rgb(35, 36, 40) };
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 150)
}

/// The color of a thing: of a module, of a track. As a light, all are as bright.
pub fn own(r: u8, g: u8, b: u8) -> Color32 {
    if machine() {
        // paint of those years: warm, and none too vivid
        return Color32::from_rgb(r, g, b).lerp_to_gamma(hex(0xB08050), 0.16);
    }
    if !light() {
        return Color32::from_rgb(r, g, b);
    }
    let (most, least) = (r.max(g).max(b) as f32, r.min(g).min(b) as f32);
    let vivid = if most > 0.0 { (most - least) / most } else { 0.0 };
    let wanted = if vivid < 0.15 { vivid } else { (0.7 * vivid).clamp(0.22, 0.42) };
    // each one keeps its place between the least and the most
    let part = |x: u8| {
        let at = if most > least { (most - x as f32) / (most - least) } else { 0.0 };
        (232.0 * (1.0 - wanted * at)) as u8
    };
    Color32::from_rgb(part(r), part(g), part(b))
}

/// A light over what is behind.
pub fn veil(alpha: u8) -> Color32 {
    let c = bright();
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha)
}

/// How far a color is from another one, from 0 to 441.
pub fn apart(a: Color32, b: Color32) -> f32 {
    let part = |a: u8, b: u8| (a as f32 - b as f32).powi(2);
    (part(a.r(), b.r()) + part(a.g(), b.g()) + part(a.b(), b.b())).sqrt()
}

#[cfg(test)]
pub use tests::contrast;

#[cfg(test)]
mod tests {
    use super::*;

    fn light_of(c: Color32) -> f32 {
        let part = |x: u8| { let x = x as f32 / 255.0; if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) } };
        0.2126 * part(c.r()) + 0.7152 * part(c.g()) + 0.0722 * part(c.b())
    }

    /// As the guides of accessibility measure it.
    pub fn contrast(a: Color32, b: Color32) -> f32 {
        let (a, b) = (light_of(a), light_of(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn everything_can_be_read() {
        for theme in all(None).0 {
            let c = &theme.colors;
            for (back, name) in [(c.pit, "pit"), (c.panel, "panel"), (c.case, "case"), (c.window, "window")] {
                for (ink, least) in [(c.ink, 7.0), (c.dim, 5.5), (c.faint, 3.2), (c.lit, 7.0), (c.red, 4.0)] {
                    assert!(contrast(ink, back) >= least, "{} over {name}: {}", theme.name, contrast(ink, back));
                }
            }
            assert!(contrast(c.lit, c.glow) >= 4.5, "{}: what is chosen", theme.name);
        }
    }

    #[test]
    fn a_theme_is_written_in_a_file() {
        let folder = std::env::temp_dir().join(format!("prodigee-themes-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        for (file, text) in [
            ("rose", r##"{"like": "aphelion", "colors": {"lit": "#FFC0D0"}}"##),
            ("wrong", r##"{"colors": {"lit": "pink"}}"##),
            ("twice", r##"{"name": "Default"}"##),
            ("unknown", r##"{"colors": {"lamp": "#FFC0D0"}}"##),
        ] {
            std::fs::write(folder.join(file).with_extension("json"), text).unwrap();
        }
        let (themes, wrong) = all(Some(&folder));
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(themes.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["Default", "Aphelion", "Walnut", "rose"]);
        assert_eq!((themes[3].form, themes[3].colors.lit, themes[3].colors.ink), (Form::Light, hex(0xFFC0D0), themes[1].colors.ink));
        assert_eq!(wrong.len(), 3, "{wrong:?}");
    }

    #[test]
    fn what_is_written_is_read() {
        let themes = all(None).0;
        for theme in &themes {
            let copy = read("file", &theme.written("Mine"), &[themes[0].clone()]).unwrap();
            assert_eq!((copy.name.as_str(), copy.form, &copy.colors), ("Mine", theme.form, &theme.colors));
        }
    }

    #[test]
    fn default_is_as_it_was() {
        wear(&SOLID);
        assert_eq!((rgb(1, 90, 30), gray(77), own(9, 8, 200), veil(30)), (Color32::from_rgb(1, 90, 30), Color32::from_gray(77), Color32::from_rgb(9, 8, 200), Color32::from_white_alpha(30)));
    }
}
