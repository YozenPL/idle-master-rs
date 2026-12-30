use eframe::egui::{Context, ViewportCommand, ViewportId};
use ksni::blocking::TrayMethods;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    ClientMessageEvent, ConnectionExt, EventMask, CLIENT_MESSAGE_EVENT,
};
use x11rb::wrapper::ConnectionExt as _;

static RESTORED: AtomicBool = AtomicBool::new(false);
static LAST_WINDOW: AtomicU32 = AtomicU32::new(0);

pub fn take_restored() -> bool {
    RESTORED.swap(false, Ordering::SeqCst)
}

pub struct Icon(Context);

pub type Handle = ksni::blocking::Handle<Icon>;

fn send(ctx: &Context, commands: &[ViewportCommand]) {
    for c in commands {
        ctx.send_viewport_cmd_to(ViewportId::ROOT, c.clone());
    }
    ctx.request_repaint_of(ViewportId::ROOT);
}

fn set_skip_taskbar(
    conn: &impl Connection,
    root: u32,
    window: u32,
    skip: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let net_wm_state = conn.intern_atom(false, b"_NET_WM_STATE")?.reply()?.atom;
    let skip_taskbar = conn
        .intern_atom(false, b"_NET_WM_STATE_SKIP_TASKBAR")?
        .reply()?
        .atom;
    let action: u32 = if skip { 1 } else { 0 }; // 1 = _NET_WM_STATE_ADD, 0 = _NET_WM_STATE_REMOVE
    let event = ClientMessageEvent {
        response_type: CLIENT_MESSAGE_EVENT,
        format: 32,
        sequence: 0,
        window,
        type_: net_wm_state,
        data: [action, skip_taskbar, 0, 0, 0].into(),
    };
    let mask = EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY;
    conn.send_event(false, root, mask, event)?;
    Ok(())
}

fn restore_x11_window() {
    let window = LAST_WINDOW.load(Ordering::SeqCst);
    if window == 0 {
        return;
    }
    if let Ok((conn, screen)) = x11rb::connect(None) {
        let root = conn.setup().roots[screen].root;
        let _ = set_skip_taskbar(&conn, root, window, false);
        let _ = conn.flush();
        let _ = conn.sync();
        let _ = conn.map_window(window);
        let _ = conn.flush();
    }
}

fn show(ctx: &Context) {
    restore_x11_window();
    RESTORED.store(true, Ordering::SeqCst);
    send(
        ctx,
        &[
            ViewportCommand::Visible(true),
            ViewportCommand::Minimized(false),
            ViewportCommand::Focus,
        ],
    );
}

impl ksni::Tray for Icon {
    fn id(&self) -> String {
        "idle-master-rs".into()
    }
    fn title(&self) -> String {
        "Idle Master RS".into()
    }
    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        let mut data = include_bytes!("../assets/icon.rgba").to_vec();
        // the tray protocol wants ARGB
        data.chunks_exact_mut(4).for_each(|p| p.rotate_right(1));
        vec![ksni::Icon { width: 64, height: 64, data }]
    }
    fn activate(&mut self, _x: i32, _y: i32) {
        show(&self.0);
    }
    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::StandardItem;
        vec![
            StandardItem {
                label: t!("Pokaż", "Show"),
                activate: Box::new(|icon: &mut Self| show(&icon.0)),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: t!("Zakończ", "Quit"),
                activate: Box::new(|icon: &mut Self| {
                    send(&icon.0, &[ViewportCommand::Close]);
                }),
                ..Default::default()
            }
            .into(),
        ]
    }
}

/// Fails when the desktop has no system tray.
pub fn spawn(ctx: Context) -> Result<Handle, ksni::Error> {
    Icon(ctx).spawn()
}

/// Synchronizes `_NET_WM_STATE_SKIP_TASKBAR` with the X server via `sync()`
/// BEFORE unmapping the window, eliminating the race condition with KWin.
pub fn withdraw(frame: &eframe::Frame) -> Result<(), Box<dyn std::error::Error>> {
    let window = match frame.window_handle()?.as_raw() {
        RawWindowHandle::Xlib(h) => u32::try_from(h.window)?,
        RawWindowHandle::Xcb(h) => h.window.get(),
        _ => return Err("not an X11 window".into()),
    };
    LAST_WINDOW.store(window, Ordering::SeqCst);
    let (conn, screen) = x11rb::connect(None)?;
    let root = conn.setup().roots[screen].root;
    set_skip_taskbar(&conn, root, window, true)?;
    conn.flush()?;
    conn.sync()?;
    conn.unmap_window(window)?;
    conn.flush()?;
    Ok(())
}
