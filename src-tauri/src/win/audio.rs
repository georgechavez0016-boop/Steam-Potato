//! Volume and sound output. Switching output is manual only: we never change
//! it by ourselves.
#![allow(non_snake_case)]

use serde::Serialize;
use windows::core::{interface, IUnknown, IUnknown_Vtbl, GUID, HRESULT, PCWSTR};
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;

#[derive(Clone, Debug, Serialize)]
pub struct Output {
    pub id: String,
    pub name: String,
    pub default: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Volume {
    /// 0-100.
    pub level: u32,
    pub muted: bool,
}

struct ComGuard(bool);

impl ComGuard {
    fn init() -> Self {
        let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        Self(hr.is_ok())
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() };
        }
    }
}

unsafe fn enumerator() -> windows::core::Result<IMMDeviceEnumerator> {
    CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
}

unsafe fn endpoint_volume() -> windows::core::Result<IAudioEndpointVolume> {
    let dev = enumerator()?.GetDefaultAudioEndpoint(eRender, eConsole)?;
    dev.Activate(CLSCTX_ALL, None)
}

unsafe fn device_id(dev: &IMMDevice) -> windows::core::Result<String> {
    struct CoStr(windows::core::PWSTR);
    impl Drop for CoStr {
        fn drop(&mut self) {
            unsafe { CoTaskMemFree(Some(self.0 .0 as *const _)) };
        }
    }
    let p = CoStr(dev.GetId()?);
    Ok(p.0.to_string().unwrap_or_default())
}

pub fn get_volume() -> Option<Volume> {
    let _com = ComGuard::init();
    unsafe {
        let v = endpoint_volume().ok()?;
        let level = v.GetMasterVolumeLevelScalar().ok()?;
        let muted = v.GetMute().ok()?.as_bool();
        Some(Volume { level: (level * 100.0).round() as u32, muted })
    }
}

pub fn set_volume(level: u32) -> Option<Volume> {
    {
        let _com = ComGuard::init();
        unsafe {
            let v = endpoint_volume().ok()?;
            let _ = v.SetMasterVolumeLevelScalar(level.min(100) as f32 / 100.0, std::ptr::null());
        }
    }
    get_volume()
}

pub fn set_mute(muted: bool) -> Option<Volume> {
    {
        let _com = ComGuard::init();
        unsafe {
            let v = endpoint_volume().ok()?;
            let _ = v.SetMute(muted, std::ptr::null());
        }
    }
    get_volume()
}

/// Every active playback device (TV over HDMI, speakers, headset...).
pub fn outputs() -> Vec<Output> {
    unsafe { list().unwrap_or_default() }
}

unsafe fn list() -> windows::core::Result<Vec<Output>> {
    let _com = ComGuard::init();
    let en = enumerator()?;
    let default_id = en.GetDefaultAudioEndpoint(eRender, eConsole).and_then(|d| device_id(&d)).unwrap_or_default();
    let coll = en.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
    let mut out = Vec::new();
    for i in 0..coll.GetCount()? {
        let dev = coll.Item(i)?;
        let id = device_id(&dev)?;
        let store = dev.OpenPropertyStore(STGM_READ)?;
        let name = store.GetValue(&PKEY_Device_FriendlyName).map(|v| v.to_string()).unwrap_or_default();
        out.push(Output { default: id == default_id, id, name });
    }
    Ok(out)
}

// Windows has no public API to change the default output. Every audio
// switcher uses this undocumented interface, which has been stable since
// Windows 7. Only SetDefaultEndpoint is called; the rest are placeholders
// that keep the vtable in the right order.
#[interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait IPolicyConfig: IUnknown {
    fn GetMixFormat(&self, a: PCWSTR, b: *mut *mut core::ffi::c_void) -> HRESULT;
    fn GetDeviceFormat(&self, a: PCWSTR, b: i32, c: *mut *mut core::ffi::c_void) -> HRESULT;
    fn ResetDeviceFormat(&self, a: PCWSTR) -> HRESULT;
    fn SetDeviceFormat(&self, a: PCWSTR, b: *mut core::ffi::c_void, c: *mut core::ffi::c_void) -> HRESULT;
    fn GetProcessingPeriod(&self, a: PCWSTR, b: i32, c: *mut i64, d: *mut i64) -> HRESULT;
    fn SetProcessingPeriod(&self, a: PCWSTR, b: *mut i64) -> HRESULT;
    fn GetShareMode(&self, a: PCWSTR, b: *mut core::ffi::c_void) -> HRESULT;
    fn SetShareMode(&self, a: PCWSTR, b: *mut core::ffi::c_void) -> HRESULT;
    fn GetPropertyValue(&self, a: PCWSTR, b: *const core::ffi::c_void, c: *mut core::ffi::c_void) -> HRESULT;
    fn SetPropertyValue(&self, a: PCWSTR, b: *const core::ffi::c_void, c: *mut core::ffi::c_void) -> HRESULT;
    fn SetDefaultEndpoint(&self, id: PCWSTR, role: ERole) -> HRESULT;
    fn SetEndpointVisibility(&self, id: PCWSTR, visible: i32) -> HRESULT;
}

const CLSID_POLICY_CONFIG: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

/// Make a device the default for games, apps and calls.
pub fn set_output(id: &str) -> bool {
    let _com = ComGuard::init();
    unsafe {
        let Ok(pc) = CoCreateInstance::<_, IPolicyConfig>(&CLSID_POLICY_CONFIG, None, CLSCTX_ALL) else { return false };
        let w = windows::core::HSTRING::from(id);
        let mut ok = true;
        for role in [eConsole, eMultimedia, eCommunications] {
            ok &= pc.SetDefaultEndpoint(PCWSTR(w.as_ptr()), role).is_ok();
        }
        ok
    }
}
