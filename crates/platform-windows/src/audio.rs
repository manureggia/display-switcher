//! Audio backend: MMDevice for enumeration, IPolicyConfig (undocumented, same
//! interface used by DisplayMagician/AudioDeviceCmdlets) to set the default.

use com_policy_config::{IPolicyConfig, PolicyConfigClient};
use ds_core::{AudioBackend, AudioDevice, AudioKind, Error, Result};
use windows::core::PCWSTR;
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Media::Audio::{
    eCapture, eCommunications, eConsole, eMultimedia, eRender, EDataFlow, IMMDeviceEnumerator,
    MMDeviceEnumerator, DEVICE_STATE_ACTIVE,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL, COINIT_MULTITHREADED, STGM_READ,
};

pub struct WindowsAudio;

fn aerr(e: windows::core::Error) -> Error {
    Error::Audio(e.to_string())
}

fn flow(kind: AudioKind) -> EDataFlow {
    match kind {
        AudioKind::Playback => eRender,
        AudioKind::Recording => eCapture,
    }
}

/// COM must be initialised on every thread that uses it. Calling this more
/// than once per thread is fine; a different apartment model is not fatal.
fn init_com() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
}

fn enumerator() -> Result<IMMDeviceEnumerator> {
    init_com();
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }.map_err(aerr)
}

impl AudioBackend for WindowsAudio {
    fn devices(&self, kind: AudioKind) -> Result<Vec<AudioDevice>> {
        let en = enumerator()?;
        unsafe {
            let default_id = en
                .GetDefaultAudioEndpoint(flow(kind), eConsole)
                .and_then(|d| d.GetId())
                .ok()
                .map(|p| {
                    let s = p.to_string().unwrap_or_default();
                    CoTaskMemFree(Some(p.0 as _));
                    s
                });
            let coll = en
                .EnumAudioEndpoints(flow(kind), DEVICE_STATE_ACTIVE)
                .map_err(aerr)?;
            let mut out = Vec::new();
            for i in 0..coll.GetCount().map_err(aerr)? {
                let dev = coll.Item(i).map_err(aerr)?;
                let idp = dev.GetId().map_err(aerr)?;
                let id = idp.to_string().unwrap_or_default();
                CoTaskMemFree(Some(idp.0 as _));
                let name = dev
                    .OpenPropertyStore(STGM_READ)
                    .and_then(|s| s.GetValue(&PKEY_Device_FriendlyName))
                    .map(|v| {
                        v.Anonymous
                            .Anonymous
                            .Anonymous
                            .pwszVal
                            .to_string()
                            .unwrap_or_default()
                    })
                    .unwrap_or_else(|_| id.clone());
                out.push(AudioDevice {
                    is_default: default_id.as_deref() == Some(id.as_str()),
                    id,
                    name,
                    kind,
                });
            }
            Ok(out)
        }
    }

    fn set_default(&self, kind: AudioKind, id: &str) -> Result<()> {
        // Verify the endpoint is active first for a clear error.
        if !self.devices(kind)?.iter().any(|d| d.id == id) {
            return Err(Error::AudioDeviceMissing(id.to_string()));
        }
        init_com();
        let wide: Vec<u16> = id.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            let policy: IPolicyConfig =
                CoCreateInstance(&PolicyConfigClient, None, CLSCTX_ALL).map_err(aerr)?;
            // All three roles, otherwise apps using "communications" keep the old device.
            for role in [eConsole, eMultimedia, eCommunications] {
                policy
                    .SetDefaultEndpoint(PCWSTR(wide.as_ptr()), role)
                    .map_err(aerr)?;
            }
        }
        Ok(())
    }
}
