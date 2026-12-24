//! The Overlay surface: a wlr-layer-shell surface on the `overlay` layer with
//! `namespace="utility"` (no open/close animation in Plasma 6.8), no keyboard
//! focus and an empty input region, so clicks go through to the App below.
//!
//! A new layer surface is created on every show and destroyed on every hide.
//! The connection, the shm pool and the rendered buffer stay alive in between.

use std::time::Instant;

use hotkey_overlay_core::{Command, Core, Event, Frame, Monitor, MonitorId, Scale};
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState, FrameCallbackData, Region},
    delegate_registry,
    output::{OutputHandler, OutputState},
    reexports::client::{
        Connection, QueueHandle,
        globals::GlobalList,
        protocol::{wl_output, wl_shm, wl_surface},
    },
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    shell::{
        WaylandSurface,
        wlr_layer::{
            Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface,
            LayerSurfaceConfigure,
        },
    },
    shm::{
        Shm, ShmHandler,
        slot::{Buffer, SlotPool},
    },
};

use crate::kwin::KwinScript;

/// Window type KWin skips in its `scale` and `fadingpopups` effects.
const NAMESPACE: &str = "utility";

/// Everything the Wayland event handlers work on, plus the core they feed.
pub struct State {
    registry: RegistryState,
    outputs: OutputState,
    compositor: CompositorState,
    layer_shell: LayerShell,
    shm: Shm,
    pool: SlotPool,
    core: Core,
    overlay: Option<Overlay>,
    /// When the Peek key or the System peek key went down, until its frame is on screen.
    pressed_at: Option<Instant>,
    /// Set when the event loop has to stop with this error.
    pub fatal: Option<String>,
    /// Set when the program has to exit.
    pub quit: bool,
    /// The KWin script that reports the active window; unloaded on exit.
    pub kwin: KwinScript,
}

/// One shown Overlay.
struct Overlay {
    layer: LayerSurface,
    frame: Frame,
    /// Kept until the surface is destroyed, so the compositor can read it.
    buffer: Option<Buffer>,
}

impl State {
    pub fn new(
        globals: &GlobalList,
        qh: &QueueHandle<Self>,
        core: Core,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let shm = Shm::bind(globals, qh).map_err(|e| format!("wl_shm is not available: {e}"))?;
        Ok(Self {
            registry: RegistryState::new(globals),
            outputs: OutputState::new(globals, qh),
            compositor: CompositorState::bind(globals, qh)
                .map_err(|e| format!("wl_compositor is not available: {e}"))?,
            layer_shell: LayerShell::bind(globals, qh)
                .map_err(|e| format!("wlr-layer-shell is not available: {e}"))?,
            pool: SlotPool::new(256 * 256 * 4, &shm)?,
            shm,
            core,
            overlay: None,
            pressed_at: None,
            fatal: None,
            quit: false,
            kwin: KwinScript::Loading,
        })
    }

    /// Feeds an event to the core and carries out its answer.
    pub fn handle(&mut self, event: Event, qh: &QueueHandle<Self>) {
        if matches!(event, Event::PeekPressed | Event::SystemPeekPressed) && self.overlay.is_none()
        {
            self.pressed_at = Some(Instant::now());
        }
        match self.core.handle(event) {
            Some(Command::Show(frame)) => self.show(frame, qh),
            Some(Command::Hide) => self.hide(),
            None => {}
        }
    }

    fn show(&mut self, frame: Frame, qh: &QueueHandle<Self>) {
        self.overlay = None;
        let output = self.outputs.outputs().find(|o| {
            self.outputs
                .info(o)
                .is_some_and(|i| i.id == frame.monitor.0)
        });
        let Some(output) = output else {
            log::warn!(
                "Monitor {:?} is gone; the Overlay is not shown",
                frame.monitor
            );
            return;
        };

        let surface = self.compositor.create_surface(qh);
        let layer = self.layer_shell.create_layer_surface(
            qh,
            surface,
            Layer::Overlay,
            Some(NAMESPACE),
            Some(&output),
        );
        let rect = frame.rect;
        layer.set_anchor(Anchor::TOP | Anchor::LEFT);
        layer.set_margin(rect.y as i32, 0, 0, rect.x as i32);
        layer.set_size(rect.width, rect.height);
        // Position against the whole monitor, ignoring panels.
        layer.set_exclusive_zone(-1);
        layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        // An empty region, not NULL: NULL means input everywhere.
        match Region::new(&self.compositor) {
            Ok(region) => layer.set_input_region(Some(region.wl_region())),
            Err(e) => log::error!("Cannot create an empty input region: {e}"),
        }
        if layer.set_buffer_scale(frame.scale.factor() as u32).is_err() {
            log::warn!("The compositor does not support buffer scale");
        }
        // The first commit carries no buffer; the buffer follows the configure.
        layer.commit();
        self.overlay = Some(Overlay {
            layer,
            frame,
            buffer: None,
        });
    }

    fn hide(&mut self) {
        // Dropping the layer surface destroys it and its wl_surface.
        self.overlay = None;
        self.pressed_at = None;
    }

    /// Attaches the core's buffer after the compositor configured the surface.
    fn draw(&mut self, qh: &QueueHandle<Self>) {
        let Some(overlay) = self.overlay.as_mut() else {
            return;
        };
        if overlay.buffer.is_some() {
            return;
        }
        let image = &overlay.frame.image;
        let (width, height) = (image.width as i32, image.height as i32);
        let (buffer, canvas) =
            match self
                .pool
                .create_buffer(width, height, width * 4, wl_shm::Format::Argb8888)
            {
                Ok(created) => created,
                Err(e) => {
                    log::error!("Cannot create a {width}×{height} buffer: {e}");
                    return;
                }
            };
        // Core gives premultiplied RGBA; ARGB8888 is premultiplied B, G, R, A in memory.
        for (dst, src) in canvas
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(image.pixels.as_chunks::<4>().0.iter())
        {
            dst.copy_from_slice(&[src[2], src[1], src[0], src[3]]);
        }

        let surface = overlay.layer.wl_surface();
        surface.damage_buffer(0, 0, width, height);
        surface.frame(qh, FrameCallbackData(surface.clone()));
        if let Err(e) = buffer.attach_to(surface) {
            log::error!("Cannot attach the buffer: {e}");
            return;
        }
        overlay.layer.commit();
        overlay.buffer = Some(buffer);
        if let Some(at) = self.pressed_at {
            log::debug!("Buffer committed {:?} after the key", at.elapsed());
        }
    }

    /// The monitor whose `wl_output` has this name (as KWin's `output.name`).
    pub fn monitor_named(&self, name: &str) -> Option<MonitorId> {
        self.outputs
            .outputs()
            .filter_map(|o| self.outputs.info(&o))
            .find(|info| info.name.as_deref() == Some(name))
            .map(|info| MonitorId(info.id))
    }

    /// Reports the current monitors to the core.
    fn monitors_changed(&mut self, qh: &QueueHandle<Self>) {
        let monitors = self
            .outputs
            .outputs()
            .filter_map(|o| self.outputs.info(&o))
            .filter_map(|info| {
                let scale = info.scale_factor.max(1);
                let (width, height) = info.logical_size.or_else(|| {
                    info.modes
                        .iter()
                        .find(|m| m.current)
                        .map(|m| (m.dimensions.0 / scale, m.dimensions.1 / scale))
                })?;
                let (x, y) = info.logical_position.unwrap_or(info.location);
                Some(Monitor {
                    id: MonitorId(info.id),
                    x,
                    y,
                    width: width.max(0) as u32,
                    height: height.max(0) as u32,
                    scale: Scale::whole(scale as u32),
                })
            })
            .collect();
        self.handle(Event::MonitorsChanged(monitors), qh);
    }
}

impl CompositorHandler for State {
    fn scale_factor_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: i32,
    ) {
    }

    fn transform_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: wl_output::Transform,
    ) {
    }

    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: u32) {
        if let Some(at) = self.pressed_at.take() {
            log::debug!("First Overlay frame {:?} after the key", at.elapsed());
        }
    }

    fn surface_enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }

    fn surface_leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }
}

impl OutputHandler for State {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }

    fn new_output(&mut self, _: &Connection, qh: &QueueHandle<Self>, _: wl_output::WlOutput) {
        self.monitors_changed(qh);
    }

    fn update_output(&mut self, _: &Connection, qh: &QueueHandle<Self>, _: wl_output::WlOutput) {
        self.monitors_changed(qh);
    }

    fn output_destroyed(&mut self, _: &Connection, qh: &QueueHandle<Self>, _: wl_output::WlOutput) {
        self.monitors_changed(qh);
    }
}

impl LayerShellHandler for State {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface) {
        if self.overlay.as_ref().is_some_and(|o| &o.layer == layer) {
            log::debug!("The compositor closed the Overlay surface");
            self.overlay = None;
        }
    }

    fn configure(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        layer: &LayerSurface,
        _: LayerSurfaceConfigure,
        _: u32,
    ) {
        if self.overlay.as_ref().is_some_and(|o| &o.layer == layer) {
            self.draw(qh);
        }
    }
}

impl ShmHandler for State {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

impl ProvidesRegistryState for State {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState];
}

delegate_registry!(State);
smithay_client_toolkit::delegate_dispatch2!(State);
