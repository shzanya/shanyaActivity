use eframe::egui::{Align2, Color32, FontFamily, FontId, Painter, Rect, Stroke, vec2};
use egui_phosphor::fill as icon;

pub const FAMILY: &str = "icons";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glyph {
    Cpu,
    Gpu,
    Memory,
    Disk,
    Gear,
    Grid,
    List,
    Calendar,
    Window,
    Clock,
    Close,
    Minimize,
    Plus,
    Folder,
    EyeOff,
    Save,
    Archive,
    Csv,
    Star,
    Discord,
    Info,
    Translate,
    ChevronDown,
    ChevronUp,
}

impl Glyph {
    fn codepoint(self) -> &'static str {
        match self {
            Glyph::Cpu => icon::CPU,
            Glyph::Gpu => icon::GRAPHICS_CARD,
            Glyph::Memory => icon::MEMORY,
            Glyph::Disk => icon::HARD_DRIVE,
            Glyph::Gear => icon::GEAR_SIX,
            Glyph::Grid => icon::SQUARES_FOUR,
            Glyph::List => icon::LIST_BULLETS,
            Glyph::Calendar => icon::CALENDAR_DOTS,
            Glyph::Window => icon::APP_WINDOW,
            Glyph::Clock => icon::CLOCK,
            Glyph::Close | Glyph::Minimize | Glyph::Plus => "",
            Glyph::Folder => icon::FOLDER_OPEN,
            Glyph::EyeOff => icon::EYE_SLASH,
            Glyph::Save => icon::FLOPPY_DISK,
            Glyph::Archive => icon::ARCHIVE,
            Glyph::Csv => icon::FILE_CSV,
            Glyph::Star => icon::STAR,
            Glyph::Discord => icon::DISCORD_LOGO,
            Glyph::Info => icon::INFO,
            Glyph::Translate => icon::TRANSLATE,
            Glyph::ChevronDown => icon::CARET_DOWN,
            Glyph::ChevronUp => icon::CARET_UP,
        }
    }
}

pub fn font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(FAMILY.into()))
}

pub fn paint(painter: &Painter, rect: Rect, glyph: Glyph, color: Color32) {
    let r = rect.width().min(rect.height()) * 0.42;
    let c = rect.center();
    let stroke = Stroke::new((r * 0.38).max(1.4), color);
    match glyph {
        Glyph::Close => {
            painter.line_segment([c + vec2(-r, -r), c + vec2(r, r)], stroke);
            painter.line_segment([c + vec2(-r, r), c + vec2(r, -r)], stroke);
            return;
        }
        Glyph::Minimize => {
            painter.line_segment([c + vec2(-r, 0.0), c + vec2(r, 0.0)], stroke);
            return;
        }
        Glyph::Plus => {
            painter.line_segment([c + vec2(-r, 0.0), c + vec2(r, 0.0)], stroke);
            painter.line_segment([c + vec2(0.0, -r), c + vec2(0.0, r)], stroke);
            return;
        }
        _ => {}
    }
    let size = rect.width().min(rect.height()) * 1.2;
    painter.text(rect.center(), Align2::CENTER_CENTER, glyph.codepoint(), font(size), color);
}
