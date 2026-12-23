//! GNOME/Wayland capture. Wayland hides the global cursor from applications, so the
//! PixelTrail Shell extension reports it over the session bus while this name is owned.

use std::collections::HashMap;
use std::sync::mpsc::{self, SyncSender};
use std::time::Duration;

use pixeltrail_core::{Event, Layout, Monitor, Sample};
use zbus::OwnedVariant;
use zbus::fdo::{DBusProxy, Error as BusError};
use zbus::message::Header;

use super::{Handle, Message, Panel, Sender};

const NAME: &str = "io.github.mustafarikan.PixelTrail";
const INTERFACE: &str = "io.github.mustafarikan.PixelTrail1";
const PATH: &str = "/io/github/mustafarikan/PixelTrail";
const MAX_BATCH: usize = 4096;

pub const NOT_CONNECTED_HINT: &str = "\
No data from GNOME Shell yet. Install the extension with scripts/install-gnome-extension.sh,
then log out and back in.";

type StatusReply = (u64, u64, u64, u64, u32, u32, Vec<u8>);

struct Service {
    sender: Sender,
    /// Unique bus name of GNOME Shell, the only accepted caller.
    shell: String,
}

impl Service {
    fn check(&self, header: &Header<'_>) -> zbus::fdo::Result<()> {
        if header.sender().is_some_and(|s| s.as_str() == self.shell) {
            Ok(())
        } else {
            Err(BusError::AccessDenied(
                "only GNOME Shell may call this".into(),
            ))
        }
    }
}

// spawn = false keeps calls in the order the extension sent them.
#[zbus::interface(name = "io.github.mustafarikan.PixelTrail1", spawn = false)]
impl Service {
    fn layout(
        &self,
        #[zbus(header)] header: Header<'_>,
        monitors: Vec<(String, f64, f64, f64, f64, f64)>,
    ) -> zbus::fdo::Result<()> {
        self.check(&header)?;
        let monitors = monitors
            .into_iter()
            .map(|(name, x, y, width, height, scale)| Monitor {
                name,
                x,
                y,
                width,
                height,
                scale,
            })
            .collect();
        let layout = Layout::new(monitors).map_err(|e| BusError::InvalidArgs(e.to_string()))?;
        self.sender.send(Event::Layout(layout));
        Ok(())
    }

    fn motion(
        &self,
        #[zbus(header)] header: Header<'_>,
        samples: Vec<(u64, f64, f64)>,
    ) -> zbus::fdo::Result<()> {
        self.check(&header)?;
        if samples.len() > MAX_BATCH {
            return Err(BusError::InvalidArgs("too many samples".into()));
        }
        for (time_us, x, y) in samples {
            self.sender.send(Event::Motion(Sample { time_us, x, y }));
        }
        Ok(())
    }

    /// `lost` is negative when unknown.
    fn gap(
        &self,
        #[zbus(header)] header: Header<'_>,
        reason: String,
        lost: i64,
    ) -> zbus::fdo::Result<()> {
        self.check(&header)?;
        if reason.len() > 64 {
            return Err(BusError::InvalidArgs("reason too long".into()));
        }
        self.sender.send(Event::Gap {
            reason,
            lost: lost.try_into().ok(),
        });
        Ok(())
    }

    /// Visited pixels, all pixels, distance, active milliseconds, then a map of the desktop.
    fn status(
        &self,
        #[zbus(header)] header: Header<'_>,
        width: u32,
    ) -> zbus::fdo::Result<StatusReply> {
        self.check(&header)?;
        let (reply, answer) = mpsc::channel();
        let _ = self.sender.events.send(Message::Status { width, reply });
        let s = answer
            .recv_timeout(Duration::from_secs(2))
            .map_err(|_| BusError::Failed("the engine is busy".into()))?;
        Ok((
            s.observed,
            s.total,
            s.distance_px,
            s.active_ms,
            s.width,
            s.height,
            s.map,
        ))
    }

    /// Open to the whole session: stopping reveals nothing.
    fn stop(&self) {
        self.sender.send(Event::Stop);
    }
}

const EXTENSION: &str = "pixeltrail@mustafarikan.dev";
/// ExtensionState.ACTIVE in GNOME Shell.
const ACTIVE: f64 = 1.0;

pub fn is_running() -> crate::Result<bool> {
    zbus::block_on(async {
        let connection = zbus::Connection::session().await?;
        let bus = DBusProxy::new(&connection).await?;
        Ok(bus.name_has_owner(NAME.try_into()?).await?)
    })
}

pub fn stop() -> crate::Result<()> {
    zbus::block_on(async {
        let connection = zbus::Connection::session().await?;
        connection
            .call_method(Some(NAME), PATH, Some(INTERFACE), "Stop", &())
            .await
            .map_err(|e| format!("cannot stop tracking: {e}"))?;
        Ok(())
    })
}

/// Why capture cannot work right now, as a code the interface explains.
pub fn problem() -> crate::Result<Option<&'static str>> {
    zbus::block_on(async {
        let connection = zbus::Connection::session().await?;
        let reply = connection
            .call_method(
                Some("org.gnome.Shell"),
                "/org/gnome/Shell",
                Some("org.gnome.Shell.Extensions"),
                "GetExtensionInfo",
                &EXTENSION,
            )
            .await;
        let Ok(reply) = reply else {
            return Ok(Some("no-gnome-shell"));
        };
        let info: HashMap<String, OwnedVariant> = reply.body().deserialize()?;
        Ok(match info.get("state").map(f64::try_from) {
            Some(Ok(ACTIVE)) => None,
            Some(_) => Some("extension-disabled"),
            None => Some("extension-missing"),
        })
    })
}

type Properties = HashMap<String, OwnedVariant>;
type Crtc = (u32, i64, i32, i32, i32, i32, i32, u32, Vec<u32>, Properties);
type Output = (
    u32,
    i64,
    i32,
    Vec<u32>,
    String,
    Vec<u32>,
    Vec<u32>,
    Properties,
);
type Mode = (u32, i64, u32, u32, f64, u32);

/// Physical sizes of the connected displays, as their makers report them.
pub fn panels() -> crate::Result<Vec<Panel>> {
    zbus::block_on(async {
        let connection = zbus::Connection::session().await?;
        let reply = connection
            .call_method(
                Some("org.gnome.Mutter.DisplayConfig"),
                "/org/gnome/Mutter/DisplayConfig",
                Some("org.gnome.Mutter.DisplayConfig"),
                "GetResources",
                &(),
            )
            .await?;
        let (_, _, outputs, _, _, _): (u32, Vec<Crtc>, Vec<Output>, Vec<Mode>, i32, i32) =
            reply.body().deserialize()?;
        let panels = outputs.iter().filter_map(|output| {
            let text = |key| <&str>::try_from(output.7.get(key)?).ok();
            let number = |key| i32::try_from(output.7.get(key)?).ok();
            Some(Panel {
                // Built the same way by the extension.
                name: format!(
                    "{} {} {}",
                    text("vendor")?,
                    text("product")?,
                    text("serial")?
                ),
                width_mm: number("width-mm")?,
                height_mm: number("height-mm")?,
                built_in: ["eDP", "LVDS", "DSI"].contains(&text("connector-type")?),
            })
        });
        Ok(panels.collect())
    })
}

pub fn start(events: SyncSender<Message>) -> crate::Result<Handle> {
    zbus::block_on(async {
        let connection = zbus::Connection::session().await?;
        let shell = DBusProxy::new(&connection)
            .await?
            .get_name_owner("org.gnome.Shell".try_into()?)
            .await
            .map_err(|_| "GNOME Shell is not running in this session")?
            .to_string();
        let sender = Sender::new(events);
        let lost = sender.lost.clone();
        let events = sender.events.clone();
        connection
            .object_server()
            .at(PATH, Service { sender, shell })
            .await?;
        // Last: owning the name is what tells the extension to start.
        connection.request_name(NAME).await?;
        // Logging out ends the session bus but not always this process. Without a bus it could
        // neither record nor be stopped, yet would keep the next recorder from starting.
        let bus = connection.clone();
        std::thread::spawn(move || {
            zbus::block_on(bus.closed());
            let _ = events.send(Message::Capture(Event::Stop));
        });
        Ok(Handle {
            lost,
            _connection: connection,
        })
    })
}
