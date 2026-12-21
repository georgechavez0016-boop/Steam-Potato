//! Bluetooth pairing from the couch: scan for nearby devices that are in
//! pairing mode and pair one with a button press.

use serde::Serialize;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use windows::core::HSTRING;
use windows::Devices::Enumeration::*;
use windows_collections::IIterable;
use windows::Foundation::TypedEventHandler;

#[derive(Clone, Debug, Serialize)]
pub struct BtDevice {
    pub id: String,
    pub name: String,
    /// True when the name looks like a game controller.
    pub controller: bool,
}

struct ActiveWatcher {
    watcher: DeviceWatcher,
    added: i64,
    removed: i64,
    updated: i64,
}

static WATCHER: Mutex<Option<ActiveWatcher>> = Mutex::new(None);
static FOUND: Mutex<Option<HashMap<String, BtDevice>>> = Mutex::new(None);
static SCANNING: AtomicBool = AtomicBool::new(false);

// Classic Bluetooth and Bluetooth LE protocol ids, unpaired devices only.
const AQS: &str = "(System.Devices.Aep.ProtocolId:=\"{e0cbf06c-cd8b-4647-bb8a-263b43f0f974}\" OR System.Devices.Aep.ProtocolId:=\"{bb7bb05e-5972-42b5-94fc-76eaa7084d49}\") AND System.Devices.Aep.IsPaired:=System.StructuredQueryType.Boolean#False";

fn looks_like_controller(name: &str) -> bool {
    let n = name.to_lowercase();
    ["controller", "gamepad", "dualsense", "dualshock", "joy-con", "pro controller", "8bitdo", "steam"].iter().any(|k| n.contains(k))
}

fn publish() {
    let Ok(guard) = FOUND.lock() else { return };
    let mut list: Vec<BtDevice> = guard.as_ref().map(|m| m.values().cloned().collect()).unwrap_or_default();
    drop(guard);
    // Controllers first, then by name.
    list.sort_by(|a, b| b.controller.cmp(&a.controller).then(a.name.cmp(&b.name)));
    crate::state::emit_main("bt-devices", serde_json::to_value(list).unwrap_or_default());
}

/// Start listening for devices. Results arrive as `bt-devices` events.
pub fn start_scan() -> windows::core::Result<()> {
    stop_scan();
    if let Ok(mut found) = FOUND.lock() {
        *found = Some(HashMap::new());
    }
    SCANNING.store(true, Ordering::SeqCst);
    let w = DeviceInformation::CreateWatcherWithKindAqsFilterAndAdditionalProperties(
        &HSTRING::from(AQS),
        None::<&IIterable<HSTRING>>,
        DeviceInformationKind::AssociationEndpoint,
    )?;
    let added = w.Added(&TypedEventHandler::<DeviceWatcher, DeviceInformation>::new(|_, info| {
        if !SCANNING.load(Ordering::SeqCst) {
            return Ok(());
        }
        if let Some(info) = info.as_ref() {
            let name = info.Name()?.to_string();
            if !name.trim().is_empty() {
                let id = info.Id()?.to_string();
                let dev = BtDevice { controller: looks_like_controller(&name), id: id.clone(), name };
                if let Ok(mut found) = FOUND.lock() {
                    found.get_or_insert_with(HashMap::new).insert(id, dev);
                }
                publish();
            }
        }
        Ok(())
    }))?;
    let removed = w.Removed(&TypedEventHandler::<DeviceWatcher, DeviceInformationUpdate>::new(|_, up| {
        if !SCANNING.load(Ordering::SeqCst) {
            return Ok(());
        }
        if let Some(up) = up.as_ref() {
            let id = up.Id()?.to_string();
            if let Ok(mut found) = FOUND.lock() {
                found.get_or_insert_with(HashMap::new).remove(&id);
            }
            publish();
        }
        Ok(())
    }))?;
    // Updated must have a handler or the watcher never reports Added.
    let updated = w.Updated(&TypedEventHandler::<DeviceWatcher, DeviceInformationUpdate>::new(|_, _| Ok(())))?;
    if let Err(e) = w.Start() {
        SCANNING.store(false, Ordering::SeqCst);
        let _ = w.RemoveAdded(added);
        let _ = w.RemoveRemoved(removed);
        let _ = w.RemoveUpdated(updated);
        return Err(e);
    }
    if let Ok(mut guard) = WATCHER.lock() {
        *guard = Some(ActiveWatcher { watcher: w, added, removed, updated });
    }
    Ok(())
}

pub fn stop_scan() {
    SCANNING.store(false, Ordering::SeqCst);
    if let Ok(mut guard) = WATCHER.lock() {
        if let Some(active) = guard.take() {
            let _ = active.watcher.RemoveAdded(active.added);
            let _ = active.watcher.RemoveRemoved(active.removed);
            let _ = active.watcher.RemoveUpdated(active.updated);
            let _ = active.watcher.Stop();
        }
    }
}

/// Pair a device found by the scan. Accepts "just works" and PIN-confirm
/// pairing, which is what controllers use. Returns a short status word.
pub fn pair(id: &str) -> String {
    match pair_inner(id) {
        Ok(s) => s,
        Err(e) => format!("error: {}", e.message()),
    }
}

fn pair_inner(id: &str) -> windows::core::Result<String> {
    let info = DeviceInformation::CreateFromIdAsync(&HSTRING::from(id))?.join()?;
    let custom = info.Pairing()?.Custom()?;
    let token = custom.PairingRequested(&TypedEventHandler::<DeviceInformationCustomPairing, DevicePairingRequestedEventArgs>::new(|_, args| {
        if let Some(a) = args.as_ref() {
            a.Accept()?;
        }
        Ok(())
    }))?;
    let kinds = DevicePairingKinds::ConfirmOnly | DevicePairingKinds::ConfirmPinMatch | DevicePairingKinds::DisplayPin;
    let result = custom.PairAsync(kinds)?.join()?;
    let _ = custom.RemovePairingRequested(token);
    let status = result.Status()?;
    Ok(if status == DevicePairingResultStatus::Paired || status == DevicePairingResultStatus::AlreadyPaired {
        if let Ok(mut found) = FOUND.lock() {
            found.get_or_insert_with(HashMap::new).remove(id);
        }
        publish();
        "paired".into()
    } else {
        format!("failed ({})", status.0)
    })
}
