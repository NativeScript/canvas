use std::{
    ffi::c_void,
    fmt,
    sync::{
        atomic::{AtomicBool, AtomicPtr, AtomicU32, Ordering},
        Arc, Mutex,
    },
    time::Duration,
    vec::IntoIter as VecIntoIter,
};

use crate::{
    host::{emit_error, equilibrium::fill_equilibrium, try_emit_error, ErrorCallbackArc},
    traits::{DeviceTrait, HostTrait, StreamTrait},
    BufferSize, ChannelCount, Data, DeviceDescription, DeviceDescriptionBuilder, DeviceId, Error,
    ErrorKind, FrameCount, InputCallbackInfo, InputStreamTimestamp, OutputCallbackInfo,
    OutputStreamTimestamp, SampleFormat, SampleRate, StreamConfig, StreamInstant,
    SupportedBufferSize, SupportedStreamConfig, SupportedStreamConfigRange,
};

mod ffi;

pub use crate::iter::{SupportedInputConfigs, SupportedOutputConfigs};
pub type Devices = std::vec::IntoIter<Device>;

const CHANNEL_COUNTS: [ChannelCount; 4] = [1, 2, 6, 8];
const SAMPLE_RATES: [SampleRate; 11] = [
    8000, 11025, 12000, 16000, 22050, 24000, 32000, 44100, 48000, 64000, 96000,
];

pub struct Host;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Device;

impl Host {
    pub fn new() -> Result<Self, Error> {
        Ok(Host)
    }
}

impl HostTrait for Host {
    type Devices = Devices;
    type Device = Device;

    fn is_available() -> bool {
        true
    }

    fn devices(&self) -> Result<Self::Devices, Error> {
        Ok(vec![Device].into_iter())
    }

    fn default_input_device(&self) -> Option<Self::Device> {
        Some(Device)
    }

    fn default_output_device(&self) -> Option<Self::Device> {
        Some(Device)
    }
}

fn check(result: i32, action: &str) -> Result<(), Error> {
    let kind = match result {
        0 => return Ok(()),
        1 => ErrorKind::InvalidInput,
        2 => ErrorKind::StreamInvalidated,
        4 => ErrorKind::UnsupportedConfig,
        _ => ErrorKind::BackendError,
    };
    Err(Error::with_message(kind, format!("{action} failed ({result})")))
}

fn now() -> StreamInstant {
    let mut ts = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut ts) };
    StreamInstant::new(ts.tv_sec as u64, ts.tv_nsec as u32)
}

type OnData = Box<dyn FnMut(&mut Data, StreamInstant, StreamInstant) + Send>;

struct Shared {
    output: bool,
    format: SampleFormat,
    channels: u32,
    sample_rate: u32,
    on_data: Mutex<OnData>,
    on_error: ErrorCallbackArc,
    xruns: AtomicU32,
    /// Asked to play, though the system may have interrupted it.
    playing: AtomicBool,
    callback_frames: AtomicU32,
}

impl Shared {
    unsafe fn instant(&self, stream: ffi::Native) -> StreamInstant {
        let (mut position, mut nanos, mut frames) = (0i64, 0i64, 0i64);
        let known = if self.output {
            ffi::OH_AudioRenderer_GetTimestamp(stream, libc::CLOCK_MONOTONIC, &mut position, &mut nanos) == 0
                && ffi::OH_AudioRenderer_GetFramesWritten(stream, &mut frames) == 0
        } else {
            ffi::OH_AudioCapturer_GetTimestamp(stream, libc::CLOCK_MONOTONIC, &mut position, &mut nanos) == 0
                && ffi::OH_AudioCapturer_GetFramesRead(stream, &mut frames) == 0
        };
        if !known || nanos <= 0 {
            return now();
        }
        let offset = (frames as i128 - position as i128) * 1_000_000_000 / self.sample_rate as i128;
        StreamInstant::from_nanos((nanos as i128 + offset).max(0) as u64)
    }
}

unsafe extern "C" fn on_data(stream: ffi::Native, shared: *mut c_void, buffer: *mut c_void, length: i32) -> i32 {
    let shared = &*(shared as *const Shared);
    if buffer.is_null() || length <= 0 {
        return 0;
    }
    let mut xruns = 0;
    if shared.output {
        ffi::OH_AudioRenderer_GetUnderflowCount(stream, &mut xruns);
        fill_equilibrium(std::slice::from_raw_parts_mut(buffer as *mut u8, length as usize), shared.format);
    } else {
        ffi::OH_AudioCapturer_GetOverflowCount(stream, &mut xruns);
    }
    if shared.xruns.swap(xruns, Ordering::Relaxed) < xruns {
        let _ = try_emit_error(&shared.on_error, ErrorKind::Xrun.into());
    }
    let samples = length as usize / shared.format.sample_size();
    shared.callback_frames.store(samples as u32 / shared.channels, Ordering::Relaxed);
    let mut data = Data::from_parts(buffer as *mut _, samples, shared.format);
    if let Ok(mut callback) = shared.on_data.lock() {
        callback(&mut data, now(), shared.instant(stream));
    }
    0
}

unsafe extern "C" fn on_event(_: ffi::Native, _: *mut c_void, _: i32) -> i32 {
    0
}

/// The system pauses an interrupted stream itself, but leaves resuming to the app.
unsafe extern "C" fn on_interrupt(stream: ffi::Native, shared: *mut c_void, _: i32, hint: i32) -> i32 {
    let shared = &*(shared as *const Shared);
    if hint == ffi::INTERRUPT_RESUME && shared.playing.load(Ordering::Relaxed) {
        if shared.output {
            ffi::OH_AudioRenderer_Start(stream);
        } else {
            ffi::OH_AudioCapturer_Start(stream);
        }
    }
    0
}

unsafe extern "C" fn on_error(_: ffi::Native, shared: *mut c_void, error: i32) -> i32 {
    let shared = &*(shared as *const Shared);
    if let Err(error) = check(error, "The audio stream") {
        emit_error(&shared.on_error, error);
    }
    0
}

const CALLBACKS: ffi::Callbacks = ffi::Callbacks {
    data: on_data,
    event: on_event,
    interrupt: on_interrupt,
    error: on_error,
};

struct Inner {
    native: AtomicPtr<c_void>,
    shared: *mut Shared,
    control: Mutex<()>,
}

unsafe impl Send for Inner {}
unsafe impl Sync for Inner {}

impl Inner {
    fn shared(&self) -> &Shared {
        unsafe { &*self.shared }
    }
}

impl Drop for Inner {
    fn drop(&mut self) {
        let native = *self.native.get_mut();
        unsafe {
            if self.shared().output {
                ffi::OH_AudioRenderer_Stop(native);
                ffi::OH_AudioRenderer_Release(native);
            } else {
                ffi::OH_AudioCapturer_Stop(native);
                ffi::OH_AudioCapturer_Release(native);
            }
            // No callback runs after the release.
            drop(Box::from_raw(self.shared));
        }
    }
}

#[derive(Clone)]
pub struct Stream(Arc<Inner>);

crate::assert_stream_send!(Stream);
crate::assert_stream_sync!(Stream);

struct Builder(ffi::Builder);

impl Drop for Builder {
    fn drop(&mut self) {
        unsafe { ffi::OH_AudioStreamBuilder_Destroy(self.0) };
    }
}

fn build(
    output: bool,
    config: StreamConfig,
    format: SampleFormat,
    callback: OnData,
    on_error: ErrorCallbackArc,
) -> Result<Stream, Error> {
    crate::validate_stream_config(&config)?;
    let native_format = match format {
        SampleFormat::I16 => ffi::SAMPLE_S16LE,
        SampleFormat::I32 => ffi::SAMPLE_S32LE,
        SampleFormat::F32 if float_samples() => ffi::SAMPLE_F32LE,
        _ => {
            return Err(Error::with_message(
                ErrorKind::UnsupportedConfig,
                format!("Sample format {format} is not supported"),
            ))
        }
    };
    let shared = Box::into_raw(Box::new(Shared {
        output,
        format,
        channels: config.channels as u32,
        sample_rate: config.sample_rate,
        on_data: Mutex::new(callback),
        on_error,
        xruns: AtomicU32::new(0),
        playing: AtomicBool::new(false),
        callback_frames: AtomicU32::new(0),
    }));
    let native = unsafe { open(output, config, native_format, shared as *mut c_void) }.inspect_err(|_| {
        drop(unsafe { Box::from_raw(shared) });
    })?;
    Ok(Stream(Arc::new(Inner {
        native: AtomicPtr::new(native),
        shared,
        control: Mutex::new(()),
    })))
}

unsafe fn open(output: bool, config: StreamConfig, format: i32, shared: *mut c_void) -> Result<ffi::Native, Error> {
    let mut raw = std::ptr::null_mut();
    let kind = if output { ffi::TYPE_RENDERER } else { ffi::TYPE_CAPTURER };
    check(ffi::OH_AudioStreamBuilder_Create(&mut raw, kind), "Creating an audio stream")?;
    let builder = Builder(raw);
    check(ffi::OH_AudioStreamBuilder_SetSamplingRate(raw, config.sample_rate as i32), "Setting the sample rate")?;
    check(ffi::OH_AudioStreamBuilder_SetChannelCount(raw, config.channels as i32), "Setting the channels")?;
    check(ffi::OH_AudioStreamBuilder_SetSampleFormat(raw, format), "Setting the sample format")?;
    let mut usage = ffi::USAGE_MUSIC;
    if let BufferSize::Fixed(frames) = config.buffer_size {
        // Under 20 ms, the system's usual period, asks for the low latency path.
        if frames.saturating_mul(50) < config.sample_rate {
            ffi::OH_AudioStreamBuilder_SetLatencyMode(raw, ffi::LATENCY_FAST);
            usage = ffi::USAGE_GAME;
        }
        ffi::OH_AudioStreamBuilder_SetFrameSizeInCallback(raw, frames.min(i32::MAX as u32) as i32);
    }
    let mut native = std::ptr::null_mut();
    if output {
        ffi::OH_AudioStreamBuilder_SetRendererInfo(raw, usage);
        check(ffi::OH_AudioStreamBuilder_SetRendererCallback(raw, CALLBACKS, shared), "Setting the callbacks")?;
        check(ffi::OH_AudioStreamBuilder_GenerateRenderer(raw, &mut native), "Opening the audio output")?;
    } else {
        ffi::OH_AudioStreamBuilder_SetCapturerInfo(raw, ffi::SOURCE_MIC);
        check(ffi::OH_AudioStreamBuilder_SetCapturerCallback(raw, CALLBACKS, shared), "Setting the callbacks")?;
        check(ffi::OH_AudioStreamBuilder_GenerateCapturer(raw, &mut native), "Opening the microphone")?;
    }
    drop(builder);
    Ok(native)
}

fn float_samples() -> bool {
    unsafe { ffi::OH_GetSdkApiVersion() >= ffi::F32_API }
}

fn supported_configs() -> VecIntoIter<SupportedStreamConfigRange> {
    let formats: &[SampleFormat] = if float_samples() {
        &[SampleFormat::I16, SampleFormat::I32, SampleFormat::F32]
    } else {
        &[SampleFormat::I16, SampleFormat::I32]
    };
    let mut configs = Vec::new();
    for &sample_format in formats {
        for channels in CHANNEL_COUNTS {
            for rate in SAMPLE_RATES {
                configs.push(SupportedStreamConfigRange {
                    channels,
                    min_sample_rate: rate,
                    max_sample_rate: rate,
                    buffer_size: SupportedBufferSize::Unknown,
                    sample_format,
                });
            }
        }
    }
    configs.into_iter()
}

fn default_config(channels: ChannelCount) -> SupportedStreamConfig {
    SupportedStreamConfig::new(
        channels,
        48000,
        SupportedBufferSize::Unknown,
        if float_samples() { SampleFormat::F32 } else { SampleFormat::I16 },
    )
}

impl DeviceTrait for Device {
    type SupportedInputConfigs = SupportedInputConfigs;
    type SupportedOutputConfigs = SupportedOutputConfigs;
    type Stream = Stream;

    fn description(&self) -> Result<DeviceDescription, Error> {
        Ok(DeviceDescriptionBuilder::new("Default Device").build())
    }

    fn id(&self) -> Result<DeviceId, Error> {
        Ok(DeviceId::new(crate::platform::HostId::OhAudio, "default".to_string()))
    }

    fn supported_input_configs(&self) -> Result<Self::SupportedInputConfigs, Error> {
        Ok(supported_configs())
    }

    fn supported_output_configs(&self) -> Result<Self::SupportedOutputConfigs, Error> {
        Ok(supported_configs())
    }

    fn default_input_config(&self) -> Result<SupportedStreamConfig, Error> {
        Ok(default_config(1))
    }

    fn default_output_config(&self) -> Result<SupportedStreamConfig, Error> {
        Ok(default_config(2))
    }

    fn build_input_stream_raw<D, E>(
        &self,
        config: StreamConfig,
        sample_format: SampleFormat,
        data_callback: D,
        error_callback: E,
        _timeout: Option<Duration>,
    ) -> Result<Self::Stream, Error>
    where
        D: FnMut(&Data, &InputCallbackInfo) + Send + 'static,
        E: FnMut(Error) + Send + 'static,
    {
        let mut data_callback = crate::host::monotonic_input_callback(data_callback);
        let on_data: OnData = Box::new(move |data, callback, capture| {
            let timestamp = InputStreamTimestamp { callback, capture };
            data_callback(data, &InputCallbackInfo { timestamp })
        });
        build(false, config, sample_format, on_data, Arc::new(Mutex::new(error_callback)))
    }

    fn build_output_stream_raw<D, E>(
        &self,
        config: StreamConfig,
        sample_format: SampleFormat,
        data_callback: D,
        error_callback: E,
        _timeout: Option<Duration>,
    ) -> Result<Self::Stream, Error>
    where
        D: FnMut(&mut Data, &OutputCallbackInfo) + Send + 'static,
        E: FnMut(Error) + Send + 'static,
    {
        let mut data_callback = crate::host::monotonic_output_callback(data_callback);
        let on_data: OnData = Box::new(move |data, callback, playback| {
            let timestamp = OutputStreamTimestamp { callback, playback };
            data_callback(data, &OutputCallbackInfo { timestamp })
        });
        build(true, config, sample_format, on_data, Arc::new(Mutex::new(error_callback)))
    }
}

impl fmt::Display for Device {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Default Device")
    }
}

impl StreamTrait for Stream {
    fn play(&self) -> Result<(), Error> {
        let _control = self.0.control.lock();
        let shared = self.0.shared();
        let native = self.0.native.load(Ordering::Relaxed);
        if shared.playing.swap(true, Ordering::Relaxed) {
            return Ok(());
        }
        let result = unsafe {
            if shared.output {
                ffi::OH_AudioRenderer_Start(native)
            } else {
                ffi::OH_AudioCapturer_Start(native)
            }
        };
        check(result, "Starting the audio stream").inspect_err(|_| shared.playing.store(false, Ordering::Relaxed))
    }

    fn pause(&self) -> Result<(), Error> {
        let _control = self.0.control.lock();
        let shared = self.0.shared();
        let native = self.0.native.load(Ordering::Relaxed);
        if !shared.playing.swap(false, Ordering::Relaxed) {
            return Ok(());
        }
        let result = unsafe {
            if shared.output {
                ffi::OH_AudioRenderer_Pause(native)
            } else {
                ffi::OH_AudioCapturer_Pause(native)
            }
        };
        check(result, "Pausing the audio stream")
    }

    fn now(&self) -> StreamInstant {
        now()
    }

    fn buffer_size(&self) -> Result<FrameCount, Error> {
        let shared = self.0.shared();
        let seen = shared.callback_frames.load(Ordering::Relaxed);
        if seen > 0 {
            return Ok(seen);
        }
        let native = self.0.native.load(Ordering::Relaxed);
        let mut frames = 0;
        let result = unsafe {
            if shared.output {
                ffi::OH_AudioRenderer_GetFrameSizeInCallback(native, &mut frames)
            } else {
                ffi::OH_AudioCapturer_GetFrameSizeInCallback(native, &mut frames)
            }
        };
        check(result, "Reading the buffer size").map(|_| frames.max(0) as FrameCount)
    }
}
