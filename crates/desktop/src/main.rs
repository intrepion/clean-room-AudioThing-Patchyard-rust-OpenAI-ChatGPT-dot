#![forbid(unsafe_code)]
mod audio;
mod midi;
use signalweft_dsp::{
    plan::RenderPlan,
    rack::{Cable, ModuleKind, Port, Rack},
};
use std::{error::Error, sync::Arc};
use winit::{
    application::ApplicationHandler,
    dpi::{LogicalSize, PhysicalSize},
    event::{ElementState, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy},
    keyboard::{Key, NamedKey},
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
            buffers: &[],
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
) {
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
        pass.draw(0..3, 0..1);
    }
    queue.submit([encoder.finish()]);
}
struct Graphics {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    pipeline: wgpu::RenderPipeline,
    size: PhysicalSize<u32>,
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
        Ok(Self {
            window,
            surface,
            device,
            queue,
            config,
            pipeline,
            size,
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
    fn redraw(&mut self) -> Result<()> {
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
        draw(&self.device, &self.queue, &self.pipeline, &view);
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
}
impl ApplicationHandler<UserEvent> for App {
    fn user_event(&mut self, _loop_: &ActiveEventLoop, event: UserEvent) {
        match event {
            UserEvent::AudioFailed(generation) if generation == self.audio_generation => {
                self.audio = None;
                self.midi = None;
                if let Some(g) = self.graphics.as_ref() {
                    g.window
                        .set_title("Signalweft • device lost • Space to retry");
                }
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
                        .with_title("Signalweft • Space: audio • M: MIDI")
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
                    g.window.set_title("Signalweft • Space: audio • M: MIDI");
                } else {
                    self.audio_generation = self.audio_generation.wrapping_add(1);
                    let generation = self.audio_generation;
                    let proxy = self.proxy.clone();
                    match audio::AudioOutput::start(&starter_rack(), move || {
                        let _ = proxy.send_event(UserEvent::AudioFailed(generation));
                    }) {
                        Ok(output) => {
                            g.window.set_title(&format!(
                                "Signalweft • {} • Space to stop",
                                output.description
                            ));
                            self.audio = Some(output);
                        }
                        Err(error) => {
                            g.window
                                .set_title(&format!("Signalweft • audio unavailable: {error}"));
                        }
                    }
                }
            }
            WindowEvent::Focused(false) => {
                self.audio_generation = self.audio_generation.wrapping_add(1);
                self.audio = None;
                self.midi = None;
                g.window.set_title("Signalweft • Space: audio • M: MIDI");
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
                        let (lease, reader) = midi::MidiLease::open(self.midi_port)?;
                        let mut rack = Rack::default();
                        let target = rack
                            .add(ModuleKind::PolySynth)
                            .map_err(|e| format!("{e:?}"))?;
                        let out = rack
                            .add(ModuleKind::StereoOutput)
                            .map_err(|e| format!("{e:?}"))?;
                        for index in 0..2 {
                            rack.connect(Cable {
                                source: Port {
                                    node: target,
                                    index: 0,
                                },
                                destination: Port { node: out, index },
                            })
                            .map_err(|e| format!("{e:?}"))?;
                        }
                        let audio = audio::AudioOutput::start_routed(
                            &rack,
                            Some((reader, target)),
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
                                lease.name
                            ));
                            self.midi = Some(lease);
                            self.audio = Some(audio);
                        }
                        Err(error) => g
                            .window
                            .set_title(&format!("Signalweft • MIDI unavailable: {error}")),
                    }
                }
            }
            WindowEvent::Resized(size) => g.resize(size),
            WindowEvent::RedrawRequested => {
                if let Err(e) = g.redraw() {
                    self.error = Some(e.to_string());
                    loop_.exit();
                }
            }
            _ => {}
        }
    }
    fn about_to_wait(&mut self, loop_: &ActiveEventLoop) {
        if self.audio.as_ref().is_some_and(audio::AudioOutput::failed) {
            self.audio = None;
            self.midi = None;
            if let Some(g) = self.graphics.as_ref() {
                g.window
                    .set_title("Signalweft • audio stopped after device error");
            }
        }
        loop_.set_control_flow(if self.midi.is_some() {
            ControlFlow::WaitUntil(
                std::time::Instant::now() + std::time::Duration::from_millis(250),
            )
        } else {
            ControlFlow::Wait
        });
    }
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
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Headless rack"),
        size: wgpu::Extent3d {
            width: 256,
            height: 160,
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
    draw(
        &device,
        &queue,
        &pipeline(&device, format),
        &texture.create_view(&Default::default()),
    );
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Headless readback"),
        size: 256 * 160 * 4,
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
                bytes_per_row: Some(1024),
                rows_per_image: Some(160),
            },
        },
        wgpu::Extent3d {
            width: 256,
            height: 160,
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
        || !matches(100, 79, [43, 61, 61])
        || !matches(140, 96, [217, 186, 107])
    {
        return Err("rack readback did not contain expected opaque colors".into());
    }
    println!(
        "headless renderer verified: {} colors, backend {:?}",
        distinct,
        adapter.get_info().backend
    );
    Ok(())
}
fn main() -> Result<()> {
    let _silent = RenderPlan::compile(&starter_rack(), 48000).map_err(|e| format!("{e:?}"))?;
    if std::env::args().any(|arg| arg == "--verify-render") {
        return pollster::block_on(verify_render());
    }
    if std::env::args().any(|arg| arg == "--list-midi") {
        for (index, name) in midi::MidiLease::list()?.into_iter().enumerate() {
            println!("{index}: {name}");
        }
        return Ok(());
    }
    let args: Vec<_> = std::env::args().collect();
    let midi_port = args
        .iter()
        .position(|s| s == "--midi-port")
        .map(|index| {
            args.get(index + 1)
                .ok_or("Missing MIDI index")
                .and_then(|v| v.parse::<usize>().map_err(|_| "Invalid MIDI index"))
        })
        .transpose()?;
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
    fn starter_graph_silent() {
        let rack = starter_rack();
        assert_eq!(rack.nodes().count(), 2);
        assert_eq!(rack.cables().count(), 2);
        let mut plan = RenderPlan::compile(&rack, 48000).unwrap();
        assert_eq!(plan.sample_stereo(), [0.0; 2]);
    }
}
