use crate::target::Target;

#[derive(Default)]
pub struct ToastManager {
    toast: Option<Toast>,
}

impl ToastManager {
    pub fn update(&mut self, target: &mut Target) {
        if let Some(mut toast) = self.toast.take() {
            self.toast = if toast.draw(target) {
                Some(toast)
            } else {
                None
            };
        }
    }

    pub fn toast(&mut self, text: String) {
        self.toast = Some(Toast::new(move |target| {
            use crate::ui::text::{HorizontalAlign, Layout, Section, Text, VerticalAlign};
            let text = vec![Text::new(&text)
                .with_color([1.0, 1.0, 1.0, 1.0])
                .with_scale(20.0)];

            target.text_renderer.queue_text(Section {
                text,
                screen_position: (15.0, 44.0),
                layout: Layout::default_wrap()
                    .h_align(HorizontalAlign::Left)
                    .v_align(VerticalAlign::Top),
            });
        }));
    }

    pub fn speed_toast(&mut self, speed: f32) {
        self.toast(format!("Speed: {}", (speed * 100.0).round() / 100.0));
    }

    pub fn offset_toast(&mut self, offset: f32) {
        self.toast(format!("Offset: {}", (offset * 100.0).round() / 100.0));
    }
}

struct Toast {
    start_time: std::time::Instant,
    inner_draw: Box<dyn Fn(&mut Target)>,
}

impl Toast {
    fn new(draw: impl Fn(&mut Target) + 'static) -> Self {
        Self {
            start_time: std::time::Instant::now(),
            inner_draw: Box::new(draw),
        }
    }

    fn draw(&mut self, target: &mut Target) -> bool {
        let time = self.start_time.elapsed().as_secs();

        if time < 1 {
            (*self.inner_draw)(target);

            true
        } else {
            false
        }
    }
}
