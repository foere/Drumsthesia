use std::{path::PathBuf, rc::Rc};

use iced_wgpu::core::{
    alignment::{Horizontal, Vertical},
    image::Handle as ImageHandle,
    Alignment, Length, Padding, Theme,
};
use iced_widget::{
    button, checkbox, column as col, container, image, pick_list, row, scrollable, slider, space,
    text,
};

use crate::{
    config::PlayingSceneLayout,
    output_manager::OutputDescriptor,
    scene::menu_scene::neo_btn::{neo_button, neo_button_with},
    target::Target,
    ui::iced_state::{Command, Element, Program},
    NeothesiaEvent,
};

mod theme;
pub(crate) use theme::neo_button as theme_neo_button;

type Renderer = iced_wgpu::Renderer;

type InputDescriptor = midi_io::MidiInputPort;

#[derive(Debug, Clone)]
pub enum Message {
    Tick,
    PadSetup,
    LoadLesson(usize),
    LoadRecent(usize),

    SelectOutput(OutputDescriptor),
    SelectInput(InputDescriptor),

    OpenMidiFilePicker,
    /// None = dialog cancelled; Some(Err) = the file couldn't be opened.
    MidiFileLoaded(Option<Result<lib_midi::Midi, String>>),

    OpenSoundFontPicker,
    SoundFontFileLoaded(Option<PathBuf>),

    Play,

    WaitForNotesCheckbox(bool),
    GuideNotesCheckbox(bool),
    MuteDrumsCheckbox(bool),

    DrumsVolumeSlider(u8),
    MusicVolumeSlider(u8),
    MetronomeVolumeSlider(u8),

    SelectLayout(PlayingSceneLayout),

    GoToPage(Step),
    ExitApp,
}

struct Data {
    outputs: Vec<OutputDescriptor>,
    selected_output: Option<OutputDescriptor>,
    font_path: Option<PathBuf>,
    midi_file: Option<Rc<lib_midi::Midi>>,

    inputs: Vec<InputDescriptor>,
    selected_input: Option<InputDescriptor>,

    wait_for_notes: bool,
    guide_notes: bool,
    mute_drums: bool,
    is_loading: bool,

    drums_volume: u8,
    music_volume: u8,
    metronome_volume: u8,

    layouts: Vec<PlayingSceneLayout>,
    selected_layout: PlayingSceneLayout,

    logo_handle: ImageHandle,

    /// (title, best accuracy) per built-in lesson.
    lessons: Vec<(String, Option<f32>)>,
    /// Why the last file couldn't be opened, shown on the main page.
    load_error: Option<String>,
    /// (name, best accuracy, path) per recently opened file.
    recent: Vec<(String, Option<f32>, PathBuf)>,
}

fn best_label(best: Option<f32>) -> String {
    best.map(|a| format!("Best {:.0}%", a)).unwrap_or_default()
}

fn library_lists(
    config: &crate::config::Config,
) -> (Vec<(String, Option<f32>)>, Vec<(String, Option<f32>, PathBuf)>) {
    let best = |id: &str| config.best_scores.get(id).map(|b| b.accuracy);
    let lessons = crate::lessons::LESSONS
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let id = l.load().map(|m| m.id).unwrap_or_default();
            (format!("{}. {}", i + 1, l.title), best(&id))
        })
        .collect();
    let recent = config
        .recent_files
        .iter()
        .map(|r| (r.name.clone(), best(&r.id), r.path.clone()))
        .collect();
    (lessons, recent)
}

pub struct AppUi {
    data: Data,
    current: Step,
}

impl AppUi {
    pub fn new(target: &mut Target) -> Self {
        let (lessons, recent) = library_lists(&target.config);
        Self {
            current: Step::Main,
            data: Data {
                outputs: Vec::new(),
                selected_output: None,
                font_path: target.config.soundfont_path.clone(),
                midi_file: target.midi_file.clone(),

                inputs: Vec::new(),
                selected_input: None,

                wait_for_notes: target.config.wait_for_notes,
                guide_notes: target.config.guide_notes,
                mute_drums: target.config.mute_drums,

                drums_volume: target.config.drums_volume,
                music_volume: target.config.music_volume,
                metronome_volume: target.config.metronome_volume,

                layouts: vec![PlayingSceneLayout::Horizontal, PlayingSceneLayout::Vertical],
                selected_layout: target.config.layout,
                is_loading: false,

                logo_handle: ImageHandle::from_bytes(include_bytes!("../img/banner.png").to_vec()),
                lessons,
                recent,
                load_error: None,
            },
        }
    }
}

impl AppUi {
    fn connect_devices(&mut self, target: &mut Target) {
        if let Some(out) = self.data.selected_output.clone() {
            let out = match out {
                #[cfg(feature = "synth")]
                OutputDescriptor::Synth(_) => OutputDescriptor::Synth(self.data.font_path.clone()),
                o => o,
            };

            target.output_manager.borrow_mut().connect(out);
        }

        if let Some(port) = self.data.selected_input.clone() {
            target.input_manager.connect_input(port);
        }
    }
}

impl Program for AppUi {
    type Message = Message;

    fn update(&mut self, target: &mut Target, message: Message) -> Command<Self::Message> {
        match message {
            Message::GoToPage(page) => {
                self.current = page;
            }
            Message::Play => {
                if self.data.midi_file.is_some() {
                    target.midi_file = self.data.midi_file.take();
                    self.connect_devices(target);

                    target
                        .proxy
                        .send_event(NeothesiaEvent::MainMenu(super::Event::Play));
                }
            }
            Message::PadSetup => {
                // Pad setup needs the kit connected, and audio for calibration clicks.
                self.connect_devices(target);
                target
                    .proxy
                    .send_event(NeothesiaEvent::MainMenu(super::Event::PadSetup));
            }
            Message::OpenMidiFilePicker => {
                self.data.is_loading = true;
                return open_midi_file_picker(Message::MidiFileLoaded);
            }
            Message::MidiFileLoaded(result) => {
                match result {
                    Some(Ok(midi)) => {
                        target.config.add_recent(&midi);
                        self.data.recent = library_lists(&target.config).1;
                        self.data.load_error = None;
                        if midi.merged_track.notes.iter().any(|n| n.channel == 9) {
                            self.data.midi_file = Some(Rc::new(midi));
                        } else {
                            self.data.load_error =
                                Some(format!("\"{}\" has no drum track to play", midi.name));
                        }
                    }
                    Some(Err(err)) => self.data.load_error = Some(err),
                    None => {}
                }
                self.data.is_loading = false;
            }
            Message::LoadLesson(i) => {
                if let Some(Ok(midi)) = crate::lessons::LESSONS.get(i).map(|l| l.load()) {
                    self.data.midi_file = Some(Rc::new(midi));
                    self.current = Step::Main;
                }
            }
            Message::LoadRecent(i) => {
                if let Some((_, _, path)) = self.data.recent.get(i).cloned() {
                    match lib_midi::Midi::new(&path) {
                        Ok(midi) => {
                            target.config.add_recent(&midi);
                            self.data.midi_file = Some(Rc::new(midi));
                            self.current = Step::Main;
                        }
                        Err(err) => {
                            log::error!("Could not open {:?}: {}", path, err);
                            // Moved or deleted: drop it from the list.
                            target.config.recent_files.retain(|r| r.path != path);
                        }
                    }
                    self.data.recent = library_lists(&target.config).1;
                }
            }
            Message::OpenSoundFontPicker => {
                self.data.is_loading = true;
                return open_sound_font_picker(Message::SoundFontFileLoaded);
            }
            Message::SoundFontFileLoaded(font) => {
                if let Some(font) = font {
                    target.config.soundfont_path = Some(font.clone());
                    self.data.font_path = Some(font);
                }
                self.data.is_loading = false;
            }
            Message::SelectOutput(output) => {
                target.config.set_output(&output);
                self.data.selected_output = Some(output);
            }
            Message::SelectInput(input) => {
                target.config.set_input(Some(&input));
                self.data.selected_input = Some(input);
            }
            Message::WaitForNotesCheckbox(v) => {
                target.config.wait_for_notes = v;
                self.data.wait_for_notes = v;
            }
            Message::GuideNotesCheckbox(v) => {
                target.config.guide_notes = v;
                self.data.guide_notes = v;
            }
            Message::MuteDrumsCheckbox(v) => {
                target.config.mute_drums = v;
                self.data.mute_drums = v;
            }
            Message::DrumsVolumeSlider(v) => {
                target.config.drums_volume = v;
                self.data.drums_volume = v;
            }
            Message::MusicVolumeSlider(v) => {
                target.config.music_volume = v;
                self.data.music_volume = v;
            }
            Message::MetronomeVolumeSlider(v) => {
                target.config.metronome_volume = v;
                self.data.metronome_volume = v;
            }
            Message::SelectLayout(v) => {
                target.config.layout = v;
                self.data.selected_layout = v;
            }
            Message::Tick => {
                self.data.outputs = target.output_manager.borrow().outputs();
                self.data.inputs = target.input_manager.inputs();

                if self.data.selected_output.is_none() {
                    if let Some(out) = self
                        .data
                        .outputs
                        .iter()
                        .find(|output| Some(output.to_string()) == target.config.output)
                    {
                        self.data.selected_output = Some(out.clone());
                    } else {
                        self.data.selected_output = self.data.outputs.first().cloned();
                    }
                }

                if self.data.selected_input.is_none() {
                    if let Some(input) = self
                        .data
                        .inputs
                        .iter()
                        .find(|input| Some(input.to_string()) == target.config.input)
                    {
                        self.data.selected_input = Some(input.clone());
                    } else {
                        self.data.selected_input = self.data.inputs.first().cloned();
                    }
                }
            }
            Message::ExitApp => {
                target.proxy.send_event(NeothesiaEvent::GoBack);
            }
        }

        Command::none()
    }

    fn keyboard_input(&self, event: &iced_wgpu::core::keyboard::Event) -> Option<Message> {
        use iced_wgpu::core::keyboard::{
            key::{Code as KeyCode, Physical},
            Event,
        };

        if let Event::KeyPressed {
            physical_key: Physical::Code(key_code),
            repeat: false,
            ..
        } = event
        {
            match key_code {
                KeyCode::Tab => match self.current {
                    Step::Main => Some(Message::OpenMidiFilePicker),
                    Step::Settings => Some(Message::OpenSoundFontPicker),
                    _ => None,
                },
                KeyCode::KeyS => match self.current {
                    Step::Main => Some(Message::GoToPage(Step::Settings)),
                    _ => None,
                },
                KeyCode::KeyA => match self.current {
                    Step::Main => Some(Message::WaitForNotesCheckbox(!self.data.wait_for_notes)),
                    _ => None,
                },
                KeyCode::KeyD => match self.current {
                    Step::Main => Some(Message::GuideNotesCheckbox(!self.data.guide_notes)),
                    _ => None,
                },
                KeyCode::KeyL => match self.current {
                    Step::Main => Some(Message::GoToPage(Step::Library)),
                    _ => None,
                },
                KeyCode::KeyP => match self.current {
                    Step::Main => Some(Message::PadSetup),
                    _ => None,
                },
                KeyCode::Enter => match self.current {
                    Step::Exit => Some(Message::ExitApp),
                    Step::Main => Some(Message::Play),
                    _ => None,
                },
                KeyCode::Escape => Some(match self.current {
                    Step::Exit => Message::GoToPage(Step::Main),
                    Step::Main => Message::GoToPage(Step::Exit),
                    Step::Settings | Step::Library => Message::GoToPage(Step::Main),
                }),
                _ => None,
            }
        } else {
            None
        }
    }

    fn view(&self) -> Element<Message> {
        self.current.view(&self.data)
    }
}

#[derive(Debug, Clone)]
pub enum Step {
    Exit,
    Main,
    Settings,
    Library,
}

impl<'a> Step {
    fn view(&'a self, data: &'a Data) -> Element<Message> {
        if data.is_loading {
            return Self::loading(data);
        }

        match self {
            Self::Exit => Self::exit(),
            Self::Main => Self::main(data),
            Self::Settings => Self::settings(data),
            Self::Library => Self::library(data),
        }
    }

    fn loading(data: &'a Data) -> Element<'a, Message> {
        let column = col![image(data.logo_handle.clone()), text("Loading...").size(50)]
            .spacing(30)
            .align_x(Alignment::Center);

        center_x(top_padded(column)).into()
    }

    fn exit() -> Element<'a, Message> {
        let output = centered_text("Do you want to exit?").size(30);

        let select_row = row![
            neo_button("No")
                .width(Length::Fill)
                .on_press(Message::GoToPage(Step::Main)),
            neo_button("Yes")
                .width(Length::Fill)
                .on_press(Message::ExitApp),
        ]
        .spacing(5)
        .height(Length::Fixed(50.0));

        let controls = col![output, select_row]
            .align_x(Alignment::Center)
            .width(Length::Fixed(650.0))
            .spacing(30);

        center_x(controls).center_y(Length::Fill).into()
    }

    fn main(data: &'a Data) -> Element<'a, Message> {
        let buttons = col![
            neo_button("Lessons & Songs")
                .on_press(Message::GoToPage(Step::Library))
                .width(Length::Fill)
                .height(Length::Fixed(64.0)),
            neo_button("Open File")
                .on_press(Message::OpenMidiFilePicker)
                .width(Length::Fill)
                .height(Length::Fixed(64.0)),
            neo_button("Pad Setup")
                .on_press(Message::PadSetup)
                .width(Length::Fill)
                .height(Length::Fixed(64.0)),
            neo_button("Settings")
                .on_press(Message::GoToPage(Step::Settings))
                .width(Length::Fill)
                .height(Length::Fixed(64.0)),
            neo_button("Exit")
                .on_press(Message::GoToPage(Step::Exit))
                .width(Length::Fill)
                .height(Length::Fixed(64.0))
        ]
        .width(Length::Fixed(450.0))
        .spacing(10);

        let column = col![image(data.logo_handle.clone()), buttons]
            .spacing(40)
            .align_x(Alignment::Center);

        let mut content = top_padded(column);

        if let Some(err) = &data.load_error {
            content = content.push(
                container(text(format!("Couldn't open that file: {err}")).size(20))
                    .center_x(Length::Fill)
                    .padding(10),
            );
        }

        if data.midi_file.is_some() {
            let guide_notes =
                checkbox(data.guide_notes)
                    .label("Guide Notes")
                    .on_toggle(Message::GuideNotesCheckbox)
                    .style(theme::checkbox);

            let mute_drums = checkbox(data.mute_drums)
                .label("Mute Drums")
                .on_toggle(Message::MuteDrumsCheckbox)
                .style(theme::checkbox);

            let wait_for_notes = checkbox(data.wait_for_notes)
                .label("Wait For Notes")
                .on_toggle(Message::WaitForNotesCheckbox)
                .style(theme::checkbox);

            let play = neo_button("Play")
                .height(Length::Fixed(60.0))
                .width(Length::Fixed(90.0))
                .on_press(Message::Play);

            let song = text(data.midi_file.as_ref().map_or(String::new(), |m| m.name.clone()))
                .size(24)
                .align_y(Vertical::Center);

            let row = row![song, guide_notes, mute_drums, wait_for_notes, play]
                .spacing(20)
                .align_y(Alignment::Center);

            let container = container(row)
                .align_right(Length::Fill)
                .padding(Padding {
                    top: 0.0,
                    right: 10.0,
                    bottom: 10.0,
                    left: 0.0,
                });

            content = content.push(container);
        }

        center_x(content).into()
    }

    fn library(data: &'a Data) -> Element<'a, Message> {
        let item = |label: &str, best: Option<f32>, msg: Message| {
            let content = row![
                text(label.to_string()).size(22).width(Length::Fill),
                text(best_label(best)).size(18),
            ]
            .align_y(Alignment::Center)
            .padding(Padding {
                top: 0.0,
                right: 12.0,
                bottom: 0.0,
                left: 12.0,
            });
            neo_button_with(content)
                .on_press(msg)
                .width(Length::Fill)
                .height(Length::Fixed(44.0))
        };

        let mut list = col![text("Lessons").size(30)].spacing(8);
        for (i, (title, best)) in data.lessons.iter().enumerate() {
            list = list.push(item(title, *best, Message::LoadLesson(i)));
        }

        list = list.push(space().height(16));
        list = list.push(text("Recent songs").size(30));
        if data.recent.is_empty() {
            list = list.push(text("Songs you open with Open File appear here.").size(18));
        }
        for (i, (name, best, _)) in data.recent.iter().enumerate() {
            list = list.push(item(name, *best, Message::LoadRecent(i)));
        }

        let back = row![neo_button("Back")
            .on_press(Message::GoToPage(Step::Main))
            .width(Length::Fill),]
        .width(Length::Shrink)
        .height(Length::Fixed(50.0));

        let column = col![list.width(Length::Fill), back]
            .spacing(30)
            .padding(Padding {
                top: 30.0,
                right: 0.0,
                bottom: 30.0,
                left: 0.0,
            })
            .align_x(Alignment::Center);

        center_x(top_padded(column)).into()
    }

    fn settings(data: &'a Data) -> Element<'a, Message> {
        let outputs = &data.outputs;
        let selected_output = data.selected_output.clone();

        let is_synth = matches!(selected_output, Some(OutputDescriptor::Synth(_)));

        let output_list = pick_list(outputs.as_slice(), selected_output, Message::SelectOutput)
            .width(Length::Fill)
            .style(theme::pick_list)
            .menu_style(theme::menu);

        let output_title = text("Output:")
            .align_y(Vertical::Center)
            .height(Length::Fixed(30.0));

        let output_list = if is_synth {
            let btn = button(centered_text("SoundFont"))
                .width(Length::Fixed(50.0))
                .on_press(Message::OpenSoundFontPicker)
                .style(theme::button);

            row![
                output_title.width(Length::Fixed(60.0)),
                output_list.width(Length::FillPortion(3)),
                btn.width(Length::FillPortion(1))
            ]
        } else {
            row![output_title, output_list]
        }
        .spacing(10);

        let inputs = &data.inputs;
        let selected_input = data.selected_input.clone();

        let input_list = pick_list(inputs.as_slice(), selected_input, Message::SelectInput)
            .width(Length::Fill)
            .style(theme::pick_list)
            .menu_style(theme::menu);

        let input_title = text("Input:")
            .align_y(Vertical::Center)
            .height(Length::Fixed(30.0));

        let input_list = row![
            input_title.width(Length::Fixed(60.0)),
            input_list.width(Length::FillPortion(3)),
        ]
        .spacing(10);

        let selected_layout = Some(data.selected_layout);
        let layout_list = pick_list(data.layouts.as_slice(), selected_layout, Message::SelectLayout)
            .width(Length::Fill)
            .style(theme::pick_list)
            .menu_style(theme::menu);

        let layout_title = text("Layout:")
            .align_y(Vertical::Center)
            .height(Length::Fixed(30.0));

        let layout_list = row![
            layout_title.width(Length::Fixed(60.0)),
            layout_list.width(Length::FillPortion(3)),
        ]
        .spacing(10);

        let metronome_volume_title = text("Metronome:")
            .align_y(Vertical::Center)
            .height(Length::Fixed(30.0));

        let metronome_volume =
            slider(0..=127, data.metronome_volume, Message::MetronomeVolumeSlider)
            .width(Length::Fill)
            .style(theme::slider);

        let metronome_volume_list = row![
            metronome_volume_title.width(Length::Fixed(120.0)),
            metronome_volume.width(Length::FillPortion(3))
        ]
        .spacing(10);

        let drums_volume_title = text("Drums:")
            .align_y(Vertical::Center)
            .height(Length::Fixed(30.0));

        let drums_volume =
            slider(0..=127, data.drums_volume, Message::DrumsVolumeSlider)
            .width(Length::Fill)
            .style(theme::slider);

        let drums_volume_list = row![
            drums_volume_title.width(Length::Fixed(120.0)),
            drums_volume.width(Length::FillPortion(3))
        ]
        .spacing(10);

        let music_volume_title = text("Music:")
            .align_y(Vertical::Center)
            .height(Length::Fixed(30.0));

        let music_volume = slider(0..=127, data.music_volume, Message::MusicVolumeSlider)
            .width(Length::Fill)
            .style(theme::slider);

        let music_volume_list = row![
            music_volume_title.width(Length::Fixed(120.0)),
            music_volume.width(Length::FillPortion(3))
        ]
        .spacing(10);

        let buttons = row![neo_button("Back")
            .on_press(Message::GoToPage(Step::Main))
            .width(Length::Fill),]
        .width(Length::Shrink)
        .height(Length::Fixed(50.0));

        let column = col![
            image(data.logo_handle.clone()),
            col![
                output_list,
                input_list,
                layout_list,
                drums_volume_list,
                music_volume_list,
                metronome_volume_list,
            ]
            .spacing(10),
            buttons
        ]
        .spacing(40)
        .align_x(Alignment::Center);

        center_x(top_padded(column)).into()
    }
}

fn centered_text<'a>(label: impl ToString) -> iced_widget::Text<'a, Theme, Renderer> {
    text(label.to_string())
        .align_x(Horizontal::Center)
        .align_y(Vertical::Center)
}

fn top_padded<'a, MSG: 'a>(
    content: impl Into<Element<'a, MSG>>,
) -> iced_widget::Column<'a, MSG, Theme, Renderer> {
    let spacer = space().height(Length::FillPortion(1));
    // Scrollable so the menu still fits on small/laptop screens (issue #16),
    // with the content kept centred and at a readable width.
    let content = container(content).max_width(650);
    let content = container(content).center_x(Length::Fill);
    let content = scrollable(content).height(Length::FillPortion(7));

    col![spacer, content]
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
}

fn center_x<'a, MSG: 'a>(
    content: impl Into<Element<'a, MSG>>,
) -> iced_widget::Container<'a, MSG, Theme, Renderer> {
    container(content).height(Length::Fill).center_x(Length::Fill)
}

fn open_midi_file_picker(
    f: impl FnOnce(Option<Result<lib_midi::Midi, String>>) -> Message + 'static + Send,
) -> Command<Message> where
{
    Command::perform(
        async {
            let file = rfd::AsyncFileDialog::new()
                .add_filter(
                    "Songs (MIDI, Guitar Pro)",
                    &["mid", "midi", "gp", "gp3", "gp4", "gp5", "gpx"],
                )
                .add_filter("MIDI", &["mid", "midi"])
                .add_filter("Guitar Pro", &["gp", "gp3", "gp4", "gp5", "gpx"])
                .pick_file()
                .await;

            if let Some(file) = file {
                log::info!("File path = {:?}", file.path());

                let thread = async_thread::Builder::new()
                    .name("midi-loader".into())
                    .spawn(move || {
                        let midi = lib_midi::Midi::new(file.path());

                        if let Err(e) = &midi {
                            log::error!("{}", e);
                        }

                        midi
                    });

                match thread {
                    Ok(thread) => Some(
                        thread
                            .join()
                            .await
                            .unwrap_or_else(|_| Err("The file could not be read".to_string())),
                    ),
                    Err(e) => Some(Err(e.to_string())),
                }
            } else {
                log::info!("User canceled dialog");
                None
            }
        },
        f,
    )
}

fn open_sound_font_picker(
    f: impl FnOnce(Option<PathBuf>) -> Message + 'static + Send,
) -> Command<Message> where
{
    Command::perform(
        async {
            let file = rfd::AsyncFileDialog::new()
                .add_filter("SoundFont2", &["sf2"])
                .pick_file()
                .await;

            if let Some(file) = file.as_ref() {
                log::info!("Font path = {:?}", file.path());
            } else {
                log::info!("User canceled dialog");
            }

            file.map(|f| f.path().to_owned())
        },
        f,
    )
}
