use app_config::ThemeName;
use egui::{Color32, Context, CornerRadius, Stroke, vec2};

// Legacy Studio-mode constants preserved for layout.rs / settings.rs
pub const MINT: Color32 = Color32::from_rgb(95, 228, 204);
pub const INK: Color32 = Color32::from_rgb(9, 17, 28);
pub const TEXT: Color32 = Color32::from_rgb(222, 233, 247);
pub const MUTED: Color32 = Color32::from_rgb(145, 165, 190);
pub const EDGE: Color32 = Color32::from_rgb(39, 56, 76);
pub const WARN: Color32 = Color32::from_rgb(255, 187, 111);
pub const PANEL: Color32 = Color32::from_rgb(15, 26, 41);

#[derive(Clone, Copy, Debug)]
pub struct ThemePalette {
    pub meter_bg: Color32,
    pub drawer_bg: Color32,
    pub card_bg: Color32,
    pub toolbar_bg: Color32,
    pub control_bg: Color32,
    pub control_hover: Color32,
    pub border: Color32,
    pub accent: Color32,
    pub accent_text: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub live: Color32,
    pub warn: Color32,
    pub clip: Color32,
}

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb(
        ((hex >> 16) & 0xff) as u8,
        ((hex >> 8) & 0xff) as u8,
        (hex & 0xff) as u8,
    )
}

fn rgba(hex: u32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(
        ((hex >> 16) & 0xff) as u8,
        ((hex >> 8) & 0xff) as u8,
        (hex & 0xff) as u8,
        a,
    )
}

pub fn palette(theme: ThemeName) -> ThemePalette {
    let base = ThemePalette {
        meter_bg: rgb(0x000000),
        drawer_bg: rgb(0x181c23),
        card_bg: rgb(0x1f242e),
        toolbar_bg: rgba(0x1e222b, 236),
        control_bg: rgb(0x2a303c),
        control_hover: rgb(0x363e4e),
        border: rgb(0x2c3340),
        accent: rgb(0xa8bbd9),
        accent_text: rgb(0x0f131a),
        text: rgb(0xe2e7f0),
        muted: rgb(0x7c8799),
        live: rgb(0x63e2b7),
        warn: rgb(0xffb86c),
        clip: rgb(0xff4d6a),
    };
    match theme {
        ThemeName::Direct => base,
        ThemeName::Ak => ThemePalette {
            meter_bg: rgb(0x050507),
            drawer_bg: rgb(0x171418),
            card_bg: rgb(0x201c22),
            toolbar_bg: rgba(0x201b22, 236),
            control_bg: rgb(0x2e2831),
            control_hover: rgb(0x3e3542),
            border: rgb(0x3a2f3d),
            accent: rgb(0xf25f5c),
            accent_text: rgb(0x110c0d),
            ..base
        },
        ThemeName::CloudNone => ThemePalette {
            meter_bg: rgb(0x04070e),
            drawer_bg: rgb(0x131926),
            card_bg: rgb(0x1a2233),
            toolbar_bg: rgba(0x192132, 236),
            control_bg: rgb(0x253047),
            control_hover: rgb(0x31405e),
            border: rgb(0x2d3b57),
            accent: rgb(0x7cc6fe),
            accent_text: rgb(0x08111c),
            ..base
        },
        ThemeName::CoolEdit => ThemePalette {
            meter_bg: rgb(0x020c06),
            drawer_bg: rgb(0x101c15),
            card_bg: rgb(0x16261d),
            toolbar_bg: rgba(0x14241b, 236),
            control_bg: rgb(0x20372a),
            control_hover: rgb(0x2b4938),
            border: rgb(0x274333),
            accent: rgb(0x3df58b),
            accent_text: rgb(0x041209),
            ..base
        },
        ThemeName::Corporate => ThemePalette {
            meter_bg: rgb(0x0a0d12),
            drawer_bg: rgb(0x1d2128),
            card_bg: rgb(0x252a33),
            toolbar_bg: rgba(0x242933, 238),
            control_bg: rgb(0x323945),
            control_hover: rgb(0x3f4756),
            border: rgb(0x39414f),
            accent: rgb(0x9fb3cc),
            accent_text: rgb(0x12161d),
            ..base
        },
        ThemeName::Dsg => ThemePalette {
            meter_bg: rgb(0x050705),
            drawer_bg: rgb(0x151914),
            card_bg: rgb(0x1d231b),
            toolbar_bg: rgba(0x1c211a, 236),
            control_bg: rgb(0x2a3327),
            control_hover: rgb(0x374333),
            border: rgb(0x323d2e),
            accent: rgb(0xd9f99d),
            accent_text: rgb(0x0e1408),
            ..base
        },
        ThemeName::Foam => ThemePalette {
            meter_bg: rgb(0x050c0c),
            drawer_bg: rgb(0x121d1e),
            card_bg: rgb(0x192729),
            toolbar_bg: rgba(0x182628, 236),
            control_bg: rgb(0x24383a),
            control_hover: rgb(0x2f494c),
            border: rgb(0x2b4245),
            accent: rgb(0x7ae5d3),
            accent_text: rgb(0x071514),
            ..base
        },
        ThemeName::GrowCold => ThemePalette {
            meter_bg: rgb(0x03070f),
            drawer_bg: rgb(0x111722),
            card_bg: rgb(0x17202e),
            toolbar_bg: rgba(0x161f2d, 236),
            control_bg: rgb(0x222f44),
            control_hover: rgb(0x2d3f5b),
            border: rgb(0x293952),
            accent: rgb(0x8ab4f8),
            accent_text: rgb(0x09111f),
            ..base
        },
        ThemeName::Gunk => ThemePalette {
            meter_bg: rgb(0x070a04),
            drawer_bg: rgb(0x181c12),
            card_bg: rgb(0x212719),
            toolbar_bg: rgba(0x1f2518, 236),
            control_bg: rgb(0x303824),
            control_hover: rgb(0x3f4a30),
            border: rgb(0x38422b),
            accent: rgb(0xb5d94b),
            accent_text: rgb(0x101406),
            ..base
        },
        ThemeName::LightShard => ThemePalette {
            meter_bg: rgb(0x0c1118),
            drawer_bg: rgb(0x1f2733),
            card_bg: rgb(0x273140),
            toolbar_bg: rgba(0x252f3e, 238),
            control_bg: rgb(0x344154),
            control_hover: rgb(0x415269),
            border: rgb(0x3c4b61),
            accent: rgb(0x38bdf8),
            accent_text: rgb(0x07131c),
            ..base
        },
        ThemeName::Lockshawty => ThemePalette {
            meter_bg: rgb(0x09040a),
            drawer_bg: rgb(0x1d1421),
            card_bg: rgb(0x261b2b),
            toolbar_bg: rgba(0x251a2a, 236),
            control_bg: rgb(0x37273e),
            control_hover: rgb(0x493352),
            border: rgb(0x412e49),
            accent: rgb(0xf472b6),
            accent_text: rgb(0x1a0812),
            ..base
        },
        ThemeName::LowContrast => ThemePalette {
            meter_bg: rgb(0x0d0f12),
            drawer_bg: rgb(0x1c1e22),
            card_bg: rgb(0x23262b),
            toolbar_bg: rgba(0x22252a, 236),
            control_bg: rgb(0x2e3239),
            control_hover: rgb(0x393e47),
            border: rgb(0x333840),
            accent: rgb(0x9ca3af),
            accent_text: rgb(0x121417),
            text: rgb(0xc4cad4),
            muted: rgb(0x737a86),
            ..base
        },
        ThemeName::MidnightKids => ThemePalette {
            meter_bg: rgb(0x06040f),
            drawer_bg: rgb(0x141026),
            card_bg: rgb(0x1c1733),
            toolbar_bg: rgba(0x1a1530, 236),
            control_bg: rgb(0x2a224a),
            control_hover: rgb(0x382e61),
            border: rgb(0x332959),
            accent: rgb(0xc084fc),
            accent_text: rgb(0x120a1f),
            ..base
        },
        ThemeName::Ocular => ThemePalette {
            meter_bg: rgb(0x040908),
            drawer_bg: rgb(0x121c1a),
            card_bg: rgb(0x182623),
            toolbar_bg: rgba(0x172421, 236),
            control_bg: rgb(0x233834),
            control_hover: rgb(0x2e4a44),
            border: rgb(0x29423d),
            accent: rgb(0x34d399),
            accent_text: rgb(0x05140e),
            ..base
        },
        ThemeName::RedSky => ThemePalette {
            meter_bg: rgb(0x0b0507),
            drawer_bg: rgb(0x211419),
            card_bg: rgb(0x2b1b21),
            toolbar_bg: rgba(0x291920, 236),
            control_bg: rgb(0x3e2730),
            control_hover: rgb(0x52343f),
            border: rgb(0x472d37),
            accent: rgb(0xfb7185),
            accent_text: rgb(0x1c070b),
            ..base
        },
        ThemeName::Redza => ThemePalette {
            meter_bg: rgb(0x080304),
            drawer_bg: rgb(0x1c1012),
            card_bg: rgb(0x261618),
            toolbar_bg: rgba(0x241416, 236),
            control_bg: rgb(0x382023),
            control_hover: rgb(0x4c2b2f),
            border: rgb(0x422529),
            accent: rgb(0xef4444),
            accent_text: rgb(0x170606),
            ..base
        },
        ThemeName::ShadesOfPurple => ThemePalette {
            meter_bg: rgb(0x0d081d),
            drawer_bg: rgb(0x1e163b),
            card_bg: rgb(0x271e4c),
            toolbar_bg: rgba(0x251c48, 238),
            control_bg: rgb(0x372b69),
            control_hover: rgb(0x473885),
            border: rgb(0x41327a),
            accent: rgb(0xb362ff),
            accent_text: rgb(0x11081f),
            ..base
        },
        ThemeName::Solar => ThemePalette {
            meter_bg: rgb(0x0b0803),
            drawer_bg: rgb(0x1f1910),
            card_bg: rgb(0x292115),
            toolbar_bg: rgba(0x271f14, 236),
            control_bg: rgb(0x3c301e),
            control_hover: rgb(0x4f3f28),
            border: rgb(0x463823),
            accent: rgb(0xfbbf24),
            accent_text: rgb(0x1a1203),
            ..base
        },
        ThemeName::SoundForge => ThemePalette {
            meter_bg: rgb(0x04070d),
            drawer_bg: rgb(0x141a24),
            card_bg: rgb(0x1b2330),
            toolbar_bg: rgba(0x1a222f, 236),
            control_bg: rgb(0x273346),
            control_hover: rgb(0x33435c),
            border: rgb(0x2e3c52),
            accent: rgb(0x60a5fa),
            accent_text: rgb(0x08111e),
            ..base
        },
        ThemeName::Untwinxer => ThemePalette {
            meter_bg: rgb(0x07040c),
            drawer_bg: rgb(0x191224),
            card_bg: rgb(0x221930),
            toolbar_bg: rgba(0x20172e, 236),
            control_bg: rgb(0x322547),
            control_hover: rgb(0x42315e),
            border: rgb(0x3a2b52),
            accent: rgb(0xe879f9),
            accent_text: rgb(0x16081a),
            ..base
        },
    }
}

pub fn apply_theme(ctx: &Context) {
    // epaint 0.38.1 has no fonts by default. Install the two font faces
    // explicitly so no OS font service or runtime download is needed.
    use egui::{FontData, FontDefinitions, FontFamily};
    let mut fonts = FontDefinitions::empty();
    for (name, bytes) in [
        ("Ubuntu", epaint_default_fonts::UBUNTU_LIGHT),
        ("Hack", epaint_default_fonts::HACK_REGULAR),
    ] {
        fonts
            .font_data
            .insert(name.into(), FontData::from_static(bytes).into());
    }
    fonts.families.insert(
        FontFamily::Proportional,
        vec!["Ubuntu".into(), "Hack".into()],
    );
    fonts
        .families
        .insert(FontFamily::Monospace, vec!["Hack".into(), "Ubuntu".into()]);
    ctx.set_fonts(fonts);
    ctx.set_theme(egui::Theme::Dark);
    sync_visuals(ctx, ThemeName::Direct, false);
}

pub fn sync_visuals(ctx: &Context, theme: ThemeName, floating: bool) {
    let pal = palette(theme);
    ctx.global_style_mut(|s| {
        if floating {
            s.visuals.override_text_color = Some(pal.text);
            s.visuals.panel_fill = pal.drawer_bg;
            s.visuals.window_fill = pal.card_bg;
            s.visuals.extreme_bg_color = pal.meter_bg;
            s.visuals.faint_bg_color = pal.card_bg;
            s.visuals.widgets.noninteractive.bg_fill = pal.card_bg;
            s.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, pal.border);
            s.visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, pal.text);
            s.visuals.widgets.noninteractive.corner_radius = CornerRadius::same(2);
            s.visuals.widgets.inactive.weak_bg_fill = pal.control_bg;
            s.visuals.widgets.inactive.bg_fill = pal.control_bg;
            s.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, pal.border);
            s.visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, pal.text);
            s.visuals.widgets.inactive.corner_radius = CornerRadius::same(2);
            s.visuals.widgets.hovered.weak_bg_fill = pal.control_hover;
            s.visuals.widgets.hovered.bg_fill = pal.control_hover;
            s.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, pal.accent);
            s.visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, pal.text);
            s.visuals.widgets.hovered.corner_radius = CornerRadius::same(2);
            s.visuals.widgets.active.weak_bg_fill = pal.accent;
            s.visuals.widgets.active.bg_fill = pal.accent;
            s.visuals.widgets.active.fg_stroke = Stroke::new(1.0, pal.accent_text);
            s.visuals.widgets.active.corner_radius = CornerRadius::same(2);
            s.visuals.selection.bg_fill = pal.accent;
            s.visuals.selection.stroke = Stroke::new(1.0, pal.accent);
            s.visuals.window_corner_radius = CornerRadius::same(3);
            s.visuals.menu_corner_radius = CornerRadius::same(2);
            s.spacing.item_spacing = vec2(6.0, 5.0);
            s.spacing.button_padding = vec2(7.0, 3.0);
            s.spacing.interact_size.y = 22.0;
        } else {
            s.visuals.override_text_color = Some(TEXT);
            s.visuals.panel_fill = PANEL;
            s.visuals.window_fill = PANEL;
            s.visuals.extreme_bg_color = INK;
            s.visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(31, 47, 67);
            s.visuals.widgets.inactive.bg_fill = EDGE;
            s.visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(45, 68, 90);
            s.visuals.widgets.hovered.fg_stroke = Stroke::new(1.2, MINT);
            s.visuals.selection.bg_fill = Color32::from_rgb(25, 92, 93);
            s.visuals.selection.stroke = Stroke::new(1.0, MINT);
            s.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, EDGE);
            s.spacing.item_spacing = vec2(7.0, 6.0);
            s.spacing.button_padding = vec2(10.0, 5.0);
            s.spacing.interact_size.y = 25.0;
        }
    });
}
