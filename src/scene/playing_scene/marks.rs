use crate::config::PlayingSceneLayout;
use crate::target::Target;
use crate::TransformUniform;
use crate::Uniform;
use neothesia_pipelines::waterfall::{NoteInstance, WaterfallPipeline};
use wgpu_jumpstart::Color;

use super::drum_roll::Lane;
use super::midi_mapping::MidiMapping;

/// A pad hit drawn on the highway, coloured by its timing judgement.
pub struct PlayedNote {
    pub time: f32,
    pub mapping: MidiMapping,
    pub color: (u8, u8, u8),
}

pub struct Marks {
    pipeline: WaterfallPipeline,
    is_vertical_layout: bool
}

impl Marks {
    pub fn new(target: &mut Target, lanes: &[Lane]) -> Self {
        let is_vertical_layout = target.config.layout == PlayingSceneLayout::Vertical;
        let pipeline = WaterfallPipeline::new(
            &target.gpu,
            &target.transform_uniform,
            target.midi_file.as_ref().unwrap().merged_track.notes.len(),
            is_vertical_layout
        );
        let mut marks = Self {
            pipeline,
            is_vertical_layout
        };
        marks.resize(target, lanes, &[]);
        marks
    }

    pub fn resize(
        &mut self,
        target: &mut Target,
        lanes: &[Lane],
        played_notes: &[PlayedNote],
    ) {
        let mut instances = Vec::new();

        for PlayedNote { time, mapping, color } in played_notes {
            if let Some(lane) = lanes.iter().find(|i| i.mapping.id == mapping.id) {
                let color: Color = (*color).into();
                let mut x = *time;
                let mut h = lane.size.h * 0.1;
                let mut w = h;
                let mut y = lane.pos.y + (lane.size.h / 2.0) - (h / 2.0);

                if self.is_vertical_layout {
                    y = *time;
                    h = lane.size.w * 0.1;
                    w = h;
                    x = lane.pos.x + (lane.size.w / 2.0) - (w / 2.0);
                }

                instances.push(NoteInstance {
                    position: [x, y],
                    size: [w, h],
                    color: color.into_linear_rgb(),
                    radius: h,
                });
            }
        }

        self.pipeline
            .update_instance_buffer(&mut target.gpu, instances);
    }

    pub fn update(&mut self, target: &mut Target, time: f32) {
        self.pipeline.update_time(&mut target.gpu, time);
    }

    pub fn render<'rpass>(
        &'rpass mut self,
        transform_uniform: &'rpass Uniform<TransformUniform>,
        render_pass: &mut wgpu::RenderPass<'rpass>,
    ) {
        self.pipeline.render(transform_uniform, render_pass);
    }
}
