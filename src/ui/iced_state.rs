//! Runs an iced "program" (view + update) inside our own window and renderer.

use futures::future::BoxFuture;
use iced_runtime::user_interface::{self, UserInterface};
use iced_wgpu::core::{clipboard, mouse, renderer, Color, Event, Size, Theme};

use crate::target::Target;

pub type Element<'a, M> = iced_wgpu::core::Element<'a, M, Theme, iced_wgpu::Renderer>;

/// Background work a [`Program`] asks for (e.g. file dialogs); each future's
/// output is fed back to [`Program::update`].
pub struct Command<M>(pub Vec<BoxFuture<'static, M>>);

impl<M> Command<M> {
    pub fn none() -> Self {
        Self(Vec::new())
    }

    pub fn perform<T: 'static>(
        future: impl std::future::Future<Output = T> + Send + 'static,
        f: impl FnOnce(T) -> M + Send + 'static,
    ) -> Self
    where
        M: 'static,
    {
        Self(vec![Box::pin(async move { f(future.await) })])
    }

    pub fn batch(commands: impl IntoIterator<Item = Self>) -> Self {
        Self(commands.into_iter().flat_map(|c| c.0).collect())
    }
}

/// A user interface following The Elm Architecture.
pub trait Program: Sized {
    type Message: std::fmt::Debug + Send;

    fn update(&mut self, target: &mut Target, message: Self::Message) -> Command<Self::Message>;

    fn view(&self) -> Element<'_, Self::Message>;

    fn keyboard_input(&self, _event: &iced_wgpu::core::keyboard::Event) -> Option<Self::Message> {
        None
    }
}

pub struct State<P: Program + 'static> {
    program: P,
    cache: Option<user_interface::Cache>,
    queued_events: Vec<Event>,
    queued_messages: Vec<P::Message>,
    mouse_interaction: mouse::Interaction,
}

impl<P: Program + 'static> State<P> {
    pub fn new(program: P, bounds: Size, renderer: &mut iced_wgpu::Renderer) -> Self {
        let user_interface =
            UserInterface::build(program.view(), bounds, user_interface::Cache::default(), renderer);
        let cache = Some(user_interface.into_cache());

        State {
            program,
            cache,
            queued_events: Vec::new(),
            queued_messages: Vec::new(),
            mouse_interaction: mouse::Interaction::Idle,
        }
    }

    pub fn program(&self) -> &P {
        &self.program
    }

    pub fn queue_event(&mut self, event: Event) {
        self.queued_events.push(event);
    }

    pub fn queue_message(&mut self, message: P::Message) {
        self.queued_messages.push(message);
    }

    pub fn is_queue_empty(&self) -> bool {
        self.queued_events.is_empty() && self.queued_messages.is_empty()
    }

    pub fn mouse_interaction(&self) -> mouse::Interaction {
        self.mouse_interaction
    }

    /// Process queued events and messages, then lay out and draw the UI.
    pub fn update(&mut self, target: &mut Target) -> Command<P::Message> {
        let bounds = target.iced_manager.viewport.logical_size();
        let p = target.window_state.cursor_logical_position;
        let cursor = mouse::Cursor::Available(iced_wgpu::core::Point::new(p.x, p.y));
        let renderer = &mut target.iced_manager.renderer;

        let mut user_interface = UserInterface::build(
            self.program.view(),
            bounds,
            self.cache.take().unwrap_or_default(),
            renderer,
        );

        let mut messages = Vec::new();
        let _ = user_interface.update(
            &self.queued_events,
            cursor,
            renderer,
            &mut clipboard::Null,
            &mut messages,
        );
        self.queued_events.clear();
        messages.append(&mut self.queued_messages);

        let commands = if messages.is_empty() {
            self.cache = Some(user_interface.into_cache());
            Command::none()
        } else {
            let cache = user_interface.into_cache();
            let commands: Vec<_> = messages
                .into_iter()
                .map(|message| self.program.update(target, message))
                .collect();
            self.cache = Some(cache);
            Command::batch(commands)
        };

        // Rebuild with the updated program and draw it.
        let renderer = &mut target.iced_manager.renderer;
        let mut user_interface = UserInterface::build(
            self.program.view(),
            bounds,
            self.cache.take().unwrap_or_default(),
            renderer,
        );
        // A redraw request lets widgets report hover state.
        let (state, _) = user_interface.update(
            &[Event::Window(iced_wgpu::core::window::Event::RedrawRequested(
                std::time::Instant::now(),
            ))],
            cursor,
            renderer,
            &mut clipboard::Null,
            &mut Vec::new(),
        );
        if let user_interface::State::Updated { mouse_interaction, .. } = state {
            self.mouse_interaction = mouse_interaction;
        }
        user_interface.draw(
            renderer,
            &Theme::Dark,
            &renderer::Style {
                text_color: Color::WHITE,
            },
            cursor,
        );
        self.cache = Some(user_interface.into_cache());

        commands
    }
}
