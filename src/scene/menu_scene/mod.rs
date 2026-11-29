mod iced_menu;

mod neo_btn;

use std::time::Duration;

use iced_menu::AppUi;
use iced_wgpu::core::mouse::Interaction;
use neothesia_pipelines::background_animation::BgPipeline;

use winit::event::{MouseButton, WindowEvent};

use crate::{
    scene::{Scene, SceneType},
    target::Target,
    ui::iced_state::{self, Program},
};

#[derive(Debug)]
pub enum Event {
    Play,
    PadSetup,
}

pub struct MenuScene {
    bg_pipeline: BgPipeline,
    iced_state: iced_state::State<AppUi>,

    context: std::task::Context<'static>,
    futures: Vec<futures::future::BoxFuture<'static, iced_menu::Message>>,
}

impl MenuScene {
    pub fn new(target: &mut Target) -> Self {
        let menu = AppUi::new(target);
        let iced_state = iced_state::State::new(
            menu,
            target.iced_manager.viewport.logical_size(),
            &mut target.iced_manager.renderer,
        );

        let mut scene = Self {
            bg_pipeline: BgPipeline::new(&target.gpu),
            iced_state,

            context: std::task::Context::from_waker(futures::task::noop_waker_ref()),
            futures: Vec::new(),
        };

        scene.resize(target);
        scene
    }
}

impl Scene for MenuScene {
    fn scene_type(&self) -> SceneType {
        SceneType::MainMenu
    }

    fn update(&mut self, target: &mut Target, delta: Duration) {
        self.bg_pipeline.update_time(&mut target.gpu, delta);
        self.iced_state.queue_message(iced_menu::Message::Tick);
    }

    fn render(&mut self, target: &mut Target, view: &wgpu::TextureView) {
        self.bg_pipeline.render(&mut target.gpu.load_pass(view));

        // iced submits its own GPU work, so ours has to go first.
        target.gpu.submit();
        let format = target.surface_format;
        target.iced_manager.present(format, view);
    }

    fn window_event(&mut self, target: &mut Target, event: &WindowEvent) {
        use winit::event::ElementState;

        if let Some(event) = iced_winit::conversion::window_event(
            event.clone(),
            target.iced_manager.viewport.scale_factor(),
            target.window_state.modifers_state.0,
        ) {
            self.iced_state.queue_event(event.clone());

            if let iced_wgpu::core::Event::Keyboard(event) = &event {
                if let Some(msg) = self.iced_state.program().keyboard_input(event) {
                    self.iced_state.queue_message(msg);
                }
            }
        }

        match &event {
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                if self.iced_state.mouse_interaction() == Interaction::Idle {
                    target.window.drag_window().ok();
                }
            }

            _ => {}
        }
    }

    fn main_events_cleared(&mut self, target: &mut Target) {
        if !self.iced_state.is_queue_empty() {
            let command = self.iced_state.update(target);
            self.futures.extend(command.0);
        }

        let context = &mut self.context;
        let mut messages = Vec::new();

        self.futures.retain_mut(|f| match f.as_mut().poll(context) {
            std::task::Poll::Ready(msg) => {
                messages.push(msg);
                false
            }
            std::task::Poll::Pending => true,
        });

        for msg in messages {
            self.iced_state.queue_message(msg);
        }
    }
}
