//! Menu widget styles (iced 0.14 style functions).

use iced_wgpu::core::{border::Radius, Background, Border, Color, Shadow, Theme, Vector};
use iced_widget::{
    button as w_button, checkbox as w_checkbox, overlay::menu, pick_list as w_pick_list,
    slider as w_slider,
};

const SURFACE: Color = Color::from_rgb(
    0x30 as f32 / 255.0,
    0x34 as f32 / 255.0,
    0x3B as f32 / 255.0,
);
const ACCENT: Color = Color::from_rgb(128.0 / 255.0, 128.0 / 255.0, 128.0 / 255.0);

fn border(color: Color, width: f32, radius: f32) -> Border {
    Border {
        color,
        width,
        radius: Radius::from(radius),
    }
}

pub fn pick_list(_theme: &Theme, status: w_pick_list::Status) -> w_pick_list::Style {
    let hovered = !matches!(status, w_pick_list::Status::Active);
    w_pick_list::Style {
        text_color: Color::WHITE,
        placeholder_color: Color::WHITE,
        handle_color: Color::WHITE,
        background: Background::Color(Color::BLACK),
        border: border(if hovered { ACCENT } else { SURFACE }, 1.0, 2.0),
    }
}

pub fn menu(_theme: &Theme) -> menu::Style {
    menu::Style {
        background: Background::Color(Color::BLACK),
        border: border(SURFACE, 1.0, 0.0),
        text_color: Color::WHITE,
        selected_text_color: Color::WHITE,
        selected_background: Background::Color(ACCENT),
        shadow: Shadow::default(),
    }
}

pub fn button(_theme: &Theme, status: w_button::Status) -> w_button::Style {
    let hovered = matches!(status, w_button::Status::Hovered | w_button::Status::Pressed);
    w_button::Style {
        background: Some(Background::Color(Color::BLACK)),
        text_color: Color::WHITE,
        border: border(if hovered { ACCENT } else { SURFACE }, 1.0, 0.0),
        ..w_button::Style::default()
    }
}

/// The big menu buttons: dark translucent face with a lighter bar along the
/// bottom edge (drawn as an offset shadow).
pub fn neo_button(_theme: &Theme, status: w_button::Status) -> w_button::Style {
    let hovered = matches!(status, w_button::Status::Hovered | w_button::Status::Pressed);
    let (face, bar) = if hovered {
        (Color::from_rgba8(9, 9, 9, 0.6), Color::from_rgba8(128, 128, 128, 1.0))
    } else {
        (Color::from_rgba8(17, 17, 17, 0.6), Color::from_rgba8(100, 100, 100, 1.0))
    };
    w_button::Style {
        background: Some(Background::Color(face)),
        text_color: if matches!(status, w_button::Status::Disabled) {
            Color::from_rgb(0.3, 0.3, 0.3)
        } else {
            Color::WHITE
        },
        border: border(Color::TRANSPARENT, 0.0, 7.0),
        shadow: Shadow {
            color: bar,
            offset: Vector::new(0.0, 4.0),
            blur_radius: 0.0,
        },
        snap: true,
    }
}

pub fn checkbox(_theme: &Theme, status: w_checkbox::Status) -> w_checkbox::Style {
    let (checked, hovered) = match status {
        w_checkbox::Status::Active { is_checked } => (is_checked, false),
        w_checkbox::Status::Hovered { is_checked } => (is_checked, true),
        w_checkbox::Status::Disabled { is_checked } => (is_checked, false),
    };
    let base = if checked { ACCENT } else { SURFACE };
    w_checkbox::Style {
        background: Background::Color(Color {
            a: if hovered { 0.8 } else { 1.0 },
            ..base
        }),
        icon_color: Color::WHITE,
        border: border(ACCENT, 1.0, 2.0),
        text_color: Some(Color::WHITE),
    }
}

pub fn slider(_theme: &Theme, status: w_slider::Status) -> w_slider::Style {
    let (handle, edge) = match status {
        w_slider::Status::Active => (Color::BLACK, Color::BLACK),
        w_slider::Status::Hovered => (Color::BLACK, ACCENT),
        w_slider::Status::Dragged => (Color { a: 0.5, ..ACCENT }, Color { a: 0.5, ..ACCENT }),
    };
    w_slider::Style {
        rail: w_slider::Rail {
            backgrounds: (Background::Color(Color::BLACK), Background::Color(Color::BLACK)),
            width: 4.0,
            border: border(Color::TRANSPARENT, 0.0, 2.0),
        },
        handle: w_slider::Handle {
            shape: w_slider::HandleShape::Rectangle {
                width: 10,
                border_radius: Radius::from(1.0),
            },
            background: Background::Color(handle),
            border_width: 1.0,
            border_color: edge,
        },
    }
}
