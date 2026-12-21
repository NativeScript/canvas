use napi::bindgen_prelude::Function;
use napi::threadsafe_function::UnknownReturnValue;
use napi::Result;
use napi_derive::napi;

pub type InterruptionCallback<'a> = Function<'a, bool, UnknownReturnValue>;

/// Calls `callback(true)` when another app takes the output device for exclusive use and
/// `callback(false)` once shared output is possible again. Returns false where the OS reports no
/// such interruptions. One watcher per process; later calls replace the callback.
#[napi(ts_args_type = "callback: (began: boolean) => void")]
pub fn watch_audio_interruptions(callback: InterruptionCallback) -> Result<bool> {
  imp::watch(callback)
}

#[cfg(not(target_os = "windows"))]
mod imp {
  use super::InterruptionCallback;
  use napi::Result;

  pub fn watch(_callback: InterruptionCallback<'_>) -> Result<bool> {
    Ok(false)
  }
}

#[cfg(target_os = "windows")]
mod imp {
  use std::sync::mpsc::{channel, Sender};
  use std::sync::{Mutex, OnceLock};
  use std::time::Duration;

  use napi::threadsafe_function::ThreadsafeFunctionCallMode;
  use napi::Result;
  use windows::core::{implement, BOOL, GUID, PCWSTR};
  use windows::Win32::Media::Audio::{
    eConsole, eRender, AudioSessionDisconnectReason, AudioSessionState, DisconnectReasonDeviceRemoval,
    DisconnectReasonExclusiveModeOverride, IAudioClient, IAudioSessionControl, IAudioSessionEvents,
    IAudioSessionEvents_Impl, IAudioSessionManager2, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator,
    AUDCLNT_SHAREMODE_SHARED,
  };
  use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL, COINIT_MULTITHREADED};

  use super::InterruptionCallback;

  type Notify = Box<dyn Fn(bool) + Send + Sync>;

  static NOTIFY: OnceLock<Mutex<Option<Notify>>> = OnceLock::new();

  pub fn watch(callback: InterruptionCallback<'_>) -> Result<bool> {
    let tsfn = callback.build_threadsafe_function::<bool>().weak::<true>().build_callback(|ctx| Ok(ctx.value))?;
    let slot = NOTIFY.get_or_init(|| {
      std::thread::Builder::new().name("audio-interruptions".into()).spawn(run).ok();
      Mutex::new(None)
    });
    *slot.lock().unwrap() = Some(Box::new(move |began| {
      tsfn.call(began, ThreadsafeFunctionCallMode::NonBlocking);
    }));
    Ok(true)
  }

  fn notify(began: bool) {
    if let Some(notify) = NOTIFY.get().and_then(|slot| slot.lock().ok()).as_deref().and_then(|n| n.as_ref()) {
      notify(began);
    }
  }

  #[implement(IAudioSessionEvents)]
  struct Events(Mutex<Sender<AudioSessionDisconnectReason>>);

  impl IAudioSessionEvents_Impl for Events_Impl {
    fn OnDisplayNameChanged(&self, _: &PCWSTR, _: *const GUID) -> windows::core::Result<()> {
      Ok(())
    }
    fn OnIconPathChanged(&self, _: &PCWSTR, _: *const GUID) -> windows::core::Result<()> {
      Ok(())
    }
    fn OnSimpleVolumeChanged(&self, _: f32, _: BOOL, _: *const GUID) -> windows::core::Result<()> {
      Ok(())
    }
    fn OnChannelVolumeChanged(&self, _: u32, _: *const f32, _: u32, _: *const GUID) -> windows::core::Result<()> {
      Ok(())
    }
    fn OnGroupingParamChanged(&self, _: *const GUID, _: *const GUID) -> windows::core::Result<()> {
      Ok(())
    }
    fn OnStateChanged(&self, _: AudioSessionState) -> windows::core::Result<()> {
      Ok(())
    }
    fn OnSessionDisconnected(&self, reason: AudioSessionDisconnectReason) -> windows::core::Result<()> {
      let _ = self.0.lock().unwrap().send(reason);
      Ok(())
    }
  }

  fn default_device() -> windows::core::Result<IMMDevice> {
    unsafe {
      let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
      enumerator.GetDefaultAudioEndpoint(eRender, eConsole)
    }
  }

  // The process's default session, which cpal's streams join.
  fn session() -> windows::core::Result<IAudioSessionControl> {
    unsafe {
      let manager: IAudioSessionManager2 = default_device()?.Activate(CLSCTX_ALL, None)?;
      manager.GetAudioSessionControl(None, 0)
    }
  }

  // A shared-mode client initializes only once no other app holds the device exclusively.
  fn shared_output_available() -> bool {
    unsafe {
      let Ok(device) = default_device() else { return false };
      let Ok(client) = device.Activate::<IAudioClient>(CLSCTX_ALL, None) else { return false };
      let Ok(format) = client.GetMixFormat() else { return false };
      let ok = client.Initialize(AUDCLNT_SHAREMODE_SHARED, 0, 1_000_000, 0, format, None).is_ok();
      CoTaskMemFree(Some(format as *const _));
      ok
    }
  }

  fn run() {
    unsafe {
      if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
        return;
      }
    }
    loop {
      let (tx, rx) = channel();
      let events: IAudioSessionEvents = Events(Mutex::new(tx)).into();
      let control = match session() {
        Ok(control) => control,
        // No endpoint yet (or an app container without MMDevice access): look again later.
        Err(_) => {
          std::thread::sleep(Duration::from_secs(5));
          continue;
        }
      };
      if unsafe { control.RegisterAudioSessionNotification(&events) }.is_err() {
        return;
      }
      let reason = rx.recv();
      unsafe {
        let _ = control.UnregisterAudioSessionNotification(&events);
      }
      match reason {
        Ok(reason) if reason == DisconnectReasonExclusiveModeOverride => {
          notify(true);
          while !shared_output_available() {
            std::thread::sleep(Duration::from_secs(1));
          }
          notify(false);
        }
        // The default device changed; the session on the new one is watched next.
        Ok(reason) if reason == DisconnectReasonDeviceRemoval => {}
        _ => std::thread::sleep(Duration::from_secs(1)),
      }
    }
  }
}
