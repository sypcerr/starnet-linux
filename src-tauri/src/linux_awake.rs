// Each request owns a private session bus connection. Both desktop services
// release their inhibition when the requesting client disconnects, including
// on a crash. Keep it in AppState so hiding a window does not end the request.
use super::KeepAwakeStatus;
use dbus::blocking::Connection;
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(2);
const REASON: &str = "Keep StarNet scheduled work running";
const GNOME: &str = "org.gnome.SessionManager";
const POWER: &str = "org.freedesktop.PowerManagement.Inhibit";

struct Request {
    connection: Connection,
    service: &'static str,
    owner: String,
}

fn owner(connection: &Connection, service: &str) -> Result<String, dbus::Error> {
    let bus = connection.with_proxy("org.freedesktop.DBus", "/org/freedesktop/DBus", TIMEOUT);
    let (name,): (String,) = bus.method_call("org.freedesktop.DBus", "GetNameOwner", (service,))?;
    Ok(name)
}

impl Request {
    fn acquire() -> Result<Self, String> {
        let connection = Connection::new_session().map_err(|e| format!("Session bus: {e}"))?;
        let mut errors = Vec::new();
        for service in [GNOME, POWER] {
            let Ok(name) = owner(&connection, service) else {
                continue;
            };
            // Address the unique owner so a replacement daemon cannot inherit a stale assertion.
            let result: Result<(u32,), _> = if service == GNOME {
                // Inhibit suspend (4), leaving screen locking and blanking alone.
                connection.with_proxy(&*name, "/org/gnome/SessionManager", TIMEOUT)
                    .method_call(GNOME, "Inhibit", ("StarNet", 0u32, REASON, 4u32))
            } else {
                connection.with_proxy(&*name, "/org/freedesktop/PowerManagement/Inhibit", TIMEOUT)
                    .method_call(POWER, "Inhibit", ("StarNet", REASON))
            };
            match result {
                Ok(_) => return Ok(Self { connection, service, owner: name }),
                Err(error) => errors.push(error.to_string()),
            }
        }
        if errors.is_empty() {
            Err("No compatible power manager found. Check your desktop session.".into())
        } else {
            Err(errors.join(", "))
        }
    }

    fn active(&self) -> bool {
        owner(&self.connection, self.service).is_ok_and(|name| name == self.owner)
    }
}

pub(super) struct KeepAwakeState(Option<Request>);

impl KeepAwakeState {
    pub(super) fn new() -> Self {
        Self(None)
    }

    pub(super) fn status(&self) -> KeepAwakeStatus {
        let enabled = self.0.as_ref().is_some_and(Request::active);
        KeepAwakeStatus {
            desktop: true,
            supported: true,
            enabled,
            message: (self.0.is_some() && !enabled)
                .then(|| "Power manager disconnected. Enable Keep Computer Awake again.".into()),
        }
    }

    pub(super) fn set_enabled(&mut self, enabled: bool) -> Result<KeepAwakeStatus, String> {
        if !enabled {
            self.0 = None;
        } else if !self.0.as_ref().is_some_and(Request::active) {
            self.0 = None;
            self.0 = Some(Request::acquire()?);
        }
        Ok(self.status())
    }
}
