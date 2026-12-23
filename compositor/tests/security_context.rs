//! End-to-end test of `wp_security_context_manager_v1` against the real
//! `skew-compositor` binary (headless backend, no GPU, no X server).
//!
//! A normal client must see the privileged globals. A client that connects
//! through a security-context listener must not, but must still see the
//! ordinary desktop globals.

use std::{
    fs,
    io::Read,
    os::unix::{
        io::AsFd,
        net::{UnixListener, UnixStream},
    },
    path::PathBuf,
    process::{Child, Command, Stdio},
    thread::sleep,
    time::{Duration, Instant},
};

use wayland_client::{
    protocol::wl_registry::{self, WlRegistry},
    Connection, Dispatch, EventQueue, QueueHandle,
};
use wayland_protocols::wp::security_context::v1::client::{
    wp_security_context_manager_v1::WpSecurityContextManagerV1,
    wp_security_context_v1::WpSecurityContextV1,
};

/// Globals only the compositor's own clients (shell, portal backend, panels) may use.
const PRIVILEGED: [&str; 4] = [
    "zskew_shell_manager_v1",
    "zwlr_screencopy_manager_v1",
    "zwlr_layer_shell_v1",
    "wp_security_context_manager_v1",
];

/// Globals every application needs; sandboxed clients must still see them.
const ORDINARY: [&str; 4] = ["wl_compositor", "xdg_wm_base", "wl_shm", "wl_seat"];

/// Registry events collected by one connection.
#[derive(Default)]
struct App {
    globals: Vec<(u32, String, u32)>,
}

impl Dispatch<WlRegistry, ()> for App {
    fn event(
        state: &mut Self,
        _registry: &WlRegistry,
        event: wl_registry::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        {
            state.globals.push((name, interface, version));
        }
    }
}

// The security-context objects send no events.
wayland_client::delegate_noop!(App: WpSecurityContextManagerV1);
wayland_client::delegate_noop!(App: WpSecurityContextV1);

/// One client connection with its event queue and registry.
struct Client {
    /// Kept alive so the connection outlives its event queue.
    #[allow(dead_code)]
    conn: Connection,
    queue: EventQueue<App>,
    app: App,
    registry: WlRegistry,
}

impl Client {
    fn connect(conn: Connection) -> Self {
        let mut queue = conn.new_event_queue();
        let registry = conn.display().get_registry(&queue.handle(), ());
        let mut app = App::default();
        queue.roundtrip(&mut app).expect("registry roundtrip");
        Self {
            conn,
            queue,
            app,
            registry,
        }
    }

    fn interfaces(&self) -> Vec<&str> {
        self.app
            .globals
            .iter()
            .map(|(_, i, _)| i.as_str())
            .collect()
    }

    fn roundtrip(&mut self) {
        self.queue.roundtrip(&mut self.app).expect("roundtrip");
    }
}

/// Owns the compositor process and its runtime directory; cleans both up on
/// drop, including when an assertion panics.
struct Compositor {
    child: Child,
    dir: PathBuf,
    log: PathBuf,
    wayland_socket: PathBuf,
}

impl Compositor {
    fn start() -> Self {
        let dir = std::env::temp_dir().join(format!("skew-sc-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("config/skew")).unwrap();
        fs::write(
            dir.join("config/skew/compositor.toml"),
            "[general]\nxwayland = false\n",
        )
        .unwrap();
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
        let log = dir.join("compositor.log");

        let child = Command::new(env!("CARGO_BIN_EXE_skew-compositor"))
            .args(["--backend", "headless", "--output", "1280x720"])
            .env("XDG_RUNTIME_DIR", &dir)
            .env("XDG_CONFIG_HOME", dir.join("config"))
            .env("RUST_LOG", "info")
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("SKEW_SOCKET")
            .stdin(Stdio::null())
            // tracing writes to stdout; keep both streams in the log for assertions.
            .stdout(fs::File::create(&log).unwrap())
            .stderr(fs::OpenOptions::new().append(true).open(&log).unwrap())
            .spawn()
            .expect("spawn skew-compositor");
        // The guard exists before anything can panic, so the process is always reaped.
        let mut compositor = Self {
            child,
            dir: dir.clone(),
            log,
            wayland_socket: PathBuf::new(),
        };

        // The IPC socket is named after the Wayland socket: skew-<wayland>.sock.
        let deadline = Instant::now() + Duration::from_secs(20);
        let name = loop {
            if let Some(status) = compositor.child.try_wait().unwrap() {
                panic!(
                    "compositor exited early ({status:?}):\n{}",
                    compositor.log()
                );
            }
            let found = fs::read_dir(&dir).unwrap().filter_map(|e| {
                let name = e.ok()?.file_name().into_string().ok()?;
                let wayland = name.strip_prefix("skew-")?.strip_suffix(".sock")?;
                Some(wayland.to_owned())
            });
            if let Some(name) = found.into_iter().next() {
                break name;
            }
            assert!(
                Instant::now() < deadline,
                "compositor did not start:\n{}",
                compositor.log()
            );
            sleep(Duration::from_millis(100));
        };
        compositor.wayland_socket = dir.join(name);
        compositor
    }

    fn connect(&self) -> Connection {
        Connection::from_socket(UnixStream::connect(&self.wayland_socket).unwrap())
            .expect("connect to compositor")
    }

    fn log(&self) -> String {
        let mut text = String::new();
        if let Ok(mut file) = fs::File::open(&self.log) {
            let _ = file.read_to_string(&mut text);
        }
        text
    }
}

impl Drop for Compositor {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn has_all(names: &[&str], wanted: &[&str]) -> Vec<String> {
    wanted
        .iter()
        .filter(|w| !names.contains(w))
        .map(|w| w.to_string())
        .collect()
}

#[test]
fn sandboxed_clients_do_not_see_privileged_globals() {
    let compositor = Compositor::start();

    // 1. A normal client sees the privileged globals.
    let mut normal = Client::connect(compositor.connect());
    let missing = has_all(&normal.interfaces(), &PRIVILEGED);
    assert!(
        missing.is_empty(),
        "normal client is missing privileged globals {missing:?}; advertised: {:?}",
        normal.interfaces()
    );

    // 2. Create a security context: the compositor listens on `listener_path`
    //    and marks every client accepted there as sandboxed.
    let listener_path = compositor.dir.join("sandbox.sock");
    let listener = UnixListener::bind(&listener_path).unwrap();
    // Closing the write end (the sandbox's side) would end the context; keep it open.
    let (close_read, _close_write) = std::io::pipe().unwrap();

    let manager_name = normal
        .app
        .globals
        .iter()
        .find(|(_, i, _)| i == "wp_security_context_manager_v1")
        .map(|(name, _, _)| *name)
        .expect("security context manager advertised");
    let qh = normal.queue.handle();
    let manager: WpSecurityContextManagerV1 = normal.registry.bind(manager_name, 1, &qh, ());
    let context: WpSecurityContextV1 =
        manager.create_listener(listener.as_fd(), close_read.as_fd(), &qh, ());
    context.set_sandbox_engine("org.skewlinux.test".to_string());
    context.set_app_id("test.app".to_string());
    context.commit();
    manager.destroy();
    normal.roundtrip();

    // 3. A client connecting through the listener must not see the privileged globals...
    let sandboxed = Client::connect(
        Connection::from_socket(UnixStream::connect(&listener_path).unwrap()).unwrap(),
    );
    let names = sandboxed.interfaces();
    for privileged in PRIVILEGED {
        assert!(
            !names.contains(&privileged),
            "sandboxed client sees {privileged}; advertised: {names:?}"
        );
    }
    // ...but still gets the ordinary desktop globals.
    let missing = has_all(&names, &ORDINARY);
    assert!(
        missing.is_empty(),
        "sandboxed client is missing ordinary globals {missing:?}; advertised: {names:?}"
    );

    // 4. The compositor logged the context with its metadata.
    let log = compositor.log();
    assert!(
        log.contains("security context created") && log.contains("Some(\"test.app\")"),
        "security context not logged:\n{log}"
    );

    // The normal client still sees everything after the sandbox connected.
    let missing = has_all(&normal.interfaces(), &PRIVILEGED);
    assert!(missing.is_empty(), "normal client lost {missing:?}");
}
