use eframe::egui::{self, Color32, FontFamily, FontId, Stroke, TextStyle};

pub const INK: Color32 = Color32::from_rgb(33, 37, 41);
pub const MUTED: Color32 = Color32::from_rgb(104, 113, 122);
pub const ACCENT: Color32 = Color32::from_rgb(0, 102, 204);
pub const BORDER: Color32 = Color32::from_rgb(208, 213, 220);
pub const PAPER: Color32 = Color32::from_rgb(245, 246, 248);
pub const CANVAS: Color32 = Color32::from_rgb(233, 236, 240);
pub const GREEN: Color32 = Color32::from_rgb(46, 139, 87);

const PREFERENCE_KEY: &str = "benchup.theme.v1";
const PROJECT_TITLE_FONT: &str = "benchup.project-title.extra-bold";
const CJK_FALLBACK_FONT: &str = "benchup.cjk-fallback";

#[cfg(not(target_arch = "wasm32"))]
fn system_cjk_font() -> Option<std::sync::Arc<egui::FontData>> {
    use skrifa::MetadataProvider;
    static CACHED: std::sync::OnceLock<Option<std::sync::Arc<egui::FontData>>> =
        std::sync::OnceLock::new();
    CACHED
        .get_or_init(|| {
            #[cfg(target_os = "macos")]
            const CANDIDATES: &[&str] = &[
                "/System/Library/Fonts/Hiragino Sans GB.ttc",
                "/System/Library/Fonts/PingFang.ttc",
                "/System/Library/Fonts/STHeiti Medium.ttc",
                "/System/Library/Fonts/STHeiti Light.ttc",
                "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
                "/Library/Fonts/Arial Unicode.ttf",
            ];
            #[cfg(target_os = "windows")]
            const CANDIDATES: &[&str] = &[
                r"C:\Windows\Fonts\msyh.ttc",
                r"C:\Windows\Fonts\msyhbd.ttc",
                r"C:\Windows\Fonts\simhei.ttf",
                r"C:\Windows\Fonts\simsun.ttc",
                r"C:\Windows\Fonts\Deng.ttf",
            ];
            #[cfg(not(any(target_os = "macos", target_os = "windows")))]
            const CANDIDATES: &[&str] = &[
                "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
                "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
                "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc",
                "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
                "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc",
            ];
            for path in CANDIDATES {
                let Ok(bytes) = std::fs::read(path) else {
                    continue;
                };
                for index in 0..4u32 {
                    let Ok(font) = skrifa::FontRef::from_index(&bytes, index) else {
                        break;
                    };
                    let map = font.charmap();
                    if map.map('中').is_some() && map.map('简').is_some() {
                        let mut data = egui::FontData::from_owned(bytes);
                        data.index = index;
                        return Some(std::sync::Arc::new(data));
                    }
                }
            }
            None
        })
        .clone()
}

pub fn project_title_font() -> FontFamily {
    FontFamily::Name(PROJECT_TITLE_FONT.into())
}

// UI colors are independent of the colors used for model geometry and inference.
#[derive(Clone, Copy)]
pub struct Palette {
    pub ink: Color32,
    pub accent: Color32,
    pub muted: Color32,
    pub border: Color32,
    pub paper: Color32,
    pub canvas: Color32,
    pub surface: Color32,
    pub green: Color32,
    pub hovered: Color32,
    pub selected: Color32,
}

impl Palette {
    pub fn for_ui(ui: &egui::Ui) -> Self {
        Self::new(ui.visuals().dark_mode)
    }

    pub fn for_painter(p: &egui::Painter) -> Self {
        Self::new(p.ctx().global_style().visuals.dark_mode)
    }

    fn new(dark: bool) -> Self {
        if dark {
            Self {
                ink: Color32::from_rgb(232, 236, 242),
                accent: Color32::from_rgb(82, 162, 245),
                muted: Color32::from_rgb(154, 164, 176),
                border: Color32::from_rgb(60, 68, 78),
                paper: Color32::from_rgb(32, 36, 42),
                canvas: Color32::from_rgb(40, 45, 52),
                surface: Color32::from_rgb(26, 30, 35),
                green: Color32::from_rgb(108, 196, 140),
                hovered: Color32::from_rgb(48, 60, 74),
                selected: Color32::from_rgb(34, 66, 102),
            }
        } else {
            Self {
                ink: INK,
                accent: ACCENT,
                muted: MUTED,
                border: BORDER,
                paper: PAPER,
                canvas: CANVAS,
                surface: Color32::WHITE,
                green: GREEN,
                hovered: Color32::from_rgb(220, 232, 246),
                selected: Color32::from_rgb(206, 227, 248),
            }
        }
    }
}

/// Grid lines stay visible against each theme's environment without competing
/// with model edges.
#[derive(Clone, Copy)]
pub struct GridPalette {
    pub major: Color32,
    pub minor: Color32,
}

impl GridPalette {
    pub fn for_ui(ui: &egui::Ui) -> Self {
        if ui.visuals().dark_mode {
            Self {
                major: Color32::from_rgb(76, 84, 96),
                minor: Color32::from_rgb(54, 61, 70),
            }
        } else {
            Self {
                major: Color32::from_rgb(168, 175, 184),
                minor: Color32::from_rgb(198, 204, 212),
            }
        }
    }
}

/// Theme defaults for model faces and their style previews. User paint and tag
/// colors stay independent of the theme.
#[derive(Clone, Copy)]
pub struct FacePalette {
    pub front: Color32,
    pub side: Color32,
    pub shaded_side: Color32,
    pub back: Color32,
    pub inactive: Color32,
    pub selected: Color32,
    pub hovered: Color32,
    pub paste: Color32,
    pub section: Color32,
    pub materials: [Color32; 3],
}

impl FacePalette {
    pub fn for_ui(ui: &egui::Ui) -> Self {
        Self::new(ui.visuals().dark_mode)
    }

    fn new(dark: bool) -> Self {
        if dark {
            Self {
                front: Color32::from_rgb(122, 130, 140),
                side: Color32::from_rgb(94, 102, 112),
                shaded_side: Color32::from_rgb(76, 84, 94),
                back: Color32::from_rgb(74, 96, 120),
                inactive: Color32::from_rgb(52, 58, 66),
                selected: Color32::from_rgb(58, 104, 156),
                hovered: Color32::from_rgb(66, 108, 146),
                paste: Color32::from_rgb(74, 114, 148),
                section: Color32::from_rgb(90, 120, 152),
                materials: [
                    Color32::from_rgb(162, 124, 68),
                    Color32::from_rgb(129, 71, 54),
                    Color32::from_rgb(63, 105, 91),
                ],
            }
        } else {
            Self {
                front: Color32::from_rgb(252, 252, 252),
                side: Color32::from_rgb(226, 229, 233),
                shaded_side: Color32::from_rgb(194, 200, 208),
                back: Color32::from_rgb(156, 174, 192),
                inactive: Color32::from_rgb(234, 236, 239),
                selected: Color32::from_rgb(176, 210, 245),
                hovered: Color32::from_rgb(200, 226, 248),
                paste: Color32::from_rgb(198, 224, 244),
                section: Color32::from_rgb(112, 146, 184),
                materials: [
                    Color32::from_rgb(233, 192, 128),
                    Color32::from_rgb(191, 108, 83),
                    Color32::from_rgb(106, 153, 139),
                ],
            }
        }
    }
}

pub fn apply(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        PROJECT_TITLE_FONT.into(),
        egui::FontData::from_static(include_bytes!(
            "../../../assets/fonts/NotoSansDisplay-ExtraBold.ttf"
        ))
        .into(),
    );
    {
        let bundled = || std::sync::Arc::new(egui::FontData::from_static(include_bytes!("../../../assets/fonts/NotoSansCJKsc-UI.otf")));
        #[cfg(target_arch = "wasm32")]
        let cjk = bundled();
        #[cfg(not(target_arch = "wasm32"))]
        let cjk = system_cjk_font().unwrap_or_else(bundled);
        fonts.font_data.insert(CJK_FALLBACK_FONT.into(), cjk);
        for family in [FontFamily::Proportional, FontFamily::Monospace] {
            fonts
                .families
                .entry(family)
                .or_default()
                .push(CJK_FALLBACK_FONT.into());
        }
    }
    let mut title_fonts = fonts.families[&FontFamily::Proportional].clone();
    title_fonts.insert(0, PROJECT_TITLE_FONT.into());
    fonts.families.insert(project_title_font(), title_fonts);
    ctx.set_fonts(fonts);
    ctx.set_style_of(egui::Theme::Light, style(false));
    ctx.set_style_of(egui::Theme::Dark, style(true));
    ctx.options_mut(|options| options.fallback_theme = egui::Theme::Light);
    ctx.set_theme(egui::ThemePreference::System);
}

pub fn restore_preference(ctx: &egui::Context, storage: Option<&dyn eframe::Storage>) {
    let saved = storage.and_then(|storage| crate::identity::preference_string(storage, PREFERENCE_KEY));
    let preference = match saved.as_deref() {
        Some("light") => egui::ThemePreference::Light,
        Some("dark") => egui::ThemePreference::Dark,
        _ => egui::ThemePreference::System,
    };
    ctx.set_theme(preference);
}

pub fn save_preference(ctx: &egui::Context, storage: &mut dyn eframe::Storage) {
    let preference = ctx.options(|options| options.theme_preference);
    storage.set_string(PREFERENCE_KEY, preference.name().to_owned());
    storage.flush();
}

fn style(dark: bool) -> egui::Style {
    let colors = Palette::new(dark);
    let mut style = egui::Style::default();
    style.interaction.tooltip_delay = 1.0;
    // Each newly hovered tool should wait, even after another tooltip was shown.
    style.interaction.tooltip_grace_time = 0.0;
    let mut visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    visuals.override_text_color = Some(colors.ink);
    visuals.panel_fill = colors.paper;
    visuals.window_fill = colors.paper;
    visuals.faint_bg_color = colors.canvas;
    visuals.extreme_bg_color = colors.surface;
    visuals.selection.bg_fill = colors.selected;
    visuals.selection.stroke = Stroke::new(1., colors.accent);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1., colors.border);
    visuals.widgets.inactive.bg_fill = colors.canvas;
    visuals.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1., colors.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1., colors.ink);
    visuals.widgets.hovered.bg_fill = colors.hovered;
    visuals.widgets.hovered.weak_bg_fill = colors.hovered;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1., colors.muted);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1., colors.ink);
    visuals.widgets.active.bg_fill = colors.selected;
    visuals.widgets.active.weak_bg_fill = colors.selected;
    visuals.widgets.active.bg_stroke = Stroke::new(1., colors.accent);
    visuals.widgets.active.fg_stroke = Stroke::new(1., colors.ink);
    style.visuals = visuals;
    style.spacing.item_spacing = egui::vec2(8., 8.);
    style.spacing.button_padding = egui::vec2(10., 7.);
    style.spacing.interact_size = egui::vec2(32., 30.);
    style
        .text_styles
        .insert(TextStyle::Body, FontId::new(13., FontFamily::Proportional));
    style.text_styles.insert(
        TextStyle::Button,
        FontId::new(13., FontFamily::Proportional),
    );
    style
        .text_styles
        .insert(TextStyle::Small, FontId::new(11., FontFamily::Proportional));
    style.text_styles.insert(
        TextStyle::Heading,
        FontId::new(20., FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Monospace,
        FontId::new(12., FontFamily::Monospace),
    );
    style
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod cjk_font_tests {
    use super::*;
    use crate::test_ui::ContextExt as _;

    #[test]
    fn system_cjk_font_loads_and_shapes_chinese_glyphs() {
        assert!(
            system_cjk_font().is_some(),
            "Expected a valid system CJK fallback font on desktop"
        );
        let ctx = egui::Context::default();
        apply(&ctx);
        let mut shaped_ok = false;
        let _ = ctx.run_test_ui(egui::RawInput::default(), |ui| {
            let text = "推拉偏移球体圆柱体棱台棱柱曲面";
            let galley = ui.painter().layout_no_wrap(
                text.to_owned(),
                FontId::proportional(14.),
                Color32::BLACK,
            );
            shaped_ok = galley.rect.width() > 120.
                && galley
                    .rows
                    .first()
                    .is_some_and(|r| r.glyphs.len() == text.chars().count() && r.glyphs.iter().all(|g| g.size().x > 6.));
        });
        assert!(shaped_ok, "Chinese text must lay out cleanly with non-tofu glyphs");
    }
}
