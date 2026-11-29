#![cfg(feature = "app")]

use std::sync::Arc;

use drumsthesia::{
    scene::{menu_scene, pad_setup_scene, playing_scene, scene_manager, SceneType},
    target::Target,
    utils::{keys::KeyboardInput, window::WindowState},
    Gpu, NeothesiaEvent,
};

use lib_midi::MidiEvent;
use wgpu_jumpstart::Surface;
use winit::{
    application::ApplicationHandler,
    event::{ElementState, WindowEvent},
    event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy},
    window::{Window, WindowId},
};

pub struct Drumsthesia {
    pub target: Target,
    surface: Surface,

    last_time: std::time::Instant,
    pub fps_timer: fps_ticker::Fps,
    pub game_scene: scene_manager::SceneManager,
}

impl Drumsthesia {
    pub fn new(mut target: Target, surface: Surface) -> Self {
        let game_scene = menu_scene::MenuScene::new(&mut target);
        let mut game_scene = scene_manager::SceneManager::new(game_scene);

        target.resize();
        game_scene.resize(&mut target);
        target.gpu.submit();

        Self {
            target,
            surface,
            last_time: std::time::Instant::now(),
            fps_timer: Default::default(),
            game_scene,
        }
    }

    fn toggle_fullscreen(&mut self) {
        let window = &self.target.window;
        if window.fullscreen().is_some() {
            window.set_fullscreen(None);
        } else {
            let monitor = window.current_monitor();
            window.set_fullscreen(Some(winit::window::Fullscreen::Borderless(monitor)));
        }
    }

    pub fn window_event(&mut self, event: &WindowEvent, event_loop: &ActiveEventLoop) {
        self.target.window_state.window_event(event);

        match event {
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                self.surface.resize_swap_chain(
                    &self.target.gpu.device,
                    self.target.window_state.physical_size.width,
                    self.target.window_state.physical_size.height,
                );

                self.target.resize();
                self.game_scene.resize(&mut self.target);

                self.target.gpu.submit();
            }
            WindowEvent::KeyboardInput { event: key, .. } => {
                let input = KeyboardInput::from_winit(key);
                if input.state == ElementState::Pressed
                    && !input.repeat
                    && input.virtual_keycode == Some(drumsthesia::utils::keys::VirtualKeyCode::F)
                {
                    self.toggle_fullscreen();
                }
                self.game_scene.keyboard_input(&mut self.target, &input);
            }
            WindowEvent::CloseRequested => event_loop.exit(),
            _ => {}
        }

        self.game_scene.window_event(&mut self.target, event);
    }

    pub fn midi_event(&mut self, event: &MidiEvent) {
        self.game_scene.midi_event(&mut self.target, event);
    }

    pub fn neothesia_event(&mut self, event: &NeothesiaEvent, event_loop: &ActiveEventLoop) {
        match event {
            NeothesiaEvent::MainMenu(event) => match event {
                menu_scene::Event::Play => {
                    let to = playing_scene::PlayingScene::new(&mut self.target);
                    self.game_scene.transition_to(&mut self.target, to);
                }
                menu_scene::Event::PadSetup => {
                    let to = pad_setup_scene::PadSetupScene::new(&mut self.target);
                    self.game_scene.transition_to(&mut self.target, to);
                }
            },
            NeothesiaEvent::GoBack => match self.game_scene.scene_type() {
                SceneType::MainMenu => event_loop.exit(),
                SceneType::Playing | SceneType::PadSetup => {
                    let to = menu_scene::MenuScene::new(&mut self.target);
                    self.game_scene.transition_to(&mut self.target, to);
                }
            },
            NeothesiaEvent::MidiInput(event) => self.midi_event(event),
        }
    }

    pub fn update(&mut self) {
        self.fps_timer.tick();

        let delta = self.last_time.elapsed();
        self.last_time = std::time::Instant::now();

        self.game_scene.update(&mut self.target, delta);

        #[cfg(debug_assertions)]
        self.target.text_renderer.queue_fps(self.fps_timer.avg());
    }

    pub fn render(&mut self) {
        let frame = match self.surface.get_current_texture() {
            Ok(frame) => frame,
            Err(wgpu::SurfaceError::Outdated | wgpu::SurfaceError::Lost) => {
                // Reconfigure and try again next frame.
                self.surface.resize_swap_chain(
                    &self.target.gpu.device,
                    self.target.window_state.physical_size.width,
                    self.target.window_state.physical_size.height,
                );
                return;
            }
            Err(err) => {
                log::warn!("{:?}", err);
                return;
            }
        };

        let view = &frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        self.target
            .gpu
            .clear(view, self.target.config.background_color.into());

        self.game_scene.render(&mut self.target, view);

        self.target.text_renderer.render(
            (
                self.target.window_state.logical_size.width,
                self.target.window_state.logical_size.height,
            ),
            self.target.window_state.scale_factor as f32,
            &mut self.target.gpu,
            view,
        );

        self.target.gpu.submit();
        self.target.window.pre_present_notify();
        frame.present();
    }

    fn frame(&mut self) {
        self.game_scene.main_events_cleared(&mut self.target);
        self.update();
        self.render();
    }
}

/// winit application: creates the window once the event loop is running.
struct App {
    proxy: EventLoopProxy<NeothesiaEvent>,
    app: Option<Drumsthesia>,
}

impl ApplicationHandler<NeothesiaEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.app.is_some() {
            return;
        }

        let attributes = Window::default_attributes()
            .with_title("Drumsthesia")
            .with_inner_size(winit::dpi::LogicalSize::new(1080.0, 720.0));

        #[cfg(target_os = "windows")]
        let attributes = {
            use winit::platform::windows::WindowAttributesExtWindows;
            // OLE drag-and-drop conflicts with the native file dialog.
            attributes.with_drag_and_drop(false)
        };

        let window = Arc::new(event_loop.create_window(attributes).expect("create window"));
        let window_state = WindowState::new(&window);

        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::from_env_or_default());
        let size = window.inner_size();
        let (gpu, surface) = drumsthesia::block_on(Gpu::for_window(
            &instance,
            window.clone(),
            size.width,
            size.height,
        ))
        .expect("initialise GPU");

        let proxy = drumsthesia::EventLoopProxy::new_winit(self.proxy.clone());
        let format = surface.format();
        let target = Target::new(window.clone(), window_state, proxy, gpu, format);

        self.app = Some(Drumsthesia::new(target, surface));
        window.request_redraw();
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: NeothesiaEvent) {
        if let Some(app) = &mut self.app {
            app.neothesia_event(&event, event_loop);
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(app) = &mut self.app else { return };
        if let WindowEvent::RedrawRequested = event {
            app.frame();
            app.target.window.request_redraw();
        } else {
            app.window_event(&event, event_loop);
        }
    }
}

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("drumsthesia=info"))
        .init();

    let event_loop = EventLoop::<NeothesiaEvent>::with_user_event()
        .build()
        .expect("create event loop");
    let proxy = event_loop.create_proxy();

    let mut app = App { proxy, app: None };
    event_loop.run_app(&mut app).expect("event loop");
}
