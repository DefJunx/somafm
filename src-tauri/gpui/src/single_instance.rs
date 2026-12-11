//! Single instance: a second launch tells the running one to show its window, then exits.
//! Linux uses the same D-Bus name, path and method as tauri-plugin-single-instance, so the
//! Tauri and GPUI builds find each other. Elsewhere a local socket or named pipe does the
//! same job, but it does not see a running Tauri build (that one uses a named mutex).

/// Shared by the D-Bus name, the socket file name and the Windows pipe name.
const NAME: &str = "dev.defjunx.somafm.SingleInstance";

/// Keeps this instance's claim alive for the whole run.
#[cfg(target_os = "linux")]
pub type Claim = Option<zbus::blocking::Connection>;
#[cfg(not(target_os = "linux"))]
pub type Claim = ();

/// Claims the single-instance name. A second instance calls `on_show` in the first one and exits.
/// Without a session bus or a socket, the app launches normally.
#[cfg(target_os = "linux")]
pub fn claim(on_show: Box<dyn Fn() + Send + Sync>) -> Claim {
    use zbus::blocking::{Connection, connection};

    const PATH: &str = "/dev/defjunx/somafm/SingleInstance";

    /// Serves the D-Bus call a second launch makes by running the on-show callback.
    struct OnShow(Box<dyn Fn() + Send + Sync>);

    #[zbus::interface(name = "org.SingleInstance.DBus")]
    impl OnShow {
        fn execute_callback(&self, _argv: Vec<String>, _cwd: String) {
            (self.0)();
        }
    }

    let served = connection::Builder::session().and_then(|b| {
        b.name(NAME)?
            .replace_existing_names(false)
            .allow_name_replacements(false)
            .serve_at(PATH, OnShow(on_show))?
            .build()
    });
    match served {
        Ok(connection) => Some(connection),
        Err(zbus::Error::NameTaken) => {
            let forwarded = Connection::session().and_then(|c| {
                c.call_method(
                    Some(NAME),
                    PATH,
                    Some("org.SingleInstance.DBus"),
                    "ExecuteCallback",
                    &(Vec::<String>::new(), String::new()),
                )
            });
            match forwarded {
                Ok(_) => std::process::exit(0),
                Err(e) => {
                    eprintln!("could not reach the running instance: {e}");
                    std::process::exit(1)
                }
            }
        }
        Err(e) => {
            eprintln!("single instance unavailable, launching normally: {e}");
            None
        }
    }
}

#[cfg(not(target_os = "linux"))]
pub fn claim(on_show: Box<dyn Fn() + Send + Sync>) -> Claim {
    use interprocess::local_socket::{ListenerOptions, prelude::*};

    let name = match socket_name() {
        Ok(name) => name,
        Err(e) => {
            eprintln!("single instance unavailable, launching normally: {e}");
            return;
        }
    };
    // A connection that succeeds means a running instance is listening: that is the signal.
    if LocalSocketStream::connect(name.clone()).is_ok() {
        std::process::exit(0);
    }
    match ListenerOptions::new()
        .name(name)
        .try_overwrite(true)
        .create_sync()
    {
        Ok(listener) => {
            std::thread::spawn(move || {
                for _ in listener.incoming().flatten() {
                    on_show();
                }
            });
        }
        Err(e) => eprintln!("single instance unavailable, launching normally: {e}"),
    }
}

#[cfg(windows)]
fn socket_name() -> std::io::Result<interprocess::local_socket::Name<'static>> {
    use interprocess::local_socket::{GenericFilePath, prelude::*};
    format!(r"\\.\pipe\{NAME}").to_fs_name::<GenericFilePath>()
}

#[cfg(all(unix, not(target_os = "linux")))]
fn socket_name() -> std::io::Result<interprocess::local_socket::Name<'static>> {
    use interprocess::local_socket::{GenericFilePath, prelude::*};
    std::env::temp_dir()
        .join(format!("{NAME}.sock"))
        .to_fs_name::<GenericFilePath>()
}
