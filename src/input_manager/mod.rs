use std::time::Duration;

use lib_midi::MidiEvent;
use midly::{live::LiveEvent, MidiMessage};

use crate::{EventLoopProxy, NeothesiaEvent};

pub struct InputManager {
    /// `None` if the OS MIDI subsystem couldn't be opened (e.g. no ALSA sequencer).
    input: Option<midi_io::MidiInputManager>,
    tx: EventLoopProxy,
    current_connection: Option<midi_io::MidiInputConnection>,
}

impl InputManager {
    pub fn new(tx: EventLoopProxy) -> Self {
        let input = match midi_io::MidiInputManager::new() {
            Ok(input) => Some(input),
            Err(err) => {
                log::error!("MIDI input unavailable: {:?}", err);
                None
            }
        };
        Self {
            input,
            tx,
            current_connection: None,
        }
    }

    pub fn inputs(&self) -> Vec<midi_io::MidiInputPort> {
        self.input.as_ref().map(|i| i.inputs()).unwrap_or_default()
    }

    pub fn connect_input(&mut self, port: midi_io::MidiInputPort) {
        let tx = self.tx.clone();
        self.current_connection = midi_io::MidiInputManager::connect_input(port, move |message| {
            let Ok(event) = LiveEvent::parse(message) else {
                log::warn!("ignoring unparsable MIDI message {:?}", message);
                return;
            };
            match &event {
                LiveEvent::Midi { channel: _, message } => match message {
                    MidiMessage::NoteOn { key: _, vel: _ } => {
                        let event = MidiEvent {
                            channel: 9,
                            message: *message,
                            delta: 0,
                            timestamp: Duration::ZERO,
                            track_id: 0,
                        };
                        tx.proxy.send_event(NeothesiaEvent::MidiInput(event)).unwrap();
                    }
                    MidiMessage::NoteOff { key: _, vel: _ } => {
                        let event = MidiEvent {
                            channel: 9,
                            message: *message,
                            delta: 0,
                            timestamp: Duration::ZERO,
                            track_id: 0,
                        };
                        tx.proxy.send_event(NeothesiaEvent::MidiInput(event)).unwrap();
                    }
                    _ => {}
                },
                _ => {}
            }
        });
    }
}
