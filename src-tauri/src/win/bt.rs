//! Bluetooth pairing from the couch: scan for nearby devices that are in
//! pairing mode and pair one with a button press.

use serde::Serialize;
use std::collections::HashMap;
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

static WATCHER: Mutex<Option<DeviceWatcher>> = Mutex::new(None);
static FOUND: Mutex<Option<HashMap<String, BtDevice>>> = Mutex::new(None);

// Classic Bluetooth and Bluetooth LE protocol ids, unpaired devices only.
const AQS: &str = "(System.Devices.Aep.ProtocolId:=\"{e0cbf06c-cd8b-4647-bb8a-263b43f0f974}\" OR System.Devices.Aep.ProtocolId:=\"{bb7bb05e-5972-42b5-94fc-76eaa7084d49}\") AND System.Devices.Aep.IsPaired:=System.StructuredQueryType.Boolean#False";

fn looks_like_controller(name: &str) -> bool {
    let n = name.to_lowercase();
    ["controller", "gamepad", "dualsense", "dualshock", "joy-con", "pro controller", "8bitdo", "steam"].iter().any(|k| n.contains(k))
}

fn publish() {
    let mut list: Vec<BtDevice> = FOUND.lock().unwrap().as_ref().map(|m| m.values().cloned().collect()).unwrap_or_default();
    // Controllers first, then by name.
    list.sort_by(|a, b| b.controller.cmp(&a.controller).then(a.name.cmp(&b.name)));
    crate::state::emit_main("bt-devices", serde_json::to_value(list).unwrap_or_default());
}

/// Start listening for devices. Results arrive as `bt-devices` events.
pub fn start_scan() -> windows::core::Result<()> {
    stop_scan();
    *FOUND.lock().unwrap() = Some(HashMap::new());
    let w = DeviceInformation::CreateWatcherWithKindAqsFilterAndAdditionalProperties(
        &HSTRING::from(AQS),
        None::<&IIterable<HSTRING>>,
        DeviceInformationKind::AssociationEndpoint,
    )?;
    w.Added(&TypedEventHandler::<DeviceWatcher, DeviceInformation>::new(|_, info| {
        if let Some(info) = info.as_ref() {
            let name = info.Name()?.to_string();
            if !name.trim().is_empty() {
                let id = info.Id()?.to_string();
                let dev = BtDevice { controller: looks_like_controller(&name), id: id.clone(), name };
                FOUND.lock().unwrap().get_or_insert_with(HashMap::new).insert(id, dev);
                publish();
            }
        }
        Ok(())
    }))?;
    w.Removed(&TypedEventHandler::<DeviceWatcher, DeviceInformationUpdate>::new(|_, up| {
        if let Some(up) = up.as_ref() {
            let id = up.Id()?.to_string();
            FOUND.lock().unwrap().get_or_insert_with(HashMap::new).remove(&id);
            publish();
        }
        Ok(())
    }))?;
    // Updated must have a handler or the watcher never reports Added.
    w.Updated(&TypedEventHandler::<DeviceWatcher, DeviceInformationUpdate>::new(|_, _| Ok(())))?;
    w.Start()?;
    *WATCHER.lock().unwrap() = Some(w);
    Ok(())
}

pub fn stop_scan() {
    if let Some(w) = WATCHER.lock().unwrap().take() {
        let _ = w.Stop();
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
        FOUND.lock().unwrap().get_or_insert_with(HashMap::new).remove(id);
        publish();
        "paired".into()
    } else {
        format!("failed ({})", status.0)
    })
}
