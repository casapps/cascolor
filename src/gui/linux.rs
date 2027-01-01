use super::app::ColorPickerApp;
use crate::config::Config;
use anyhow::{Result, anyhow};
use egui_software_backend::{BufferMutRef, ColorFieldOrder, EguiSoftwareRender};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{self as x, ConnectionExt};
use x11rb::wrapper::ConnectionExt as WrapperConnectionExt;

const WINDOW_WIDTH: u16 = 520;
const WINDOW_HEIGHT: u16 = 720;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Backend {
    Wayland,
    X11,
    Unavailable,
}

fn select_backend(
    wayland_available: bool,
    x11_available: bool,
    wayland_connected: bool,
) -> Backend {
    if wayland_available && wayland_connected {
        Backend::Wayland
    } else if x11_available {
        Backend::X11
    } else {
        Backend::Unavailable
    }
}

pub fn run(config: Config) -> Result<(), Box<dyn std::error::Error>> {
    let wayland_available =
        std::env::var_os("WAYLAND_DISPLAY").is_some_and(|value| !value.is_empty());
    let x11_available = std::env::var_os("DISPLAY").is_some_and(|value| !value.is_empty());
    let wayland_connection = wayland_available.then(wayland::connect);
    match select_backend(
        wayland_available,
        x11_available,
        wayland_connection.as_ref().is_some_and(Result::is_ok),
    ) {
        Backend::Wayland => {
            let Some(Ok(connection)) = wayland_connection else {
                return Err(anyhow!("gui_unavailable").into());
            };
            wayland::run(config, connection)
        }
        Backend::X11 => run_x11(config).map_err(Into::into),
        Backend::Unavailable => Err(anyhow!("gui_unavailable").into()),
    }
}

mod wayland {
    use super::ColorPickerApp;
    use crate::config::Config;
    use anyhow::{Result, anyhow};
    use kbvm::xkb::diagnostic::Diagnostic;
    use memmap2::{MmapMut, MmapOptions};
    use std::io::Read;
    use std::os::fd::AsFd;
    use wayland_client::globals::{GlobalListContents, registry_queue_init};
    use wayland_client::protocol::wl_registry;
    use wayland_client::protocol::{
        wl_buffer, wl_callback, wl_compositor, wl_keyboard, wl_pointer, wl_seat, wl_shm,
        wl_shm_pool, wl_surface,
    };
    use wayland_client::{Connection, Dispatch, QueueHandle, WEnum};
    use wayland_protocols::xdg::shell::client::{xdg_surface, xdg_toplevel, xdg_wm_base};

    const WIDTH: u32 = 520;
    const HEIGHT: u32 = 720;

    struct State {
        _compositor: wl_compositor::WlCompositor,
        shm: wl_shm::WlShm,
        _wm_base: xdg_wm_base::XdgWmBase,
        surface: wl_surface::WlSurface,
        _toplevel: xdg_toplevel::XdgToplevel,
        closed: bool,
        configured: bool,
        size: (u32, u32),
        keyboard: Option<wl_keyboard::WlKeyboard>,
        pointer: Option<wl_pointer::WlPointer>,
        events: Vec<egui::Event>,
        pointer_position: egui::Pos2,
        modifiers: egui::Modifiers,
        modifier_mask: u32,
        group: u32,
        lookup: Option<kbvm::lookup::LookupTable>,
        app: ColorPickerApp,
        context: egui::Context,
        renderer: egui_software_backend::EguiSoftwareRender,
        buffer: Option<wl_buffer::WlBuffer>,
        frame_callback: Option<wl_callback::WlCallback>,
        mapping: Option<MmapMut>,
        _seat: wl_seat::WlSeat,
        buffer_size: (u32, u32),
        needs_redraw: bool,
        buffer_busy: bool,
    }

    pub fn connect() -> Result<Connection> {
        Connection::connect_to_env().map_err(|_| anyhow!("Wayland connection failed"))
    }

    pub fn run(config: Config, connection: Connection) -> Result<(), Box<dyn std::error::Error>> {
        let (globals, mut queue) = registry_queue_init::<State>(&connection)?;
        let qh = queue.handle();
        let compositor = globals
            .bind::<wl_compositor::WlCompositor, _, _>(&qh, 1..=6, ())
            .map_err(|_| anyhow!("gui_unavailable"))?;
        let shm = globals
            .bind::<wl_shm::WlShm, _, _>(&qh, 1..=1, ())
            .map_err(|_| anyhow!("gui_unavailable"))?;
        let wm_base = globals
            .bind::<xdg_wm_base::XdgWmBase, _, _>(&qh, 1..=6, ())
            .map_err(|_| anyhow!("gui_unavailable"))?;
        let seat = globals
            .bind::<wl_seat::WlSeat, _, _>(&qh, 1..=9, ())
            .map_err(|_| anyhow!("gui_unavailable"))?;
        let surface = compositor.create_surface(&qh, ());
        let xdg_surface = wm_base.get_xdg_surface(&surface, &qh, ());
        let toplevel = xdg_surface.get_toplevel(&qh, ());
        toplevel.set_title("cascolor".to_owned());
        toplevel.set_app_id("cascolor".to_owned());
        let context = egui::Context::default();
        let mut state = State {
            _compositor: compositor,
            shm,
            _wm_base: wm_base,
            surface,
            _toplevel: toplevel,
            closed: false,
            configured: false,
            size: (WIDTH, HEIGHT),
            keyboard: None,
            pointer: None,
            events: Vec::new(),
            pointer_position: egui::Pos2::ZERO,
            modifiers: egui::Modifiers::default(),
            modifier_mask: 0,
            group: 0,
            lookup: None,
            app: ColorPickerApp::new(config, context.clone()),
            context,
            renderer: egui_software_backend::EguiSoftwareRender::new(
                egui_software_backend::ColorFieldOrder::Bgra,
            )
            .with_caching(true),
            buffer: None,
            frame_callback: None,
            mapping: None,
            _seat: seat,
            buffer_size: (0, 0),
            needs_redraw: true,
            buffer_busy: false,
        };
        state.surface.commit();
        queue.roundtrip(&mut state)?;
        while !state.configured && !state.closed {
            queue.blocking_dispatch(&mut state)?;
        }
        if !state.closed {
            allocate_buffer(&mut state, &qh)?;
            draw(&mut state, &qh)?;
        }
        while !state.closed {
            queue.blocking_dispatch(&mut state)?;
            if state.needs_redraw || !state.events.is_empty() {
                draw(&mut state, &qh)?;
            }
        }
        Ok(())
    }

    fn allocate_buffer(state: &mut State, qh: &QueueHandle<State>) -> Result<()> {
        let (width, height) = state.size;
        let stride = width
            .checked_mul(4)
            .ok_or_else(|| anyhow!("Wayland buffer stride overflow"))?;
        let length = usize::try_from(
            stride
                .checked_mul(height)
                .ok_or_else(|| anyhow!("Wayland buffer size overflow"))?,
        )?;
        let memory = memfd::MemfdOptions::default().create("cascolor-frame")?;
        memory.as_file().set_len(length as u64)?;
        let mapping = unsafe { MmapOptions::new().len(length).map_mut(memory.as_file())? };
        let pool = state
            .shm
            .create_pool(memory.as_file().as_fd(), i32::try_from(length)?, qh, ());
        let buffer = pool.create_buffer(
            0,
            i32::try_from(width)?,
            i32::try_from(height)?,
            i32::try_from(stride)?,
            wl_shm::Format::Argb8888,
            qh,
            (),
        );
        pool.destroy();
        if let Some(previous) = state.buffer.take() {
            previous.destroy();
        }
        state.buffer = Some(buffer);
        state.mapping = Some(mapping);
        state.buffer_size = (width, height);
        Ok(())
    }

    fn draw(state: &mut State, qh: &QueueHandle<State>) -> Result<()> {
        if state.buffer_busy {
            return Ok(());
        }
        if state.buffer_size != state.size {
            allocate_buffer(state, qh)?;
        }
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(state.size.0 as f32, state.size.1 as f32),
            )),
            events: std::mem::take(&mut state.events),
            focused: true,
            ..Default::default()
        };
        let output = state.context.run_ui(input, |ui| {
            egui::CentralPanel::default().show_inside(ui, |ui| state.app.ui(ui));
        });
        let jobs = state
            .context
            .tessellate(output.shapes, output.pixels_per_point);
        let pixels = state
            .mapping
            .as_mut()
            .ok_or_else(|| anyhow!("Wayland buffer is unavailable"))?;
        let width = state.size.0 as usize;
        let height = state.size.1 as usize;
        let mut rgba = vec![[0, 0, 0, 255]; width * height];
        state.renderer.render(
            &mut egui_software_backend::BufferMutRef::new(&mut rgba, width, height),
            &jobs,
            &output.textures_delta,
            output.pixels_per_point,
        );
        for (index, pixel) in rgba.iter().enumerate() {
            let offset = index * 4;
            pixels[offset..offset + 4].copy_from_slice(pixel);
        }
        let buffer = state
            .buffer
            .as_ref()
            .ok_or_else(|| anyhow!("Wayland buffer is unavailable"))?;
        state.surface.attach(Some(buffer), 0, 0);
        state
            .surface
            .damage(0, 0, state.size.0 as i32, state.size.1 as i32);
        state.frame_callback = Some(state.surface.frame(qh, ()));
        state.surface.commit();
        state.needs_redraw = false;
        state.buffer_busy = true;
        Ok(())
    }

    impl Dispatch<wl_compositor::WlCompositor, ()> for State {
        fn event(
            _: &mut Self,
            _: &wl_compositor::WlCompositor,
            _: wl_compositor::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }

    impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
        fn event(
            _: &mut Self,
            _: &wl_registry::WlRegistry,
            _: wl_registry::Event,
            _: &GlobalListContents,
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }

    impl Dispatch<wl_shm::WlShm, ()> for State {
        fn event(
            _: &mut Self,
            _: &wl_shm::WlShm,
            _: wl_shm::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }

    impl Dispatch<wl_shm_pool::WlShmPool, ()> for State {
        fn event(
            _: &mut Self,
            _: &wl_shm_pool::WlShmPool,
            _: wl_shm_pool::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }

    impl Dispatch<wl_surface::WlSurface, ()> for State {
        fn event(
            _: &mut Self,
            _: &wl_surface::WlSurface,
            _: wl_surface::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }

    impl Dispatch<wl_buffer::WlBuffer, ()> for State {
        fn event(
            state: &mut Self,
            _: &wl_buffer::WlBuffer,
            event: wl_buffer::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            if matches!(event, wl_buffer::Event::Release) {
                state.buffer_busy = false;
                state.needs_redraw = true;
            }
        }
    }

    impl Dispatch<wl_callback::WlCallback, ()> for State {
        fn event(
            state: &mut Self,
            _: &wl_callback::WlCallback,
            event: wl_callback::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            if matches!(event, wl_callback::Event::Done { .. }) {
                state.frame_callback.take();
                state.needs_redraw = true;
            }
        }
    }

    impl Dispatch<xdg_wm_base::XdgWmBase, ()> for State {
        fn event(
            _: &mut Self,
            proxy: &xdg_wm_base::XdgWmBase,
            event: xdg_wm_base::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            if let xdg_wm_base::Event::Ping { serial } = event {
                proxy.pong(serial);
            }
        }
    }

    impl Dispatch<xdg_surface::XdgSurface, ()> for State {
        fn event(
            state: &mut Self,
            proxy: &xdg_surface::XdgSurface,
            event: xdg_surface::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            if let xdg_surface::Event::Configure { serial } = event {
                proxy.ack_configure(serial);
                state.configured = true;
            }
        }
    }

    impl Dispatch<xdg_toplevel::XdgToplevel, ()> for State {
        fn event(
            state: &mut Self,
            _: &xdg_toplevel::XdgToplevel,
            event: xdg_toplevel::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            match event {
                xdg_toplevel::Event::Configure { width, height, .. } if width > 0 && height > 0 => {
                    state.size = (width as u32, height as u32);
                    state.needs_redraw = true;
                }
                xdg_toplevel::Event::Close => state.closed = true,
                _ => {}
            }
        }
    }

    impl Dispatch<wl_seat::WlSeat, ()> for State {
        fn event(
            state: &mut Self,
            seat: &wl_seat::WlSeat,
            event: wl_seat::Event,
            _: &(),
            _: &Connection,
            qh: &QueueHandle<Self>,
        ) {
            if let wl_seat::Event::Capabilities {
                capabilities: WEnum::Value(capabilities),
            } = event
            {
                if capabilities.contains(wl_seat::Capability::Keyboard) && state.keyboard.is_none()
                {
                    state.keyboard = Some(seat.get_keyboard(qh, ()));
                }
                if capabilities.contains(wl_seat::Capability::Pointer) && state.pointer.is_none() {
                    state.pointer = Some(seat.get_pointer(qh, ()));
                }
            }
        }
    }

    impl Dispatch<wl_keyboard::WlKeyboard, ()> for State {
        fn event(
            state: &mut Self,
            _: &wl_keyboard::WlKeyboard,
            event: wl_keyboard::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            match event {
                wl_keyboard::Event::Keymap {
                    format: WEnum::Value(wl_keyboard::KeymapFormat::XkbV1),
                    fd,
                    ..
                } => {
                    let mut file = std::fs::File::from(fd);
                    let mut bytes = Vec::new();
                    if file.read_to_end(&mut bytes).is_ok() {
                        let mut diagnostics: Vec<Diagnostic> = Vec::new();
                        if let Ok(keymap) = kbvm::xkb::Context::default().keymap_from_bytes(
                            &mut diagnostics,
                            None,
                            bytes,
                        ) {
                            state.lookup = Some(keymap.to_builder().build_lookup_table());
                        }
                    }
                }
                wl_keyboard::Event::Key {
                    key,
                    state: WEnum::Value(key_state),
                    ..
                } => {
                    let character = state.lookup.as_ref().and_then(|lookup| {
                        lookup
                            .lookup(
                                kbvm::GroupIndex(state.group),
                                kbvm::ModifierMask(state.modifier_mask),
                                kbvm::Keycode::from_evdev(key),
                            )
                            .into_iter()
                            .find_map(|properties| properties.char())
                    });
                    if key_state == wl_keyboard::KeyState::Pressed
                        && let Some(character) =
                            character.filter(|character| !character.is_control())
                    {
                        state.events.push(egui::Event::Text(character.to_string()));
                    }
                    if let Some(key) = evdev_key(key, character) {
                        state.events.push(egui::Event::Key {
                            key,
                            physical_key: Some(key),
                            pressed: key_state == wl_keyboard::KeyState::Pressed,
                            repeat: false,
                            modifiers: state.modifiers,
                        });
                    }
                }
                wl_keyboard::Event::Modifiers {
                    mods_depressed,
                    mods_latched,
                    mods_locked,
                    group,
                    ..
                } => {
                    let mask = mods_depressed | mods_latched | mods_locked;
                    state.modifier_mask = mask;
                    state.group = group;
                    state.modifiers.shift = mask & 1 != 0;
                    state.modifiers.ctrl = mask & 4 != 0;
                    state.modifiers.alt = mask & 8 != 0;
                    state.modifiers.command = state.modifiers.ctrl;
                }
                _ => {}
            }
        }
    }

    impl Dispatch<wl_pointer::WlPointer, ()> for State {
        fn event(
            state: &mut Self,
            _: &wl_pointer::WlPointer,
            event: wl_pointer::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            match event {
                wl_pointer::Event::Enter {
                    surface_x,
                    surface_y,
                    ..
                }
                | wl_pointer::Event::Motion {
                    surface_x,
                    surface_y,
                    ..
                } => {
                    state.pointer_position = egui::pos2(surface_x as f32, surface_y as f32);
                    state
                        .events
                        .push(egui::Event::PointerMoved(state.pointer_position));
                }
                wl_pointer::Event::Button {
                    button,
                    state: WEnum::Value(button_state),
                    ..
                } => {
                    if let Some(button) = match button {
                        0x110 => Some(egui::PointerButton::Primary),
                        0x112 => Some(egui::PointerButton::Secondary),
                        0x111 => Some(egui::PointerButton::Middle),
                        _ => None,
                    } {
                        state.events.push(egui::Event::PointerButton {
                            pos: state.pointer_position,
                            button,
                            pressed: button_state == wl_pointer::ButtonState::Pressed,
                            modifiers: state.modifiers,
                        });
                    }
                }
                _ => {}
            }
        }
    }

    fn evdev_key(code: u32, character: Option<char>) -> Option<egui::Key> {
        Some(match code {
            1 => egui::Key::Escape,
            14 => egui::Key::Backspace,
            15 => egui::Key::Tab,
            28 => egui::Key::Enter,
            102 => egui::Key::Home,
            103 => egui::Key::ArrowUp,
            105 => egui::Key::ArrowLeft,
            106 => egui::Key::ArrowRight,
            107 => egui::Key::End,
            108 => egui::Key::ArrowDown,
            111 => egui::Key::Delete,
            _ => match character?.to_ascii_uppercase() {
                'A' => egui::Key::A,
                'B' => egui::Key::B,
                'C' => egui::Key::C,
                'D' => egui::Key::D,
                'E' => egui::Key::E,
                'F' => egui::Key::F,
                'G' => egui::Key::G,
                'H' => egui::Key::H,
                'I' => egui::Key::I,
                'J' => egui::Key::J,
                'K' => egui::Key::K,
                'L' => egui::Key::L,
                'M' => egui::Key::M,
                'N' => egui::Key::N,
                'O' => egui::Key::O,
                'P' => egui::Key::P,
                'Q' => egui::Key::Q,
                'R' => egui::Key::R,
                'S' => egui::Key::S,
                'T' => egui::Key::T,
                'U' => egui::Key::U,
                'V' => egui::Key::V,
                'W' => egui::Key::W,
                'X' => egui::Key::X,
                'Y' => egui::Key::Y,
                'Z' => egui::Key::Z,
                _ => return None,
            },
        })
    }
}

fn run_x11(config: Config) -> Result<()> {
    let (connection, screen_index) =
        x11rb::connect(None).map_err(|_| anyhow!("gui_unavailable"))?;
    let screen = connection
        .setup()
        .roots
        .get(screen_index)
        .ok_or_else(|| anyhow!("gui_unavailable"))?;
    let window = connection.generate_id()?;
    let gc = connection.generate_id()?;
    connection.create_window(
        x11rb::COPY_DEPTH_FROM_PARENT,
        window,
        screen.root,
        0,
        0,
        WINDOW_WIDTH,
        WINDOW_HEIGHT,
        0,
        x::WindowClass::INPUT_OUTPUT,
        screen.root_visual,
        &x::CreateWindowAux::new()
            .background_pixel(screen.white_pixel)
            .event_mask(
                x::EventMask::EXPOSURE
                    | x::EventMask::STRUCTURE_NOTIFY
                    | x::EventMask::KEY_PRESS
                    | x::EventMask::KEY_RELEASE
                    | x::EventMask::BUTTON_PRESS
                    | x::EventMask::BUTTON_RELEASE
                    | x::EventMask::POINTER_MOTION,
            ),
    )?;
    connection.create_gc(gc, window, &x::CreateGCAux::new())?;
    let title = b"cascolor";
    connection.change_property8(
        x::PropMode::REPLACE,
        window,
        x::AtomEnum::WM_NAME,
        x::AtomEnum::STRING,
        title,
    )?;
    let wm_protocols = connection
        .intern_atom(false, b"WM_PROTOCOLS")?
        .reply()?
        .atom;
    let wm_delete_window = connection
        .intern_atom(false, b"WM_DELETE_WINDOW")?
        .reply()?
        .atom;
    connection.change_property32(
        x::PropMode::REPLACE,
        window,
        wm_protocols,
        x::AtomEnum::ATOM,
        &[wm_delete_window],
    )?;
    connection.map_window(window)?;
    connection.flush()?;

    let context = egui::Context::default();
    let mut app = ColorPickerApp::new(config, context.clone());
    let mut renderer = EguiSoftwareRender::new(ColorFieldOrder::Bgra).with_caching(true);
    let mut keymap_diagnostics = Vec::new();
    let keymap = kbvm::xkb::Context::default().keymap_from_names(
        &mut keymap_diagnostics,
        None,
        None,
        None,
        None,
    );
    let lookup = keymap.to_builder().build_lookup_table();
    let mut events = Vec::new();
    let mut size = (WINDOW_WIDTH, WINDOW_HEIGHT);
    let mut running = true;
    while running {
        let Some(event) = connection.poll_for_event()? else {
            std::thread::sleep(std::time::Duration::from_millis(16));
            draw_frame(X11Frame {
                connection: &connection,
                window,
                gc,
                depth: screen.root_depth,
                size,
                context: &context,
                app: &mut app,
                renderer: &mut renderer,
                events: &mut events,
            })?;
            continue;
        };
        match event {
            x11rb::protocol::Event::DestroyNotify(event) if event.window == window => {
                running = false;
            }
            x11rb::protocol::Event::ClientMessage(event)
                if event.window == window
                    && event.type_ == wm_protocols
                    && event.data.as_data32()[0] == wm_delete_window =>
            {
                running = false;
            }
            x11rb::protocol::Event::KeyPress(event) => {
                let (key, character) =
                    key_from_keycode(&connection, &lookup, event.detail, event.state)?;
                if let Some(character) = character.filter(|character| !character.is_control()) {
                    events.push(egui::Event::Text(character.to_string()));
                }
                if let Some(key) = key {
                    events.push(egui::Event::Key {
                        key,
                        physical_key: Some(key),
                        pressed: true,
                        repeat: false,
                        modifiers: modifiers(event.state),
                    });
                }
            }
            x11rb::protocol::Event::KeyRelease(event) => {
                let (key, _) = key_from_keycode(&connection, &lookup, event.detail, event.state)?;
                if let Some(key) = key {
                    events.push(egui::Event::Key {
                        key,
                        physical_key: Some(key),
                        pressed: false,
                        repeat: false,
                        modifiers: modifiers(event.state),
                    });
                }
            }
            x11rb::protocol::Event::MotionNotify(event) => {
                events.push(egui::Event::PointerMoved(egui::pos2(
                    f32::from(event.event_x),
                    f32::from(event.event_y),
                )));
            }
            x11rb::protocol::Event::ConfigureNotify(event) if event.window == window => {
                if event.width > 0 && event.height > 0 {
                    size = (event.width, event.height);
                }
            }
            x11rb::protocol::Event::ButtonPress(event) => {
                if let Some(button) = pointer_button(event.detail) {
                    events.push(egui::Event::PointerButton {
                        pos: egui::pos2(f32::from(event.event_x), f32::from(event.event_y)),
                        button,
                        pressed: true,
                        modifiers: modifiers(event.state),
                    });
                }
            }
            x11rb::protocol::Event::ButtonRelease(event) => {
                if let Some(button) = pointer_button(event.detail) {
                    events.push(egui::Event::PointerButton {
                        pos: egui::pos2(f32::from(event.event_x), f32::from(event.event_y)),
                        button,
                        pressed: false,
                        modifiers: modifiers(event.state),
                    });
                }
            }
            x11rb::protocol::Event::Expose(event) if event.window == window => {}
            _ => continue,
        }
        if !running {
            break;
        }
        draw_frame(X11Frame {
            connection: &connection,
            window,
            gc,
            depth: screen.root_depth,
            size,
            context: &context,
            app: &mut app,
            renderer: &mut renderer,
            events: &mut events,
        })?;
    }
    connection.free_gc(gc)?;
    connection.destroy_window(window)?;
    connection.flush()?;
    Ok(())
}

struct X11Frame<'a, C: Connection> {
    connection: &'a C,
    window: x::Window,
    gc: x::Gcontext,
    depth: u8,
    size: (u16, u16),
    context: &'a egui::Context,
    app: &'a mut ColorPickerApp,
    renderer: &'a mut EguiSoftwareRender,
    events: &'a mut Vec<egui::Event>,
}

fn draw_frame<C: Connection>(frame: X11Frame<'_, C>) -> Result<()> {
    let X11Frame {
        connection,
        window,
        gc,
        depth,
        size,
        context,
        app,
        renderer,
        events,
    } = frame;
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(f32::from(size.0), f32::from(size.1)),
        )),
        events: std::mem::take(events),
        focused: true,
        ..Default::default()
    };
    let output = context.run_ui(input, |ui| {
        egui::CentralPanel::default().show_inside(ui, |ui| app.ui(ui));
    });
    let paint_jobs = context.tessellate(output.shapes, output.pixels_per_point);
    let mut pixels = vec![[0, 0, 0, 255]; usize::from(size.0) * usize::from(size.1)];
    renderer.render(
        &mut BufferMutRef::new(&mut pixels, usize::from(size.0), usize::from(size.1)),
        &paint_jobs,
        &output.textures_delta,
        output.pixels_per_point,
    );
    let data: Vec<u8> = pixels.into_iter().flatten().collect();
    let bytes_per_row = usize::from(size.0) * 4;
    let rows_per_chunk = (130_000 / bytes_per_row).clamp(1, usize::from(size.1));
    let chunk_size = bytes_per_row * rows_per_chunk;
    for (index, chunk) in data.chunks_exact(chunk_size).enumerate() {
        let start_row = index * rows_per_chunk;
        connection.put_image(
            x::ImageFormat::Z_PIXMAP,
            window,
            gc,
            size.0,
            rows_per_chunk as u16,
            0,
            start_row as i16,
            0,
            depth,
            chunk,
        )?;
    }
    let last_rows = usize::from(size.1) % rows_per_chunk;
    if last_rows > 0 {
        let start_row = (usize::from(size.1) / rows_per_chunk) * rows_per_chunk;
        connection.put_image(
            x::ImageFormat::Z_PIXMAP,
            window,
            gc,
            size.0,
            last_rows as u16,
            0,
            start_row as i16,
            0,
            depth,
            &data[start_row * bytes_per_row..],
        )?;
    }
    connection.flush()?;
    Ok(())
}

fn modifiers(state: x::KeyButMask) -> egui::Modifiers {
    egui::Modifiers {
        alt: state.contains(x::KeyButMask::MOD1),
        ctrl: state.contains(x::KeyButMask::CONTROL),
        shift: state.contains(x::KeyButMask::SHIFT),
        mac_cmd: false,
        command: state.contains(x::KeyButMask::CONTROL),
    }
}

fn pointer_button(detail: u8) -> Option<egui::PointerButton> {
    match detail {
        1 => Some(egui::PointerButton::Primary),
        2 => Some(egui::PointerButton::Middle),
        3 => Some(egui::PointerButton::Secondary),
        _ => None,
    }
}

fn key_from_keycode<C: Connection>(
    connection: &C,
    lookup: &kbvm::lookup::LookupTable,
    keycode: u8,
    state: x::KeyButMask,
) -> Result<(Option<egui::Key>, Option<char>)> {
    let reply = connection.get_keyboard_mapping(keycode, 1)?.reply()?;
    let offset = if state.contains(x::KeyButMask::SHIFT) {
        usize::from(reply.keysyms_per_keycode).min(1)
    } else {
        0
    };
    let Some(symbol) = reply.keysyms.get(offset).copied() else {
        return Ok((None, None));
    };
    let modifier_mask = u32::from(state.bits());
    let character = lookup
        .lookup(
            kbvm::GroupIndex::ZERO,
            kbvm::ModifierMask(modifier_mask),
            kbvm::Keycode::from_x11(u32::from(keycode)),
        )
        .into_iter()
        .find_map(|properties| properties.char());
    let key = match symbol {
        0xff08 => Some(egui::Key::Backspace),
        0xff09 => Some(egui::Key::Tab),
        0xff0d => Some(egui::Key::Enter),
        0xff1b => Some(egui::Key::Escape),
        0xffff => Some(egui::Key::Delete),
        0xff50 => Some(egui::Key::Home),
        0xff51 => Some(egui::Key::ArrowLeft),
        0xff52 => Some(egui::Key::ArrowUp),
        0xff53 => Some(egui::Key::ArrowRight),
        0xff54 => Some(egui::Key::ArrowDown),
        0xff57 => Some(egui::Key::End),
        _ => character.and_then(|value| match value.to_ascii_uppercase() {
            'A' => Some(egui::Key::A),
            'B' => Some(egui::Key::B),
            'C' => Some(egui::Key::C),
            'D' => Some(egui::Key::D),
            'E' => Some(egui::Key::E),
            'F' => Some(egui::Key::F),
            'G' => Some(egui::Key::G),
            'H' => Some(egui::Key::H),
            'I' => Some(egui::Key::I),
            'J' => Some(egui::Key::J),
            'K' => Some(egui::Key::K),
            'L' => Some(egui::Key::L),
            'M' => Some(egui::Key::M),
            'N' => Some(egui::Key::N),
            'O' => Some(egui::Key::O),
            'P' => Some(egui::Key::P),
            'Q' => Some(egui::Key::Q),
            'R' => Some(egui::Key::R),
            'S' => Some(egui::Key::S),
            'T' => Some(egui::Key::T),
            'U' => Some(egui::Key::U),
            'V' => Some(egui::Key::V),
            'W' => Some(egui::Key::W),
            'X' => Some(egui::Key::X),
            'Y' => Some(egui::Key::Y),
            'Z' => Some(egui::Key::Z),
            _ => None,
        }),
    };
    Ok((key, character))
}

#[cfg(test)]
mod tests {
    use super::{Backend, select_backend};

    #[test]
    fn prefers_connected_wayland_when_both_displays_exist() {
        assert_eq!(select_backend(true, true, true), Backend::Wayland);
    }

    #[test]
    fn falls_back_to_x11_when_wayland_connection_fails() {
        assert_eq!(select_backend(true, true, false), Backend::X11);
    }

    #[test]
    fn selects_x11_when_wayland_is_absent() {
        assert_eq!(select_backend(false, true, false), Backend::X11);
    }

    #[test]
    fn reports_unavailable_when_wayland_fails_without_x11() {
        assert_eq!(select_backend(true, false, false), Backend::Unavailable);
    }

    #[test]
    fn reports_unavailable_without_a_connected_display() {
        assert_eq!(select_backend(false, false, false), Backend::Unavailable);
    }
}
