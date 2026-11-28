//! Keyboard input in the shape the scenes were written against (winit 0.27's
//! `VirtualKeyCode` + `KeyboardInput`), built from winit 0.30 key events.
//! Keys map from *physical* positions, like the old virtual key codes, so
//! shortcuts don't move around on non-QWERTY layouts.

pub use winit::event::ElementState;
use winit::keyboard::{KeyCode, PhysicalKey};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VirtualKeyCode {
    A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, Q, R, S, T, U, V, W, X, Y, Z,
    Key0, Key1, Key2, Key3, Key4, Key5, Key6, Key7, Key8, Key9,
    Space, Return, Escape, Back, Delete, Tab,
    Up, Down, Left, Right,
    LBracket, RBracket, Minus, Plus, Equals,
}

/// One key press or release.
#[derive(Debug, Clone, Copy)]
pub struct KeyboardInput {
    pub virtual_keycode: Option<VirtualKeyCode>,
    pub state: ElementState,
    /// Auto-repeat from holding the key down.
    pub repeat: bool,
}

impl KeyboardInput {
    pub fn from_winit(event: &winit::event::KeyEvent) -> Self {
        Self {
            virtual_keycode: map(event.physical_key),
            state: event.state,
            repeat: event.repeat,
        }
    }
}

fn map(key: PhysicalKey) -> Option<VirtualKeyCode> {
    use VirtualKeyCode as V;
    let PhysicalKey::Code(code) = key else {
        return None;
    };
    Some(match code {
        KeyCode::KeyA => V::A,
        KeyCode::KeyB => V::B,
        KeyCode::KeyC => V::C,
        KeyCode::KeyD => V::D,
        KeyCode::KeyE => V::E,
        KeyCode::KeyF => V::F,
        KeyCode::KeyG => V::G,
        KeyCode::KeyH => V::H,
        KeyCode::KeyI => V::I,
        KeyCode::KeyJ => V::J,
        KeyCode::KeyK => V::K,
        KeyCode::KeyL => V::L,
        KeyCode::KeyM => V::M,
        KeyCode::KeyN => V::N,
        KeyCode::KeyO => V::O,
        KeyCode::KeyP => V::P,
        KeyCode::KeyQ => V::Q,
        KeyCode::KeyR => V::R,
        KeyCode::KeyS => V::S,
        KeyCode::KeyT => V::T,
        KeyCode::KeyU => V::U,
        KeyCode::KeyV => V::V,
        KeyCode::KeyW => V::W,
        KeyCode::KeyX => V::X,
        KeyCode::KeyY => V::Y,
        KeyCode::KeyZ => V::Z,
        KeyCode::Digit0 => V::Key0,
        KeyCode::Digit1 => V::Key1,
        KeyCode::Digit2 => V::Key2,
        KeyCode::Digit3 => V::Key3,
        KeyCode::Digit4 => V::Key4,
        KeyCode::Digit5 => V::Key5,
        KeyCode::Digit6 => V::Key6,
        KeyCode::Digit7 => V::Key7,
        KeyCode::Digit8 => V::Key8,
        KeyCode::Digit9 => V::Key9,
        KeyCode::Space => V::Space,
        KeyCode::Enter | KeyCode::NumpadEnter => V::Return,
        KeyCode::Escape => V::Escape,
        KeyCode::Backspace => V::Back,
        KeyCode::Delete => V::Delete,
        KeyCode::Tab => V::Tab,
        KeyCode::ArrowUp => V::Up,
        KeyCode::ArrowDown => V::Down,
        KeyCode::ArrowLeft => V::Left,
        KeyCode::ArrowRight => V::Right,
        KeyCode::BracketLeft => V::LBracket,
        KeyCode::BracketRight => V::RBracket,
        KeyCode::Minus | KeyCode::NumpadSubtract => V::Minus,
        KeyCode::NumpadAdd => V::Plus,
        KeyCode::Equal => V::Equals,
        _ => return None,
    })
}

/// Modifier keys currently held.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Modifiers(pub winit::keyboard::ModifiersState);

impl Modifiers {
    pub fn shift(&self) -> bool {
        self.0.shift_key()
    }

    pub fn ctrl(&self) -> bool {
        self.0.control_key()
    }
}
