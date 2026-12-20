//! Read-only WASAPI diagnostics. Observe just this process, never adjust the
//! endpoint, another session or a user's mixer preferences.
use windows::{
    Win32::{
        Media::Audio::{
            AudioSessionStateActive, DEVICE_STATE_ACTIVE, Endpoints::IAudioEndpointVolume,
            IAudioSessionControl2, IAudioSessionManager2, IMMDevice, IMMDeviceEnumerator,
            ISimpleAudioVolume, MMDeviceEnumerator, eRender,
        },
        System::Com::{
            CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
        },
    },
    core::{Interface, Result},
};

pub struct Level {
    pub muted: bool,
    #[cfg(test)]
    pub peak: f32,
}

pub(super) struct Apartment(std::marker::PhantomData<*mut ()>);
impl Apartment {
    pub(super) fn enter() -> Result<Self> {
        // The playback worker enters MTA *before* CPAL can select STA.
        // Pair every successful CoInitializeEx, including S_FALSE, on the same thread.
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        }
        Ok(Self(std::marker::PhantomData))
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: constructed only for a successful CoInitializeEx on this thread.
        unsafe { CoUninitialize() }
    }
}

pub fn current() -> Result<Option<Level>> {
    // SAFETY: all returned interfaces are owned and released in this apartment.
    unsafe {
        let _guard = Apartment::enter()?;
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let outputs = devices.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        for index in 0..outputs.GetCount()? {
            if let Ok(device) = outputs.Item(index)
                && let Ok(Some(level)) = session(&device)
            {
                return Ok(Some(level));
            }
        }
        Ok(None)
    }
}

fn session(device: &IMMDevice) -> Result<Option<Level>> {
    // SAFETY: the enumerator holds an active endpoint. All COM results are
    // checked, including sessions expiring while the list is being walked.
    unsafe {
        let manager: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None)?;
        let list = manager.GetSessionEnumerator()?;
        for index in 0..list.GetCount()? {
            let control: IAudioSessionControl2 = list.GetSession(index)?.cast()?;
            if control.GetProcessId()? != std::process::id()
                || control.GetState()? != AudioSessionStateActive
            {
                continue;
            }
            let mix: ISimpleAudioVolume = control.cast()?;
            let endpoint: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None)?;
            let muted = mix.GetMute()?.as_bool()
                || mix.GetMasterVolume()? == 0.
                || endpoint.GetMute()?.as_bool()
                || endpoint.GetMasterVolumeLevelScalar()? == 0.;
            return Ok(Some(Level {
                muted,
                #[cfg(test)]
                peak: control
                    .cast::<windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation>()?
                    .GetPeakValue()?,
            }));
        }
        Ok(None)
    }
}
