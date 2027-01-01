#![forbid(unsafe_code)]
mod audio;
mod audio_health;
mod editor;
mod input;
mod meter;
mod midi;
mod patch_io;
use editor::{Editor, MESH_CAPACITY, Mesh, Point};
use signalweft_dsp::{
    plan::RenderPlan,
    rack::{Cable, ModuleKind, Port, Rack},
};
use std::{error::Error, sync::Arc};
use winit::{
    application::ApplicationHandler,
    dpi::{LogicalSize, PhysicalSize},
    event::{ElementState, MouseButton, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy},
    keyboard::{Key, ModifiersState, NamedKey},
    window::{Window, WindowId},
};
type Result<T> = std::result::Result<T, Box<dyn Error>>;
fn starter_rack() -> Rack {
    let mut rack = Rack::default();
    let source = rack.add(ModuleKind::Sine).expect("bounded starter rack");
    let out = rack
        .add(ModuleKind::StereoOutput)
        .expect("bounded starter rack");
    for index in 0..2 {
        rack.connect(Cable {
            source: Port {
                node: source,
                index: 0,
            },
            destination: Port { node: out, index },
        })
        .expect("valid starter cable");
    }
    rack
}
fn pipeline(device: &wgpu::Device, format: wgpu::TextureFormat) -> wgpu::RenderPipeline {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Original rack shell"),
        source: wgpu::ShaderSource::Wgsl(include_str!("rack.wgsl").into()),
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Rack renderer"),
        layout: None,
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs"),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: 20,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![0=>Float32x2,1=>Float32x3],
            })],
            compilation_options: Default::default(),
        },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs"),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: Default::default(),
        }),
        multiview_mask: None,
        cache: None,
    })
}
fn draw(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    pipeline: &wgpu::RenderPipeline,
    view: &wgpu::TextureView,
    buffer: &wgpu::Buffer,
    mesh: &Mesh,
) {
    queue.write_buffer(buffer, 0, &mesh.bytes);
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("Rack frame"),
    });
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Rack frame"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(pipeline);
        pass.set_vertex_buffer(0, buffer.slice(..));
        pass.draw(0..(mesh.bytes.len() / 20) as u32, 0..1);
    }
    queue.submit([encoder.finish()]);
}
fn vertex_buffer(device: &wgpu::Device) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Rack vertices"),
        size: MESH_CAPACITY,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}
struct Graphics {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    pipeline: wgpu::RenderPipeline,
    size: PhysicalSize<u32>,
    mesh: Mesh,
    vertex_buffer: wgpu::Buffer,
}
impl Graphics {
    async fn new(window: Arc<Window>, loop_: &ActiveEventLoop) -> Result<Self> {
        let instance =
            wgpu::Instance::new(wgpu::InstanceDescriptor::new_with_display_handle_from_env(
                Box::new(loop_.owned_display_handle()),
            ));
        let surface = instance.create_surface(window.clone())?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                compatible_surface: Some(&surface),
                ..Default::default()
            })
            .await?;
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor::default())
            .await?;
        let size = window.inner_size();
        let config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .ok_or("no compatible surface format")?;
        surface.configure(&device, &config);
        let pipeline = pipeline(&device, config.format);
        let vertex_buffer = vertex_buffer(&device);
        Ok(Self {
            window,
            surface,
            device,
            queue,
            config,
            pipeline,
            size,
            mesh: Mesh::new(),
            vertex_buffer,
        })
    }
    fn resize(&mut self, size: PhysicalSize<u32>) {
        self.size = size;
        if size.width == 0 || size.height == 0 {
            return;
        }
        self.config.width = size.width;
        self.config.height = size.height;
        self.surface.configure(&self.device, &self.config);
        self.window.request_redraw();
    }
    fn redraw(
        &mut self,
        editor: &Editor,
        audio: bool,
        meter: Option<signalweft_dsp::meter::MeterReading>,
    ) -> Result<()> {
        if self.size.width == 0 || self.size.height == 0 {
            return Ok(());
        }
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t)
            | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
            wgpu::CurrentSurfaceTexture::Outdated => {
                self.surface.configure(&self.device, &self.config);
                self.window.request_redraw();
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                return Ok(());
            }
            _ => return Err("surface lost or invalid; restart the desktop application".into()),
        };
        let view = frame.texture.create_view(&Default::default());
        self.mesh.build(editor, audio, meter);
        draw(
            &self.device,
            &self.queue,
            &self.pipeline,
            &view,
            &self.vertex_buffer,
            &self.mesh,
        );
        self.queue.present(frame);
        Ok(())
    }
}
enum UserEvent {
    AudioFailed(u64),
}
struct App {
    graphics: Option<Graphics>,
    error: Option<String>,
    audio: Option<audio::AudioOutput>,
    proxy: EventLoopProxy<UserEvent>,
    audio_generation: u64,
    midi: Option<midi::MidiLease>,
    midi_port: Option<usize>,
    midi_choice: Option<midi::PortChoice>,
    audio_buffer: Option<u32>,
    editor: Editor,
    output_patch: Option<std::path::PathBuf>,
    input_patch: Option<std::path::PathBuf>,
    cursor: Point,
    modifiers: ModifiersState,
    last_meter_draw: std::time::Instant,
    last_processor_title: std::time::Instant,
}
impl App {
    fn finish_audio_fault(&mut self) {
        let Some(audio) = self.audio.as_ref() else {
            return;
        };
        let Some(fault) = audio.fault() else {
            return;
        };
        let title = fault.retry_title(audio.input_enabled(), self.midi.is_some());
        self.audio_generation = self.audio_generation.wrapping_add(1);
        self.audio = None;
        self.midi = None;
        if let Some(g) = self.graphics.as_ref() {
            g.window.set_title(&title);
            g.window.request_redraw();
        }
    }
}
impl ApplicationHandler<UserEvent> for App {
    fn user_event(&mut self, _loop_: &ActiveEventLoop, event: UserEvent) {
        match event {
            UserEvent::AudioFailed(generation) if generation == self.audio_generation => {
                self.finish_audio_fault();
            }
            _ => {}
        }
    }
    fn resumed(&mut self, loop_: &ActiveEventLoop) {
        if self.graphics.is_some() {
            return;
        }
        let result = (|| -> Result<Graphics> {
            let window = Arc::new(
                loop_.create_window(
                    Window::default_attributes()
                        .with_title("Signalweft • Space: audio • M: MIDI • N: input • B: buffer")
                        .with_inner_size(LogicalSize::new(1000, 650)),
                )?,
            );
            pollster::block_on(Graphics::new(window, loop_))
        })();
        match result {
            Ok(g) => {
                g.window.request_redraw();
                self.graphics = Some(g);
            }
            Err(e) => {
                self.error = Some(e.to_string());
                loop_.exit();
            }
        }
    }
    fn window_event(&mut self, loop_: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(g) = self.graphics.as_mut() else {
            return;
        };
        if g.window.id() != id {
            return;
        }
        match event {
            WindowEvent::CloseRequested => loop_.exit(),
            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed && self.editor.catalog_search =>
            {
                match event.logical_key {
                    Key::Named(NamedKey::Escape) => {
                        self.editor.edit_catalog_query("", false, true);
                        self.editor.catalog_search = false;
                    }
                    Key::Named(NamedKey::Enter) | Key::Named(NamedKey::F3) => {
                        self.editor.catalog_search = false
                    }
                    Key::Named(NamedKey::Backspace) => {
                        self.editor.edit_catalog_query("", true, false)
                    }
                    Key::Named(NamedKey::Space) => {
                        self.editor.edit_catalog_query(" ", false, false)
                    }
                    Key::Character(ref text) => {
                        self.editor.edit_catalog_query(text.as_str(), false, false)
                    }
                    _ => {}
                }
                g.window.request_redraw();
            }
            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed
                    && !event.repeat
                    && event.logical_key == Key::Named(NamedKey::F3) =>
            {
                self.editor.catalog_search = true;
                self.editor.status = "TYPE CATALOG SEARCH - ENTER FINISHES, ESC CLEARS".into();
                g.window.request_redraw();
            }

            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed
                    && event.logical_key == Key::Named(NamedKey::Escape) =>
            {
                loop_.exit()
            }
            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed
                    && !event.repeat
                    && event.logical_key == Key::Named(NamedKey::Space) =>
            {
                if self.audio.is_some() {
                    self.audio_generation = self.audio_generation.wrapping_add(1);
                    self.audio = None;
                    self.midi = None;
                    g.window
                        .set_title("Signalweft • Space: audio • M: MIDI • N: input • B: buffer");
                    g.window.request_redraw();
                } else {
                    self.audio_generation = self.audio_generation.wrapping_add(1);
                    let generation = self.audio_generation;
                    let proxy = self.proxy.clone();
                    match audio::AudioOutput::start(&self.editor, self.audio_buffer, move || {
                        let _ = proxy.send_event(UserEvent::AudioFailed(generation));
                    }) {
                        Ok(output) => {
                            g.window.set_title(&format!(
                                "Signalweft • {} • Space to stop",
                                output.description
                            ));
                            self.audio = Some(output);
                            g.window.request_redraw();
                        }
                        Err(error) => {
                            g.window
                                .set_title(&format!("Signalweft • audio unavailable: {error}"));
                        }
                    }
                }
            }
            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed
                    && !event.repeat
                    && event.logical_key == Key::Character("n".into()) =>
            {
                self.audio_generation = self.audio_generation.wrapping_add(1);
                let was_input = self
                    .audio
                    .as_ref()
                    .is_some_and(audio::AudioOutput::input_enabled);
                self.audio = None;
                self.midi = None;
                if was_input {
                    g.window.set_title("Signalweft • input off • N to enable");
                } else {
                    let generation = self.audio_generation;
                    let proxy = self.proxy.clone();
                    match audio::AudioOutput::start_input(
                        &self.editor,
                        self.audio_buffer,
                        move || {
                            let _ = proxy.send_event(UserEvent::AudioFailed(generation));
                        },
                    ) {
                        Ok(output) => {
                            g.window.set_title(&format!(
                                "Signalweft • {} • V to listen, N to stop",
                                output.description
                            ));
                            self.audio = Some(output);
                        }
                        Err(error) => g.window.set_title(&format!(
                            "Signalweft • input unavailable or permission denied: {error}"
                        )),
                    }
                }
                g.window.request_redraw();
            }
            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed
                    && !event.repeat
                    && event.logical_key == Key::Character("v".into()) =>
            {
                if let Some(audible) = self
                    .audio
                    .as_ref()
                    .and_then(audio::AudioOutput::toggle_input_monitor)
                {
                    g.window.set_title(if audible {
                        "Signalweft • input monitoring ON • V to mute, N to stop"
                    } else {
                        "Signalweft • input monitoring muted • V to listen, N to stop"
                    });
                    g.window.request_redraw();
                }
            }
            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed
                    && !event.repeat
                    && event.logical_key == Key::Character("b".into()) =>
            {
                if self.audio.is_some() {
                    g.window
                        .set_title("Signalweft • stop audio before changing buffer preference");
                } else {
                    self.audio_buffer = next_buffer(self.audio_buffer);
                    g.window.set_title(&format!(
                        "Signalweft • preferred buffer {} • B cycle • Space to start",
                        self.audio_buffer
                            .map_or("host default".into(), |v| format!("{v} frames"))
                    ));
                }
                g.window.request_redraw();
            }
            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed
                    && !event.repeat
                    && event.logical_key == Key::Character("p".into()) =>
            {
                if self.audio.is_some() {
                    g.window
                        .set_title("Signalweft • stop audio before selecting MIDI input");
                } else {
                    match midi::MidiLease::choices()
                        .and_then(|ports| midi::next_choice(&ports, self.midi_choice.as_ref()))
                    {
                        Ok(choice) => {
                            g.window.set_title(&format!(
                                "Signalweft • MIDI selected: {} • P cycle, M connect",
                                choice.title()
                            ));
                            self.midi_choice = Some(choice);
                            self.midi_port = None;
                        }
                        Err(error) => g.window.set_title(&format!(
                            "Signalweft • MIDI selection unavailable: {error}"
                        )),
                    }
                }
                g.window.request_redraw();
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                self.modifiers = modifiers.state();
            }
            WindowEvent::Focused(false) => {
                self.modifiers = ModifiersState::empty();
                self.editor.cancel_pointer();
                self.editor.cancel_pending();
                self.audio_generation = self.audio_generation.wrapping_add(1);
                self.audio = None;
                self.midi = None;
                g.window
                    .set_title("Signalweft • Space: audio • M: MIDI • N: input • B: buffer");
                g.window.request_redraw();
            }
            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed
                    && !event.repeat
                    && event.logical_key == Key::Character("m".into()) =>
            {
                self.audio_generation = self.audio_generation.wrapping_add(1);
                let was_midi = self.midi.is_some();
                self.audio = None;
                self.midi = None;
                if was_midi {
                    g.window.set_title("Signalweft • MIDI off • M to enable");
                } else {
                    let generation = self.audio_generation;
                    let proxy = self.proxy.clone();
                    let result = (|| -> Result<_> {
                        let rack = &self.editor.rack;
                        let target = self
                            .editor
                            .selected
                            .filter(|id| rack.kind(*id) == Some(ModuleKind::PolySynth))
                            .or_else(|| {
                                rack.nodes()
                                    .find(|(_, k)| *k == ModuleKind::PolySynth)
                                    .map(|(id, _)| id)
                            })
                            .ok_or("Add a polyphonic voice bank first")?;
                        let (lease, reader) =
                            midi::MidiLease::open(self.midi_choice.as_ref(), self.midi_port)?;
                        let audio = audio::AudioOutput::start_routed(
                            &self.editor,
                            Some((reader, target)),
                            self.audio_buffer,
                            move || {
                                let _ = proxy.send_event(UserEvent::AudioFailed(generation));
                            },
                        )?;
                        Ok((lease, audio))
                    })();
                    match result {
                        Ok((lease, audio)) => {
                            g.window.set_title(&format!(
                                "Signalweft • MIDI {} • M to stop",
                                lease.choice.title()
                            ));
                            self.midi_choice = Some(lease.choice.clone());
                            self.midi_port = None;
                            self.midi = Some(lease);
                            self.audio = Some(audio);
                            g.window.request_redraw();
                        }
                        Err(error) => g
                            .window
                            .set_title(&format!("Signalweft • MIDI unavailable: {error}")),
                    }
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor = Point::new(
                    position.x as f32 / g.size.width.max(1) as f32 * editor::W,
                    position.y as f32 / g.size.height.max(1) as f32 * editor::H,
                );
                if self.editor.drag(self.cursor) {
                    g.window.request_redraw();
                }
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } => {
                if state == ElementState::Pressed {
                    if self.editor.press(self.cursor) {
                        self.audio_generation = self.audio_generation.wrapping_add(1);
                        self.audio = None;
                        self.midi = None;
                    }
                } else {
                    self.editor.cancel_pointer();
                }
                g.window.request_redraw();
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                let changed = match event.logical_key {
                    Key::Named(NamedKey::Tab) => {
                        self.editor.cycle(self.modifiers.shift_key());
                        false
                    }
                    Key::Named(NamedKey::Home) => {
                        self.editor.select_edge(false);
                        false
                    }
                    Key::Named(NamedKey::End) => {
                        self.editor.select_edge(true);
                        false
                    }
                    Key::Named(NamedKey::F7) if !event.repeat => {
                        if self.audio.is_some() {
                            self.editor.status = "STOP AUDIO TO INSPECT TIMELINE".into();
                        } else {
                            self.editor.inspect_timeline();
                        }
                        false
                    }
                    Key::Named(NamedKey::F6) if !event.repeat => {
                        if self.modifiers.shift_key() {
                            if self.audio.is_some() {
                                self.editor.status = "STOP AUDIO TO APPLY LAYOUT".into();
                                false
                            } else {
                                self.editor.apply_layout()
                            }
                        } else {
                            self.editor.preview_layout();
                            false
                        }
                    }
                    Key::Named(NamedKey::F5) if !event.repeat => {
                        if self.audio.is_some() {
                            self.editor.status = "STOP AUDIO BEFORE RELOADING".into();
                        } else if let Some(path) = &self.input_patch {
                            self.editor.status = match patch_io::reload_editor(
                                &mut self.editor,
                                path,
                                self.modifiers.shift_key(),
                            ) {
                                Ok(()) => "PATCH RELOADED - AUDIO OFF".into(),
                                Err(e) => e.to_string(),
                            };
                        } else {
                            self.editor.status = "NO EXPLICIT INPUT PATCH".into();
                        }
                        false
                    }
                    Key::Named(NamedKey::F1) => {
                        self.editor.status="Tab/Shift-Tab select, Home/End first/last, arrows move, I/O sockets, C connect, X cancel, L stereo, S save to new file, Ctrl Z/Y undo/redo, Delete remove, Backspace disconnect".into();
                        false
                    }
                    Key::Named(NamedKey::ArrowLeft) if self.modifiers.alt_key() => {
                        self.editor.pan(-160., 0.);
                        false
                    }
                    Key::Named(NamedKey::ArrowLeft) => {
                        self.editor.move_selected(-10., 0.);
                        false
                    }
                    Key::Named(NamedKey::ArrowRight) if self.modifiers.alt_key() => {
                        self.editor.pan(160., 0.);
                        false
                    }
                    Key::Named(NamedKey::ArrowRight) => {
                        self.editor.move_selected(10., 0.);
                        false
                    }
                    Key::Named(NamedKey::ArrowUp) if self.modifiers.alt_key() => {
                        self.editor.pan(0., -160.);
                        false
                    }
                    Key::Named(NamedKey::ArrowUp) => {
                        self.editor.move_selected(0., -10.);
                        false
                    }
                    Key::Named(NamedKey::ArrowDown) if self.modifiers.alt_key() => {
                        self.editor.pan(0., 160.);
                        false
                    }
                    Key::Named(NamedKey::ArrowDown) => {
                        self.editor.move_selected(0., 10.);
                        false
                    }
                    Key::Named(NamedKey::Delete) if !event.repeat => self.editor.remove_selected(),
                    Key::Named(NamedKey::Backspace) if !event.repeat => {
                        self.editor.disconnect_selected()
                    }
                    Key::Character(ref key) if key.as_str() == "[" => {
                        self.editor.choose(-1);
                        false
                    }
                    Key::Character(ref key) if key.as_str() == "]" => {
                        self.editor.choose(1);
                        false
                    }
                    Key::Character(ref key)
                        if !event.repeat && key.as_str().eq_ignore_ascii_case("a") =>
                    {
                        self.editor.add()
                    }
                    Key::Character(ref key)
                        if !event.repeat && key.as_str().eq_ignore_ascii_case("c") =>
                    {
                        self.editor.connect_key()
                    }
                    Key::Character(ref key) if key.as_str().eq_ignore_ascii_case("i") => {
                        self.editor.cycle_socket(false);
                        false
                    }
                    Key::Character(ref key) if key.as_str().eq_ignore_ascii_case("o") => {
                        self.editor.cycle_socket(true);
                        false
                    }
                    Key::Character(ref key) if key.as_str().eq_ignore_ascii_case("l") => {
                        if !event.repeat {
                            self.editor.toggle_stereo_link();
                        }
                        false
                    }
                    Key::Character(ref key)
                        if !event.repeat && key.as_str().eq_ignore_ascii_case("k") =>
                    {
                        if self.audio.is_some() {
                            self.editor.status = "STOP AUDIO TO INSPECT PATH".into();
                        } else {
                            self.editor.inspect_buffering(self.editor.buffering_rate);
                        }
                        false
                    }
                    Key::Character(ref key)
                        if !event.repeat && key.as_str().eq_ignore_ascii_case("j") =>
                    {
                        if self.audio.is_some() {
                            self.editor.status = "STOP AUDIO TO CHANGE PATH REFERENCE".into();
                        } else {
                            self.editor.cycle_buffering_rate();
                        }
                        false
                    }
                    Key::Character(ref key)
                        if !event.repeat && key.as_str().eq_ignore_ascii_case("s") =>
                    {
                        if self.audio.is_some() {
                            self.editor.status = "STOP AUDIO BEFORE SAVING".into();
                        } else if let Some(path) = &self.output_patch {
                            let result = if self.modifiers.shift_key() {
                                patch_io::save_revision(path, &self.editor)
                            } else {
                                patch_io::save_new(path, &self.editor).map(|_| path.clone())
                            };
                            self.editor.status = match result {
                                Ok(saved) => {
                                    self.input_patch = Some(saved);
                                    self.editor.mark_clean();
                                    "PATCH SAVED TO NEW FILE".into()
                                }
                                Err(e) => format!("SAVE REJECTED: {e}; SHIFT+S NEW REVISION"),
                            };
                        } else {
                            self.editor.status = "SET AN EXPLICIT --output-patch NEW_PATH".into();
                        }
                        false
                    }
                    Key::Character(ref key)
                        if !event.repeat && key.as_str().eq_ignore_ascii_case("u") =>
                    {
                        self.editor.cycle_control();
                        false
                    }
                    Key::Character(ref key)
                        if !event.repeat && matches!(key.as_str(), "+" | "=" | "-" | "0") =>
                    {
                        if self.audio.is_some() {
                            self.editor.status = "STOP AUDIO BEFORE CHANGING CONTROL".into();
                            false
                        } else {
                            self.editor.adjust_control(
                                if key.as_str() == "-" { -1 } else { 1 },
                                key.as_str() == "0",
                            )
                        }
                    }
                    Key::Character(ref key)
                        if !event.repeat
                            && (self.modifiers.control_key() || self.modifiers.super_key())
                            && (key.as_str().eq_ignore_ascii_case("y")
                                || (key.as_str().eq_ignore_ascii_case("z")
                                    && self.modifiers.shift_key())) =>
                    {
                        self.editor.redo()
                    }
                    Key::Character(ref key)
                        if !event.repeat
                            && key.as_str().eq_ignore_ascii_case("z")
                            && (self.modifiers.control_key() || self.modifiers.super_key()) =>
                    {
                        self.editor.undo()
                    }
                    Key::Character(ref key) if key.as_str().eq_ignore_ascii_case("x") => {
                        self.editor.cancel_pending();
                        false
                    }
                    _ => false,
                };
                if changed {
                    self.audio_generation = self.audio_generation.wrapping_add(1);
                    self.audio = None;
                    self.midi = None;
                    g.window
                        .set_title(&format!("Signalweft • {} • audio off", self.editor.status));
                } else {
                    g.window.set_title(&format!(
                        "Signalweft • {} • {} • audio {}",
                        self.editor.status,
                        self.editor.focus_description(),
                        if self.audio.is_some() { "on" } else { "off" }
                    ));
                }
                g.window.request_redraw();
            }
            WindowEvent::Resized(size) => g.resize(size),
            WindowEvent::RedrawRequested => {
                if let Err(e) = g.redraw(
                    &self.editor,
                    self.audio.is_some(),
                    self.audio.as_ref().and_then(audio::AudioOutput::meter),
                ) {
                    self.error = Some(e.to_string());
                    loop_.exit();
                }
            }
            _ => {}
        }
    }
    fn about_to_wait(&mut self, loop_: &ActiveEventLoop) {
        self.finish_audio_fault();
        loop_.set_control_flow(if self.audio.is_some() {
            let now = std::time::Instant::now();
            let interval = std::time::Duration::from_millis(50);
            if now.duration_since(self.last_processor_title) >= std::time::Duration::from_secs(1) {
                self.last_processor_title = now;
                if let Some(g) = self.graphics.as_ref()
                    && let Some(m) = self
                        .audio
                        .as_ref()
                        .and_then(audio::AudioOutput::processor_metrics)
                {
                    g.window.set_title(&format!(
                        "Signalweft • {} • {} • {} • {} frames / {} blocks • {}–{} actual frames/block • load {:.1}%",
                        self.audio.as_ref().map_or("audio on",|a|if a.input_enabled(){if a.input_monitor(){"input monitoring ON (V mute)"}else{"input muted (V listen)"}}else{"audio on"}),
                        self.editor.focus_description(),
                        self.audio.as_ref().map_or("",|a|a.buffer_description.as_str()),
                        m.frames, m.blocks, m.min_block_frames, m.max_block_frames,
                        if m.timed_budget_ns>0 {100.0*m.elapsed_ns as f64/m.timed_budget_ns as f64}else{0.0}
                    ));
                }
            }
            if now.duration_since(self.last_meter_draw) >= interval {
                self.last_meter_draw = now;
                if let Some(g) = self.graphics.as_ref() {
                    g.window.request_redraw();
                }
            }
            ControlFlow::WaitUntil(self.last_meter_draw + interval)
        } else {
            ControlFlow::Wait
        });
    }
}
fn render_probe(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    editor: &Editor,
    meter: Option<signalweft_dsp::meter::MeterReading>,
) -> Result<Vec<u8>> {
    render_probe_size(device, queue, editor, meter, 256, 160)
}
fn render_probe_size(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    editor: &Editor,
    meter: Option<signalweft_dsp::meter::MeterReading>,
    width: u32,
    height: u32,
) -> Result<Vec<u8>> {
    if !matches!((width, height), (128, 80) | (256, 160) | (512, 320)) {
        return Err("Unsupported diagnostic texture size".into());
    }
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Headless rack"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let mut mesh = Mesh::new();
    mesh.build(editor, meter.is_some(), meter);
    draw(
        device,
        queue,
        &pipeline(device, format),
        &texture.create_view(&Default::default()),
        &vertex_buffer(device),
        &mesh,
    );

    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Headless readback"),
        size: u64::from(width) * u64::from(height) * 4,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    queue.submit([encoder.finish()]);
    let slice = buffer.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |v| {
        let _ = tx.send(v);
    });
    device.poll(wgpu::PollType::wait_indefinitely())?;
    rx.recv()??;
    let map = slice.get_mapped_range()?;
    Ok(map.to_vec())
}
// Explicit headless workload; no window, audio, or MIDI device is opened.
#[cfg(target_os = "linux")]
fn own_cpu_ticks() -> Option<u64> {
    let text = std::fs::read_to_string("/proc/self/stat").ok()?;
    let suffix = text.rsplit_once(')')?.1;
    let fields = suffix.split_whitespace().collect::<Vec<_>>();
    fields
        .get(11)?
        .parse::<u64>()
        .ok()?
        .checked_add(fields.get(12)?.parse::<u64>().ok()?)
}
#[cfg(not(target_os = "linux"))]
fn own_cpu_ticks() -> Option<u64> {
    None
}
async fn bench_headless() -> Result<()> {
    use std::time::{Duration, Instant};
    let setup = Instant::now();
    let instance =
        wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions::default())
        .await?;
    let (device, queue) = adapter
        .request_device(&wgpu::DeviceDescriptor::default())
        .await?;
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Headless frame benchmark"),
        size: wgpu::Extent3d {
            width: 256,
            height: 160,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let view = texture.create_view(&Default::default());
    let pipeline = pipeline(&device, format);
    let buffer = vertex_buffer(&device);
    let mut editor = Editor::default();
    let mut mesh = Mesh::new();
    mesh.build(&editor, false, None);
    for _ in 0..8 {
        draw(&device, &queue, &pipeline, &view, &buffer, &mesh);
        device.poll(wgpu::PollType::wait_indefinitely())?;
    }
    println!(
        "headless setup ms {:.3}, backend {:?}",
        setup.elapsed().as_secs_f64() * 1000.,
        adapter.get_info().backend
    );
    let start = Instant::now();
    let before = own_cpu_ticks();
    std::thread::sleep(Duration::from_millis(1000));
    let after = own_cpu_ticks();
    println!(
        "headless idle wall ms {:.3}, own CPU ticks {:?}",
        start.elapsed().as_secs_f64() * 1000.,
        after.zip(before).and_then(|(a, b)| a.checked_sub(b))
    );
    let mut elapsed = [0.; 120];
    for (i, time) in elapsed.iter_mut().enumerate() {
        let begin = Instant::now();
        // Alternating selection keeps the mesh workload representative of editing.
        editor.selected = Some(editor.portable.ids[&(if i % 2 == 0 { 1 } else { 2 })]);
        mesh.build(&editor, false, None);
        draw(&device, &queue, &pipeline, &view, &buffer, &mesh);
        device.poll(wgpu::PollType::wait_indefinitely())?;
        *time = begin.elapsed().as_secs_f64() * 1000.;
    }
    elapsed.sort_by(f64::total_cmp);
    println!(
        "headless completed frame ms p50 {:.3} p95 {:.3} p99 {:.3} max {:.3}; no devices opened",
        elapsed[59], elapsed[113], elapsed[118], elapsed[119]
    );
    Ok(())
}

async fn verify_render() -> Result<()> {
    let instance =
        wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions::default())
        .await?;
    let (device, queue) = adapter
        .request_device(&wgpu::DeviceDescriptor::default())
        .await?;
    let mut editor = Editor::default();
    let map = render_probe(&device, &queue, &editor, None)?;
    editor.add();
    let edited = render_probe(&device, &queue, &editor, None)?;
    if map == edited {
        return Err("edited GPU image did not change".into());
    }
    let meter = signalweft_dsp::meter::MeterReading {
        frames: 2048,
        peak: [1.2, 0.5],
        rms: [0.7, 0.2],
        clipped: [12, 0],
    };
    let metered = render_probe(&device, &queue, &editor, Some(meter))?;
    if metered == edited
        || !metered
            .as_chunks::<4>()
            .0
            .iter()
            .any(|p| p[0] > 200 && p[1] < 90 && p[2] < 90)
    {
        return Err("meter clipping indicator not rendered".into());
    }
    let distinct = map
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| [p[0], p[1], p[2], p[3]])
        .collect::<std::collections::BTreeSet<_>>()
        .len();
    let matches = |x: usize, y: usize, expected: [u8; 3]| {
        let offset = (y * 256 + x) * 4;
        map[offset..offset + 3]
            .iter()
            .zip(expected)
            .all(|(value, expected)| value.abs_diff(expected) <= 1)
    };
    if distinct < 6
        || !map.as_chunks::<4>().0.iter().all(|p| p[3] == 255)
        || !matches(128, 8, [20, 33, 36])
        || !matches(85, 48, [43, 61, 61])
        || !matches(240, 120, [11, 17, 19])
    {
        return Err("rack readback did not contain expected opaque colors".into());
    }
    for (width, height) in [(128, 80), (512, 320)] {
        let mut preview = Editor::default();
        let before = render_probe_size(&device, &queue, &preview, None, width, height)?;
        preview.select_edge(false);
        let selected = render_probe_size(&device, &queue, &preview, None, width, height)?;
        preview.select_edge(true);
        let next = render_probe_size(&device, &queue, &preview, None, width, height)?;
        if before.len() != width as usize * height as usize * 4
            || before.as_chunks::<4>().0.iter().any(|p| p[3] != 255)
            || selected == next
            || selected
                .as_chunks::<4>()
                .0
                .iter()
                .map(|p| [p[0], p[1], p[2]])
                .collect::<std::collections::BTreeSet<_>>()
                .len()
                < 6
        {
            return Err("Small/large native selection view regression".into());
        }
    }
    println!("Headless 128x80 and 512x320 selection/readback acceptance passed.");
    println!(
        "headless renderer verified: {} colors, backend {:?}",
        distinct,
        adapter.get_info().backend
    );
    Ok(())
}
fn next_buffer(current: Option<u32>) -> Option<u32> {
    match current {
        None => Some(64),
        Some(64) => Some(128),
        Some(128) => Some(256),
        Some(256) => Some(512),
        Some(512) => Some(1024),
        _ => None,
    }
}
fn parse_buffer(args: &[String]) -> Result<Option<u32>> {
    let mut matches = args
        .iter()
        .enumerate()
        .filter(|(_, arg)| arg.as_str() == "--audio-buffer");
    let Some((index, _)) = matches.next() else {
        return Ok(None);
    };
    if matches.next().is_some() {
        return Err("Duplicate --audio-buffer".into());
    }
    let value = args
        .get(index + 1)
        .ok_or("Missing --audio-buffer frames")?
        .parse::<u32>()
        .map_err(|_| "Invalid --audio-buffer frames")?;
    if !(32..=8192).contains(&value) {
        return Err("--audio-buffer must be 32–8192 frames".into());
    }
    Ok(Some(value))
}
fn verify_declared_buffering() -> Result<()> {
    use signalweft_dsp::plan::DeclaredPathLatency::Known;
    let mut rack = Rack::default();
    let source = rack.add(ModuleKind::Sine).map_err(|e| format!("{e:?}"))?;
    let band = rack
        .add(ModuleKind::StereoSpectralBand)
        .map_err(|e| format!("{e:?}"))?;
    let limiter = rack
        .add(ModuleKind::Limiter)
        .map_err(|e| format!("{e:?}"))?;
    let align = rack
        .add(ModuleKind::StereoLatencyAlign)
        .map_err(|e| format!("{e:?}"))?;
    let sink = rack
        .add(ModuleKind::StereoOutput)
        .map_err(|e| format!("{e:?}"))?;
    for (from, out, to, input) in [
        (source, 0, band, 0),
        (band, 0, limiter, 0),
        (limiter, 0, sink, 0),
        (source, 0, align, 0),
        (align, 0, sink, 1),
    ] {
        rack.connect(Cable {
            source: Port {
                node: from,
                index: out,
            },
            destination: Port {
                node: to,
                index: input,
            },
        })
        .map_err(|e| format!("{e:?}"))?;
    }
    for (rate, expected) in [(44100, 1245), (48000, 1264), (96000, 1504)] {
        let mut p = RenderPlan::compile(&rack, rate).map_err(|e| format!("{e:?}"))?;
        if p.declared_path_latency(sink)
            != Some(Known {
                earliest: 1024,
                latest: expected,
            })
            || !p.set_latency_align_control(align, 641, f64::from(expected))
            || p.declared_path_latency(sink)
                != Some(Known {
                    earliest: expected,
                    latest: expected,
                })
        {
            return Err("Declared buffering probe failed".into());
        }
        println!("Declared buffering {rate} Hz: aligned {expected} frames; no device opened");
    }
    Ok(())
}
fn main() -> Result<()> {
    let os_args = std::env::args_os().collect::<Vec<_>>();
    if let Some(path) = patch_io::inspect_argument(&os_args)? {
        let patch = patch_io::read_patch(&path)?;
        println!("{}", patch_io::inspect(&patch)?);
        return Ok(());
    }

    if let Some((path, rate)) = patch_io::verify_argument(&os_args)? {
        let patch = patch_io::read_patch(&path)?;
        println!("{}", patch_io::verify(&patch, rate)?);
        return Ok(());
    }
    if let Some((input, output)) = patch_io::save_argument(&os_args)? {
        let editor = Editor::from_patch(&patch_io::read_patch(&input)?)?;
        patch_io::save_new(&output, &editor)?;
        println!("Portable topology saved to new file. No devices opened.");
        return Ok(());
    }
    let (initial_editor, output_patch, input_patch) =
        if let Some((path, output)) = patch_io::open_argument(&os_args)? {
            (
                Editor::from_patch(&patch_io::read_patch(&path)?)?,
                output,
                Some(path),
            )
        } else {
            (Editor::default(), None, None)
        };
    let _silent = RenderPlan::compile(&starter_rack(), 48000).map_err(|e| format!("{e:?}"))?;
    if os_args.iter().any(|arg| arg == "--verify-buffering") {
        return verify_declared_buffering();
    }
    if os_args.iter().any(|arg| arg == "--bench-headless") {
        return pollster::block_on(bench_headless());
    }
    if os_args.iter().any(|arg| arg == "--verify-render") {
        return pollster::block_on(verify_render());
    }
    if os_args.iter().any(|arg| arg == "--list-midi") {
        for (index, name) in midi::MidiLease::list()?.into_iter().enumerate() {
            println!("{index}: {name}");
        }
        return Ok(());
    }
    let args: Vec<_> = os_args
        .iter()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    let midi_port = args
        .iter()
        .position(|s| s == "--midi-port")
        .map(|index| {
            args.get(index + 1)
                .ok_or("Missing MIDI index")
                .and_then(|v| v.parse::<usize>().map_err(|_| "Invalid MIDI index"))
        })
        .transpose()?;
    let audio_buffer = parse_buffer(&args)?;
    let loop_ = EventLoop::<UserEvent>::with_user_event().build()?;
    loop_.set_control_flow(ControlFlow::Wait);
    let mut app = App {
        graphics: None,
        error: None,
        audio: None,
        proxy: loop_.create_proxy(),
        audio_generation: 0,
        midi: None,
        midi_port,
        midi_choice: None,
        audio_buffer,
        editor: initial_editor,
        output_patch,
        input_patch,
        cursor: Point::new(0., 0.),
        modifiers: ModifiersState::empty(),
        last_meter_draw: std::time::Instant::now(),
        last_processor_title: std::time::Instant::now(),
    };
    loop_.run_app(&mut app)?;
    if let Some(error) = app.error {
        Err(error.into())
    } else {
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn buffer_cli_and_keyboard_preferences_are_bounded() {
        let parse =
            |args: &[&str]| parse_buffer(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(parse(&[]).unwrap(), None);
        assert_eq!(parse(&["--audio-buffer", "128"]).unwrap(), Some(128));
        for args in [
            &["--audio-buffer"][..],
            &["--audio-buffer", "x"],
            &["--audio-buffer", "31"],
            &["--audio-buffer", "8193"],
            &["--audio-buffer", "128", "--audio-buffer", "256"],
        ] {
            assert!(parse(args).is_err());
        }
        let mut value = None;
        for expected in [Some(64), Some(128), Some(256), Some(512), Some(1024), None] {
            value = next_buffer(value);
            assert_eq!(value, expected);
        }
        assert_eq!(next_buffer(Some(77)), None);
    }
    #[test]
    fn starter_graph_silent() {
        let rack = starter_rack();
        assert_eq!(rack.nodes().count(), 2);
        assert_eq!(rack.cables().count(), 2);
        let mut plan = RenderPlan::compile(&rack, 48000).unwrap();
        assert_eq!(plan.sample_stereo(), [0.0; 2]);
    }
}

#[cfg(test)]
mod native_buffering_probe_tests {
    #[test]
    fn native_packaged_buffering_probe_is_device_independent() {
        super::verify_declared_buffering().unwrap();
    }
}
