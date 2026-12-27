//! T75.2: an audio output that was plugged in. Windows says that something changed (`IMMNotificationClient`, no
//! polling); what is connected then is compared with what was. An output counts once it has stayed for 2 seconds, once
//! until it is gone again and at most once a minute. What is connected at the start is no event.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// Unix milliseconds.
const SETTLE: i64 = 2_000;
const APART: i64 = 60_000;

#[derive(Debug, Default)]
struct Plug {
    /// Connected since; `None` = gone.
    since: Option<i64>,
    /// This connection has had its turn.
    told: bool,
    last_told: Option<i64>,
}

#[derive(Debug, Default)]
pub struct Plugs {
    known: HashMap<String, Plug>,
}

impl Plugs {
    /// What is connected when the watching begins.
    pub fn start(connected: &HashSet<String>) -> Plugs {
        Plugs { known: connected.iter().map(|id| (id.clone(), Plug { since: Some(0), told: true, last_told: None })).collect() }
    }

    /// What is connected now.
    pub fn seen(&mut self, connected: &HashSet<String>, now: i64) {
        for (id, plug) in &mut self.known {
            if !connected.contains(id) {
                plug.since = None;
                plug.told = false;
            }
        }
        for id in connected {
            let plug = self.known.entry(id.clone()).or_default();
            plug.since.get_or_insert(now);
        }
    }

    /// The outputs whose connection has just become an event, with the time it began.
    pub fn due(&mut self, now: i64) -> Vec<(String, i64)> {
        let mut out = Vec::new();
        for (id, plug) in &mut self.known {
            let Some(since) = plug.since.filter(|s| !plug.told && now - s >= SETTLE) else { continue };
            plug.told = true;
            if plug.last_told.is_none_or(|t| now - t >= APART) {
                plug.last_told = Some(now);
                out.push((id.clone(), since));
            }
        }
        out
    }

    /// Milliseconds until a connection may become an event.
    pub fn settles_in(&self, now: i64) -> Option<i64> {
        self.known.values().filter(|p| !p.told).filter_map(|p| p.since).map(|s| (s + SETTLE - now).max(0)).min()
    }
}

/// Whether "resume music" may start the player now. wanted: the output of the trigger, None for another trigger.
/// The music must not start from the speakers, and a playing one is left alone.
pub fn may_resume(wanted: Option<&str>, default: Option<&str>, playing: bool) -> bool {
    !playing && wanted.is_none_or(|id| default == Some(id))
}

/// Keeps Windows telling `changed` of every change of the audio devices, while it lives.
pub struct Watch {
    #[cfg(windows)]
    _stop: std::sync::mpsc::Sender<()>,
}

impl Watch {
    #[cfg(windows)]
    pub fn start(changed: Arc<tokio::sync::Notify>) -> Watch {
        let (stop, stopped) = std::sync::mpsc::channel::<()>();
        let _ = std::thread::Builder::new().name("aisana-outputs".into()).spawn(move || win::watch(changed, &stopped));
        Watch { _stop: stop }
    }

    #[cfg(not(windows))]
    pub fn start(_: Arc<tokio::sync::Notify>) -> Watch {
        Watch {}
    }
}

#[cfg(windows)]
mod win {
    use std::sync::Arc;

    use windows::core::{implement, PCWSTR};
    use windows::Win32::Foundation::PROPERTYKEY;
    use windows::Win32::Media::Audio::{EDataFlow, ERole, IMMDeviceEnumerator, IMMNotificationClient, IMMNotificationClient_Impl, MMDeviceEnumerator, DEVICE_STATE};
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED};

    #[implement(IMMNotificationClient)]
    struct Told(Arc<tokio::sync::Notify>);

    impl IMMNotificationClient_Impl for Told_Impl {
        fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> windows::core::Result<()> {
            self.0.notify_one();
            Ok(())
        }
        fn OnDeviceAdded(&self, _: &PCWSTR) -> windows::core::Result<()> {
            self.0.notify_one();
            Ok(())
        }
        fn OnDeviceRemoved(&self, _: &PCWSTR) -> windows::core::Result<()> {
            self.0.notify_one();
            Ok(())
        }
        fn OnDefaultDeviceChanged(&self, _: EDataFlow, _: ERole, _: &PCWSTR) -> windows::core::Result<()> {
            Ok(())
        }
        fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> windows::core::Result<()> {
            Ok(())
        }
    }

    /// Registers, then waits until the owner of the other end is dropped.
    pub fn watch(changed: Arc<tokio::sync::Notify>, stopped: &std::sync::mpsc::Receiver<()>) {
        // SAFETY: COM of this thread; the client is unregistered before the thread ends.
        unsafe {
            let initialised = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
            let client: IMMNotificationClient = Told(changed.clone()).into();
            match CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) {
                Ok(enumerator) if enumerator.RegisterEndpointNotificationCallback(&client).is_ok() => {
                    // What changed between the first look and the registration is looked at once.
                    changed.notify_one();
                    let _ = stopped.recv();
                    let _ = enumerator.UnregisterEndpointNotificationCallback(&client);
                }
                _ => tracing::warn!("automations: the audio devices cannot be watched"),
            }
            if initialised {
                CoUninitialize();
            }
        }
    }
}
