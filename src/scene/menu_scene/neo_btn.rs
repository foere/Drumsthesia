//! The menu's large buttons.

use iced_wgpu::core::{alignment, Length};
use iced_widget::{button, text, Button};

use crate::ui::iced_state::Element;

/// A big menu button with a centred label.
pub fn neo_button<'a, Message: Clone + 'a>(
    label: &str,
) -> Button<'a, Message, iced_wgpu::core::Theme, iced_wgpu::Renderer> {
    neo_button_with(
        text(label.to_string())
            .size(30)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(alignment::Horizontal::Center)
            .align_y(alignment::Vertical::Center),
    )
}

/// A big menu button around arbitrary content.
pub fn neo_button_with<'a, Message: Clone + 'a>(
    content: impl Into<Element<'a, Message>>,
) -> Button<'a, Message, iced_wgpu::core::Theme, iced_wgpu::Renderer> {
    button(content)
        .padding(5)
        .style(super::iced_menu::theme_neo_button)
}
