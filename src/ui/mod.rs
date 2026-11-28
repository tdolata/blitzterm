mod inspector;
mod map;
mod menu;
mod modals;

use inspector::draw_playing;
use menu::{draw_briefing, draw_campaign_hq, draw_main_menu, draw_scenario_end};
use modals::{draw_confirm_modal, draw_help_modal, draw_purchase_modal, draw_upgrade_modal};

use crate::app::{App, ConfirmAction, HqMode, Screen, MAX_CORE_UNITS};
use crate::data::{CampaignTheme, TerrainType, UnitClass};
use crate::game::{overstrength_step_cost, GameState, ScenarioOutcome, Side};
use crate::gfx::GfxRenderer;
use crate::hex::Hex;
use ratatui::buffer::Buffer;
use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, List, ListItem, Paragraph, Wrap};
use ratatui::Frame;
use ratatui_image::StatefulImage;

pub fn draw(frame: &mut Frame, app: &mut App, gfx: &mut GfxRenderer) {
    match app.screen {
        Screen::MainMenu => draw_main_menu(frame, app, gfx),
        Screen::CampaignHQ => draw_campaign_hq(frame, app),
        Screen::Briefing => draw_briefing(frame, app),
        Screen::Playing => draw_playing(frame, app, gfx),
        Screen::PurchaseModal => {
            draw_playing(frame, app, gfx);
            draw_purchase_modal(frame, app);
        }
        Screen::UpgradeModal => {
            draw_playing(frame, app, gfx);
            draw_upgrade_modal(frame, app);
        }
        Screen::HelpModal => {
            draw_playing(frame, app, gfx);
            draw_help_modal(frame, app.help_page);
        }
        Screen::ScenarioEnd => {
            draw_playing(frame, app, gfx);
            draw_scenario_end(frame, app);
        }
    }

    if let Some(action) = app.confirm_dialog {
        draw_confirm_modal(frame, action);
    }
}

pub(super) fn rounded_block(title: impl Into<String>, border_color: Color) -> Block<'static> {
    Block::default()
        .title(title.into())
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(border_color))
}

pub(super) fn parse_color(name: &str) -> Color {
    match name.to_lowercase().as_str() {
        "blue" => Color::Rgb(110, 185, 255),
        "red" => Color::Rgb(255, 115, 115),
        "green" => Color::Rgb(110, 230, 130),
        "yellow" | "gold" => Color::Rgb(255, 220, 95),
        "cyan" => Color::Rgb(95, 225, 240),
        "magenta" => Color::Rgb(230, 135, 235),
        "white" => Color::White,
        _ => Color::White,
    }
}

pub(super) fn terrain_bg_rgb(t: TerrainType, theme: CampaignTheme) -> (u8, u8, u8) {
    if theme == CampaignTheme::Space {
        return match t {
            TerrainType::Clear => (10, 14, 26),
            TerrainType::Forest => (22, 26, 36),
            TerrainType::Hill => (34, 22, 52),
            TerrainType::Mountain => (30, 32, 40),
            TerrainType::Town => (22, 34, 52),
            TerrainType::City => (28, 40, 62),
            TerrainType::Fort => (44, 26, 52),
            TerrainType::River => (30, 18, 40),
            TerrainType::Bridge => (20, 42, 58),
            TerrainType::Swamp => (20, 40, 46),
            TerrainType::Road => (18, 30, 48),
            TerrainType::Water => (6, 8, 16),
            TerrainType::Airfield => (32, 44, 62),
        };
    }
    if theme == CampaignTheme::Desert {
        return match t {
            TerrainType::Clear => (68, 56, 36),
            TerrainType::Forest => (28, 52, 26),
            TerrainType::Hill => (76, 56, 32),
            TerrainType::Mountain => (68, 42, 30),
            TerrainType::Town => (82, 62, 40),
            TerrainType::City => (92, 72, 46),
            TerrainType::Fort => (74, 46, 38),
            TerrainType::River => (16, 54, 88),
            TerrainType::Bridge => (78, 60, 34),
            TerrainType::Swamp => (44, 54, 42),
            TerrainType::Road => (72, 58, 38),
            TerrainType::Water => (12, 40, 74),
            TerrainType::Airfield => (72, 66, 50),
        };
    }
    match t {
        TerrainType::Clear => (24, 38, 25),
        TerrainType::Forest => (14, 46, 22),
        TerrainType::Hill => (52, 44, 26),
        TerrainType::Mountain => (46, 46, 54),
        TerrainType::Town => (54, 42, 32),
        TerrainType::City => (64, 50, 38),
        TerrainType::Fort => (58, 32, 48),
        TerrainType::River => (16, 48, 86),
        TerrainType::Bridge => (62, 48, 28),
        TerrainType::Swamp => (20, 44, 42),
        TerrainType::Road => (46, 40, 30),
        TerrainType::Water => (12, 34, 68),
        TerrainType::Airfield => (48, 52, 56),
    }
}

pub(super) fn terrain_fg(t: TerrainType) -> Color {
    match t {
        TerrainType::Clear => Color::Rgb(82, 115, 80),
        TerrainType::Forest => Color::Rgb(85, 200, 100),
        TerrainType::Hill => Color::Rgb(220, 190, 110),
        TerrainType::Mountain => Color::Rgb(210, 215, 225),
        TerrainType::Town => Color::Rgb(245, 205, 145),
        TerrainType::City => Color::Rgb(255, 230, 175),
        TerrainType::Fort => Color::Rgb(240, 155, 220),
        TerrainType::River => Color::Rgb(105, 195, 255),
        TerrainType::Bridge => Color::Rgb(240, 205, 125),
        TerrainType::Swamp => Color::Rgb(95, 185, 165),
        TerrainType::Road => Color::Rgb(195, 175, 130),
        TerrainType::Water => Color::Rgb(75, 155, 240),
        TerrainType::Airfield => Color::Rgb(210, 220, 235),
    }
}

pub(super) fn blend_rgb(a: (u8, u8, u8), b: (u8, u8, u8), t: f32) -> (u8, u8, u8) {
    let inv = 1.0 - t;
    (
        (a.0 as f32 * inv + b.0 as f32 * t).round().clamp(0.0, 255.0) as u8,
        (a.1 as f32 * inv + b.1 as f32 * t).round().clamp(0.0, 255.0) as u8,
        (a.2 as f32 * inv + b.2 as f32 * t).round().clamp(0.0, 255.0) as u8,
    )
}

pub(super) fn dim_rgb(c: (u8, u8, u8)) -> (u8, u8, u8) {
    (c.0 / 2, c.1 / 2, c.2 / 2)
}

pub(super) fn brighten_rgb(c: (u8, u8, u8), delta: u8) -> (u8, u8, u8) {
    (
        c.0.saturating_add(delta),
        c.1.saturating_add(delta),
        c.2.saturating_add(delta / 2),
    )
}

pub(super) fn darken_rgb(c: (u8, u8, u8), delta: u8) -> (u8, u8, u8) {
    (
        c.0.saturating_sub(delta),
        c.1.saturating_sub(delta),
        c.2.saturating_sub(delta),
    )
}

/// Deterministic subtle RGB texture jitter per hex so terrain feels organic rather than flat.
pub(super) fn hex_texture_rgb(base: (u8, u8, u8), hex: Hex) -> (u8, u8, u8) {
    let h = ((hex.col.wrapping_mul(374_761_393))
        ^ (hex.row.wrapping_mul(668_265_263))) as u32;
    let h = h.wrapping_mul(2_246_822_519);
    let d0 = ((h & 0xF) as i16 % 9) - 4;
    let d1 = (((h >> 4) & 0xF) as i16 % 9) - 4;
    let d2 = (((h >> 8) & 0xF) as i16 % 7) - 3;
    (
        (base.0 as i16 + d0).clamp(0, 255) as u8,
        (base.1 as i16 + d1).clamp(0, 255) as u8,
        (base.2 as i16 + d2).clamp(0, 255) as u8,
    )
}

pub(super) fn faction_counter_bg(color_name: &str, is_core: bool, can_act: bool, is_player: bool) -> ((u8, u8, u8), (u8, u8, u8)) {
    let base = match color_name.to_lowercase().as_str() {
        "blue" => {
            if is_core {
                (22, 62, 142)
            } else {
                (40, 82, 118)
            }
        }
        "red" => (144, 28, 36),
        "green" => (26, 108, 48),
        "yellow" | "gold" => (142, 112, 22),
        _ => (72, 76, 86),
    };
    let top = if is_player && !can_act {
        blend_rgb(base, (22, 24, 30), 0.38)
    } else {
        base
    };
    let bot = darken_rgb(top, 24);
    (top, bot)
}

pub(super) fn is_water_connect(t: TerrainType) -> bool {
    matches!(t, TerrainType::River | TerrainType::Water | TerrainType::Bridge)
}

pub(super) fn is_road_connect(t: TerrainType) -> bool {
    matches!(
        t,
        TerrainType::Road | TerrainType::Bridge | TerrainType::Town | TerrainType::City
    )
}


pub(super) fn centered_rect(percent_x: u16, percent_y: u16, r: Rect) -> Rect {
    let popup_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(r);

    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(popup_layout[1])[1]
}

/// Builds a side-by-side color-coded stat comparison between the current unit type (`from`)
/// and a candidate upgrade (`to`), used in both the in-battle Upgrade modal and Campaign HQ.
pub(super) fn build_upgrade_comparison_lines(
    from: &crate::data::UnitType,
    to: &crate::data::UnitType,
    theme: crate::data::CampaignTheme,
) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    lines.push(Line::from(vec![
        Span::styled(
            format!("{} {}", from.class.icon_for(theme), from.name),
            Style::default().fg(Color::Gray),
        ),
        Span::styled("  ▸  ", Style::default().fg(Color::DarkGray)),
        Span::styled(
            format!("{} {}", to.class.icon_for(theme), to.name),
            Style::default()
                .fg(Color::Rgb(255, 220, 95))
                .add_modifier(Modifier::BOLD),
        ),
    ]));
    lines.push(Line::from(Span::styled(
        "────────────────────────────────────────────────────────────",
        Style::default().fg(Color::DarkGray),
    )));

    let make_row = |label: &str, a: i32, b: i32| -> Line<'static> {
        let diff = b - a;
        let (diff_str, diff_col) = if diff > 0 {
            (format!(" (+{})", diff), Color::LightGreen)
        } else if diff < 0 {
            (format!(" ({})", diff), Color::LightRed)
        } else {
            ("  (=)".to_string(), Color::DarkGray)
        };
        let b_col = if diff > 0 {
            Color::LightGreen
        } else if diff < 0 {
            Color::LightRed
        } else {
            Color::White
        };
        Line::from(vec![
            Span::styled(format!("{:<22} ", label), Style::default().fg(Color::Gray)),
            Span::styled(format!("{:>3}", a), Style::default().fg(Color::White)),
            Span::styled("  →  ", Style::default().fg(Color::DarkGray)),
            Span::styled(
                format!("{:>3}", b),
                Style::default().fg(b_col).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                diff_str,
                Style::default().fg(diff_col).add_modifier(Modifier::BOLD),
            ),
        ])
    };

    lines.push(make_row("⚔  Atak miękki (M)", from.soft_attack, to.soft_attack));
    lines.push(make_row("⚔  Atak twardy (T)", from.hard_attack, to.hard_attack));
    if from.air_attack > 0 || to.air_attack > 0 {
        lines.push(make_row("⚔  Atak lotniczy (L)", from.air_attack, to.air_attack));
    }
    lines.push(make_row("🛡  Obrona otwarta (O)", from.defense, to.defense));
    lines.push(make_row("🛡  Obrona bliska (B)", from.close_defense, to.close_defense));
    if from.air_defense.is_some()
        || to.air_defense.is_some()
        || from.is_air()
        || to.is_air()
        || from.air_attack > 0
        || to.air_attack > 0
    {
        lines.push(make_row(
            "🛡  Obrona lotnicza (L)",
            from.effective_air_defense(),
            to.effective_air_defense(),
        ));
    }
    lines.push(make_row("⚡ Inicjatywa", from.initiative, to.initiative));
    lines.push(make_row("🥾 Ruch", from.movement, to.movement));
    lines.push(make_row("🎯 Zasięg", from.range, to.range));
    lines.push(make_row("👀 Wzrok", from.spotting, to.spotting));
    lines.push(make_row("●  Amunicja", from.ammo, to.ammo));
    if from.fuel > 0 || to.fuel > 0 {
        lines.push(make_row("⛽ Paliwo", from.fuel, to.fuel));
    }

    // Special traits / armor class changes
    let mut traits = Vec::new();
    let from_armor = if from.is_hard_target { "CIĘŻKA" } else { "LEKKA" };
    let to_armor = if to.is_hard_target { "CIĘŻKA" } else { "LEKKA" };
    if from_armor != to_armor {
        traits.push(format!("Pancerz: {} → {}", from_armor, to_armor));
    } else {
        traits.push(format!("Klasa celu: {}", to_armor));
    }
    if to.aura_bonus > 0 {
        traits.push(format!("✦ AURA +{}", to.aura_bonus));
    }
    if to.is_engineer {
        traits.push("⛏ SAPERZY".to_string());
    }
    if to.has_recon_move() {
        traits.push("⌖ ZWIAD".to_string());
    }
    if to.is_carrier {
        traits.push("LOTNISKOWIEC".to_string());
    } else if to.carrier_capable {
        traits.push("POKŁADOWY".to_string());
    }
    if !traits.is_empty() {
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            format!("Cechy: {}", traits.join("  │  ")),
            Style::default().fg(Color::Cyan),
        )));
    }
    if !to.description.is_empty() {
        lines.push(Line::from(Span::styled(
            to.description.clone(),
            Style::default().fg(Color::Gray),
        )));
    }
    lines
}
