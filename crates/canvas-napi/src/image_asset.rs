use canvas_c::{
  canvas_native_image_asset_load_from_path, canvas_native_image_asset_load_from_url,
  ImageAsset as CImageAsset,
};
use napi::bindgen_prelude::{AsyncTask, Buffer, FnArgs, Function};
use napi::threadsafe_function::{ThreadsafeFunctionCallMode, UnknownReturnValue};
use napi::{Env, Error, JsString, Result, Task};
use napi_derive::napi;
use std::ffi::CString;
use std::sync::Arc;

use crate::module::{spawn, JsBytes, PinnedBytes};

#[napi]
#[derive(Clone, Debug)]
pub struct ImageAsset {
  pub(crate) asset: Arc<CImageAsset>,
}

/// A WebGL canvas's drawing buffer as an image.
pub(crate) fn snapshot_webgl(state: *mut canvas_c::WebGLState) -> Option<Arc<CImageAsset>> {
  let asset = canvas_c::canvas_native_image_asset_create_from_webgl(state);
  (!asset.is_null()).then(|| unsafe { Arc::from_raw(asset) })
}

/// A WebGPU canvas's frame as an image; `None` before `configure`.
pub(crate) fn snapshot_webgpu(
  context: *const canvas_c::webgpu::gpu_canvas_context::CanvasGPUCanvasContext,
) -> Option<Arc<CImageAsset>> {
  let asset = canvas_c::canvas_native_image_asset_create_from_webgpu(context);
  (!asset.is_null()).then(|| unsafe { Arc::from_raw(asset) })
}

fn load_url(asset: &CImageAsset, url: &str) -> bool {
  match CString::new(url) {
    Ok(url) => canvas_native_image_asset_load_from_url(asset, url.as_ptr()),
    Err(_) => false,
  }
}

fn load_path(asset: &CImageAsset, path: &str) -> bool {
  match CString::new(path) {
    Ok(path) => canvas_native_image_asset_load_from_path(asset, path.as_ptr()),
    Err(_) => false,
  }
}

fn load_encoded(asset: &CImageAsset, bytes: &[u8]) -> bool {
  canvas_c::canvas_native_image_asset_load_from_raw_encoded(asset, bytes.as_ptr(), bytes.len())
}

/// Premultiplied BGRA8 rows (a XAML RenderTargetBitmap's pixels).
#[cfg(target_os = "windows")]
pub(crate) fn load_bgra(asset: &ImageAsset, width: u32, height: u32, bgra: &[u8]) -> bool {
  let mut pixels = bgra.to_vec();
  for pixel in pixels.chunks_exact_mut(4) {
    pixel.swap(0, 2);
  }
  load_raw(&asset.asset, width, height, &pixels, true)
}

/// RGBA8 pixels; `premultiplied` when they already are, or they are premultiplied twice.
fn load_raw(
  asset: &CImageAsset,
  width: u32,
  height: u32,
  bytes: &[u8],
  premultiplied: bool,
) -> bool {
  if premultiplied {
    canvas_c::canvas_native_image_asset_load_from_raw_premultiplied(
      asset,
      width,
      height,
      bytes.as_ptr(),
      bytes.len(),
    )
  } else {
    canvas_c::canvas_native_image_asset_load_from_raw(
      asset,
      width,
      height,
      bytes.as_ptr(),
      bytes.len(),
    )
  }
}

/// The V8 bindings call load callbacks with one argument: `done`.
type DoneCallback<'a> = Function<'a, bool, UnknownReturnValue>;
type SaveCallback<'a> = Function<'a, FnArgs<(bool, Option<String>)>, UnknownReturnValue>;

fn save(asset: &CImageAsset, path: &str, format: u32) -> bool {
  match CString::new(path) {
    Ok(path) => canvas_c::canvas_native_image_asset_save_path(asset, path.as_ptr(), format),
    Err(_) => false,
  }
}

/// Runs `load` on the worker pool, then `callback(done)` on the JS thread.
fn load_cb(callback: DoneCallback, load: impl FnOnce() -> bool + Send + 'static) -> Result<()> {
  let tsfn = callback.build_threadsafe_function::<bool>().build()?;
  spawn(move || {
    tsfn.call(load(), ThreadsafeFunctionCallMode::NonBlocking);
  });
  Ok(())
}

/// As `load_cb`, reading `bytes` in place; the buffer is kept alive until the load is done.
fn load_bytes_cb(
  callback: DoneCallback,
  bytes: PinnedBytes,
  load: impl FnOnce(&[u8]) -> bool + Send + 'static,
) -> Result<()> {
  let tsfn = callback
    .build_threadsafe_function::<(bool, PinnedBytes)>()
    .build_callback(|ctx| {
      let (done, bytes) = ctx.value;
      bytes.release(&ctx.env);
      Ok(done)
    })?;
  spawn(move || {
    let done = load(bytes.as_slice());
    tsfn.call((done, bytes), ThreadsafeFunctionCallMode::NonBlocking);
  });
  Ok(())
}

pub struct AsyncUrlTask {
  url: String,
  asset: Arc<CImageAsset>,
}

impl Task for AsyncUrlTask {
  type Output = bool;
  type JsValue = bool;

  fn compute(&mut self) -> Result<Self::Output> {
    CString::new(self.url.as_str()).map_err(|e| Error::from_reason(e.to_string()))?;
    Ok(load_url(&self.asset, &self.url))
  }

  fn resolve(&mut self, _: Env, done: bool) -> Result<Self::JsValue> {
    Ok(done)
  }
}

pub struct AsyncFileTask {
  path: String,
  asset: Arc<CImageAsset>,
}

impl Task for AsyncFileTask {
  type Output = bool;
  type JsValue = bool;

  fn compute(&mut self) -> Result<Self::Output> {
    CString::new(self.path.as_str()).map_err(|e| Error::from_reason(e.to_string()))?;
    Ok(load_path(&self.asset, &self.path))
  }

  fn resolve(&mut self, _: Env, done: bool) -> Result<Self::JsValue> {
    Ok(done)
  }
}

pub struct ReadPixelsTask {
  asset: Arc<CImageAsset>,
  bgra: bool,
  premultiplied: bool,
}

impl Task for ReadPixelsTask {
  type Output = Option<Vec<u8>>;
  type JsValue = Option<Buffer>;

  fn compute(&mut self) -> Result<Self::Output> {
    let (width, height) = self.asset.dimensions();
    let row_bytes = width as usize * 4;
    let mut pixels = vec![0u8; row_bytes * height as usize];
    Ok((width > 0 && self.asset.read_pixels_8888_into(self.bgra, self.premultiplied, &mut pixels, row_bytes)).then_some(pixels))
  }

  fn resolve(&mut self, _: Env, pixels: Self::Output) -> Result<Self::JsValue> {
    Ok(pixels.map(Buffer::from))
  }
}

/// The texture is made in `resolve`, on the GTK thread.
#[cfg(all(target_os = "linux", not(target_env = "ohos")))]
pub struct GdkTextureTask {
  asset: Arc<CImageAsset>,
}

#[cfg(all(target_os = "linux", not(target_env = "ohos")))]
impl Task for GdkTextureTask {
  type Output = Option<(u32, u32, Vec<u8>)>;
  type JsValue = f64;

  fn compute(&mut self) -> Result<Self::Output> {
    let (width, height) = self.asset.dimensions();
    let row_bytes = width as usize * 4;
    let mut pixels = vec![0u8; row_bytes * height as usize];
    Ok((width > 0 && self.asset.read_pixels_8888_into(false, true, &mut pixels, row_bytes)).then_some((width, height, pixels)))
  }

  fn resolve(&mut self, _: Env, pixels: Self::Output) -> Result<Self::JsValue> {
    Ok(pixels.map_or(0., |(width, height, pixels)| crate::host::linux::texture_from_pixels(width, height, pixels) as f64))
  }
}

pub struct AsyncBase64Task {
  base64: String,
  asset: Arc<CImageAsset>,
}

impl Task for AsyncBase64Task {
  type Output = bool;
  type JsValue = bool;

  fn compute(&mut self) -> Result<Self::Output> {
    let decoded = canvas_c::canvas_native_helper_base64_decode_str(self.base64.as_str())
      .ok_or(Error::from_reason("Invalid Base64".to_owned()))?;
    Ok(load_encoded(&self.asset, &decoded))
  }

  fn resolve(&mut self, _: Env, done: bool) -> Result<Self::JsValue> {
    Ok(done)
  }
}

/// Raw or encoded bytes, read in place on a libuv worker; the buffer is released on the JS
/// thread when the promise settles.
pub struct AsyncBytesTask {
  bytes: Option<PinnedBytes>,
  encoded: bool,
  width: u32,
  height: u32,
  asset: Arc<CImageAsset>,
}

impl AsyncBytesTask {
  fn release(&mut self, env: &Env) {
    if let Some(bytes) = self.bytes.take() {
      bytes.release(env);
    }
  }
}

impl Task for AsyncBytesTask {
  type Output = bool;
  type JsValue = bool;

  fn compute(&mut self) -> Result<Self::Output> {
    let bytes = self.bytes.as_ref().map_or(&[][..], PinnedBytes::as_slice);
    Ok(if self.encoded {
      load_encoded(&self.asset, bytes)
    } else {
      load_raw(&self.asset, self.width, self.height, bytes, false)
    })
  }

  fn resolve(&mut self, env: Env, done: bool) -> Result<Self::JsValue> {
    self.release(&env);
    Ok(done)
  }

  fn reject(&mut self, env: Env, err: Error) -> Result<Self::JsValue> {
    self.release(&env);
    Err(err)
  }
}

#[napi]
impl ImageAsset {
  #[napi(constructor)]
  pub fn new() -> Self {
    Self {
      asset: unsafe { Arc::from_raw(canvas_c::canvas_native_image_asset_create()) },
    }
  }

  #[napi(getter)]
  pub fn width(&self) -> u32 {
    self.asset.width()
  }

  #[napi(getter)]
  pub fn height(&self) -> u32 {
    self.asset.height()
  }

  #[napi(getter)]
  pub fn error(&self) -> String {
    self.asset.error().to_string()
  }

  /// The canvas-c asset pointer, as a decimal string.
  #[napi(getter, js_name = "__addr")]
  pub fn addr(&self) -> String {
    (Arc::as_ptr(&self.asset) as usize).to_string()
  }

  /// Same as `__addr`: the host APIs (Android `NSCImageAsset`, iOS `NSCImageAsset`) take the
  /// pointer back without taking ownership.
  #[napi(js_name = "__getRef")]
  pub fn get_ref(&self) -> String {
    self.addr()
  }

  /// Encodes the image to `path`; `format` is `ImageAssetSaveFormat` (0 JPG, 1 PNG).
  #[napi(
    js_name = "readPixels8888Into",
    ts_args_type = "bgra: boolean, premultiplied: boolean, dst: ArrayBuffer | ArrayBufferView, rowBytes: number"
  )]
  pub fn read_pixels_8888_into(&self, bgra: bool, premultiplied: bool, mut dst: JsBytes, row_bytes: u32) -> bool {
    self
      .asset
      .read_pixels_8888_into(bgra, premultiplied, dst.as_mut_slice(), row_bytes as usize)
  }

  #[napi(js_name = "readPixels8888", ts_return_type = "Promise<Buffer | null>")]
  pub fn read_pixels_8888(&self, bgra: bool, premultiplied: bool) -> AsyncTask<ReadPixelsTask> {
    AsyncTask::new(ReadPixelsTask {
      asset: Arc::clone(&self.asset),
      bgra,
      premultiplied,
    })
  }

  #[napi]
  pub fn save_sync(&self, path: String, format: u32) -> bool {
    save(&self.asset, &path, format)
  }

  /// `saveCb(path, format, callback(success, error))`, encoded and written off the JS thread;
  /// `error` is the asset's error message when it failed.
  #[napi(
    ts_args_type = "path: string, format: number, callback: (success: boolean, error?: string) => void"
  )]
  pub fn save_cb(&self, path: String, format: u32, callback: SaveCallback) -> Result<()> {
    let asset = Arc::clone(&self.asset);
    let tsfn = callback
      .build_threadsafe_function::<(bool, Option<String>)>()
      .build_callback(|ctx| Ok(FnArgs::from(ctx.value)))?;
    spawn(move || {
      let done = save(&asset, &path, format);
      let error = (!done).then(|| asset.error().to_string());
      tsfn.call((done, error), ThreadsafeFunctionCallMode::NonBlocking);
    });
    Ok(())
  }

  #[napi]
  pub fn from_url_sync(&self, url: String) -> bool {
    load_url(&self.asset, &url)
  }

  /// `fromUrlCb(url, callback(done))`, loaded off the JS thread.
  #[napi(ts_args_type = "url: string, callback: (done: boolean) => void")]
  pub fn from_url_cb(&self, url: String, callback: DoneCallback) -> Result<()> {
    let asset = Arc::clone(&self.asset);
    load_cb(callback, move || load_url(&asset, &url))
  }

  #[napi]
  pub fn from_file_sync(&self, path: String) -> bool {
    load_path(&self.asset, &path)
  }

  /// `fromFileCb(path, callback(done))`, loaded off the JS thread.
  #[napi(ts_args_type = "path: string, callback: (done: boolean) => void")]
  pub fn from_file_cb(&self, path: String, callback: DoneCallback) -> Result<()> {
    let asset = Arc::clone(&self.asset);
    load_cb(callback, move || load_path(&asset, &path))
  }

  /// RGBA8 pixels from any `ArrayBuffer` or view (read in place); pass `premultiplied` when they
  /// already are.
  #[napi(
    ts_args_type = "width: number, height: number, bytes: ArrayBuffer | ArrayBufferView, premultiplied?: boolean"
  )]
  pub fn from_bytes_sync(
    &self,
    width: u32,
    height: u32,
    bytes: JsBytes,
    premultiplied: Option<bool>,
  ) -> bool {
    load_raw(
      &self.asset,
      width,
      height,
      bytes.as_slice(),
      premultiplied.unwrap_or(false),
    )
  }

  /// `fromBytesCb(width, height, bytes, callback(done))`, loaded off the JS thread.
  #[napi(
    ts_args_type = "width: number, height: number, bytes: ArrayBuffer | ArrayBufferView, callback: (done: boolean) => void"
  )]
  pub fn from_bytes_cb(
    &self,
    width: u32,
    height: u32,
    bytes: JsBytes,
    callback: DoneCallback,
  ) -> Result<()> {
    let asset = Arc::clone(&self.asset);
    load_bytes_cb(callback, bytes.pin()?, move |bytes| {
      load_raw(&asset, width, height, bytes, false)
    })
  }

  /// An encoded image (PNG, JPEG, WebP, …) from any `ArrayBuffer` or view (read in place).
  #[napi(ts_args_type = "bytes: ArrayBuffer | ArrayBufferView")]
  pub fn from_encoded_bytes_sync(&self, bytes: JsBytes) -> bool {
    load_encoded(&self.asset, bytes.as_slice())
  }

  /// `fromEncodedBytesCb(bytes, callback(done))`, decoded off the JS thread.
  #[napi(ts_args_type = "bytes: ArrayBuffer | ArrayBufferView, callback: (done: boolean) => void")]
  pub fn from_encoded_bytes_cb(&self, bytes: JsBytes, callback: DoneCallback) -> Result<()> {
    let asset = Arc::clone(&self.asset);
    load_bytes_cb(callback, bytes.pin()?, move |bytes| {
      load_encoded(&asset, bytes)
    })
  }

  // Promise forms (not in the V8 bindings; `packages/canvas` uses the `*Cb` ones).

  #[napi(ts_return_type = "Promise<boolean>")]
  pub fn from_url(&self, url: String) -> AsyncTask<AsyncUrlTask> {
    AsyncTask::new(AsyncUrlTask {
      url,
      asset: Arc::clone(&self.asset),
    })
  }

  #[napi(ts_return_type = "Promise<boolean>")]
  pub fn from_file(&self, path: String) -> AsyncTask<AsyncFileTask> {
    AsyncTask::new(AsyncFileTask {
      path,
      asset: Arc::clone(&self.asset),
    })
  }

  #[napi(
    ts_args_type = "width: number, height: number, bytes: ArrayBuffer | ArrayBufferView",
    ts_return_type = "Promise<boolean>"
  )]
  pub fn from_bytes(
    &self,
    width: u32,
    height: u32,
    bytes: JsBytes,
  ) -> Result<AsyncTask<AsyncBytesTask>> {
    Ok(AsyncTask::new(AsyncBytesTask {
      bytes: Some(bytes.pin()?),
      asset: Arc::clone(&self.asset),
      width,
      height,
      encoded: false,
    }))
  }

  #[napi(
    ts_args_type = "bytes: ArrayBuffer | ArrayBufferView",
    ts_return_type = "Promise<boolean>"
  )]
  pub fn from_encoded_bytes(&self, bytes: JsBytes) -> Result<AsyncTask<AsyncBytesTask>> {
    Ok(AsyncTask::new(AsyncBytesTask {
      bytes: Some(bytes.pin()?),
      asset: Arc::clone(&self.asset),
      width: 0,
      height: 0,
      encoded: true,
    }))
  }

  #[napi]
  pub fn from_base_64_sync(&self, value: JsString) -> Result<bool> {
    let value = value.into_utf8()?;
    let value = value.as_str()?;
    let decoded = canvas_c::canvas_native_helper_base64_decode_str(value)
      .ok_or(Error::from_reason("Invalid Base64".to_owned()))?;
    Ok(load_encoded(&self.asset, &decoded))
  }

  #[napi(ts_return_type = "Promise<boolean>")]
  pub fn from_base64(&self, value: String) -> AsyncTask<AsyncBase64Task> {
    AsyncTask::new(AsyncBase64Task {
      base64: value,
      asset: Arc::clone(&self.asset),
    })
  }
}

#[cfg(all(target_os = "linux", not(target_env = "ohos")))]
#[napi]
impl ImageAsset {
  /// A GdkTexture (core's `ImageSource.linux`, by address): its pixels, downloaded once.
  #[napi]
  pub fn from_gdk_texture_sync(&self, texture: f64) -> bool {
    crate::host::linux::texture_pixels(texture as usize)
      .is_some_and(|(width, height, pixels)| load_raw(&self.asset, width, height, &pixels, true))
  }

  /// The caller owns the returned texture's reference.
  #[napi]
  pub fn to_gdk_texture_sync(&self) -> f64 {
    let (width, height) = self.asset.dimensions();
    let row_bytes = width as usize * 4;
    let mut pixels = vec![0u8; row_bytes * height as usize];
    if width == 0 || !self.asset.read_pixels_8888_into(false, true, &mut pixels, row_bytes) {
      return 0.;
    }
    crate::host::linux::texture_from_pixels(width, height, pixels) as f64
  }

  #[napi(ts_return_type = "Promise<number>")]
  pub fn to_gdk_texture(&self) -> AsyncTask<GdkTextureTask> {
    AsyncTask::new(GdkTextureTask { asset: Arc::clone(&self.asset) })
  }
}

#[cfg(target_env = "ohos")]
pub struct PixelmapTask {
  asset: Arc<CImageAsset>,
}

#[cfg(target_env = "ohos")]
fn asset_pixelmap(asset: &CImageAsset) -> f64 {
  let (width, height) = asset.dimensions();
  let row_bytes = width as usize * 4;
  let mut pixels = vec![0u8; row_bytes * height as usize];
  if width == 0 || !asset.read_pixels_8888_into(false, true, &mut pixels, row_bytes) {
    return 0.;
  }
  canvas_ohos::pixelmap::create(width, height, &pixels) as usize as f64
}

#[cfg(target_env = "ohos")]
impl Task for PixelmapTask {
  type Output = f64;
  type JsValue = f64;

  fn compute(&mut self) -> Result<Self::Output> {
    Ok(asset_pixelmap(&self.asset))
  }

  fn resolve(&mut self, _: Env, pixelmap: Self::Output) -> Result<Self::JsValue> {
    Ok(pixelmap)
  }
}

/// Bilinear, premultiplied RGBA.
#[cfg(target_env = "ohos")]
fn resample(pixels: Vec<u8>, from: (u32, u32), to: (u32, u32), source: &[f64]) -> Option<Vec<u8>> {
  let &[x, y, w, h] = source else {
    return None;
  };
  if from == to && x == 0. && y == 0. && (w, h) == (from.0 as f64, from.1 as f64) {
    return Some(pixels);
  }
  let axis = |start: f64, length: f64, size: u32, limit: u32| -> Vec<(usize, usize, f32)> {
    (0..size)
      .map(|i| {
        let at = (start + (i as f64 + 0.5) * length / size as f64 - 0.5).clamp(0., (limit - 1) as f64);
        (at as usize, (at as usize + 1).min(limit as usize - 1), at.fract() as f32)
      })
      .collect()
  };
  let (columns, rows) = (axis(x, w, to.0, from.0), axis(y, h, to.1, from.1));
  let mut out = Vec::with_capacity(to.0 as usize * to.1 as usize * 4);
  let stride = from.0 as usize * 4;
  for &(top, bottom, fy) in &rows {
    for &(left, right, fx) in &columns {
      for channel in 0..4 {
        let at = |row: usize, column: usize| pixels[row * stride + column * 4 + channel] as f32;
        let upper = at(top, left) + (at(top, right) - at(top, left)) * fx;
        let lower = at(bottom, left) + (at(bottom, right) - at(bottom, left)) * fx;
        out.push((upper + (lower - upper) * fy).round() as u8);
      }
    }
  }
  Some(out)
}

#[cfg(target_env = "ohos")]
#[napi]
impl ImageAsset {
  /// The pixels of an `OH_PixelmapNative` (core's `ImageSource.harmonyos`), by address.
  #[napi]
  pub fn from_pixelmap_sync(&self, pixelmap: f64) -> bool {
    canvas_ohos::pixelmap::read(pixelmap as usize as *mut std::ffi::c_void)
      .is_some_and(|(width, height, pixels)| load_raw(&self.asset, width, height, &pixels, true))
  }

  /// Loads the `source` rect (x, y, width, height) of a pixel map, resized: 0 when that changed nothing,
  /// 1 when it did, 2 when the asset is now blank.
  #[napi]
  pub fn load_snapshot_sync(&self, pixelmap: f64, width: u32, height: u32, source: Vec<f64>) -> u32 {
    let Some(pixels) = canvas_ohos::pixelmap::read(pixelmap as usize as *mut std::ffi::c_void)
      .and_then(|(w, h, pixels)| resample(pixels, (w, h), (width, height), &source))
    else {
      return 0;
    };
    let mut same = false;
    self.asset.with_bytes_dimension(|bytes, dimensions| {
      same = dimensions == (width, height) && bytes == pixels.as_slice();
    });
    if same || !load_raw(&self.asset, width, height, &pixels, true) {
      return 0;
    }
    if pixels.iter().all(|byte| *byte == 0) { 2 } else { 1 }
  }

  /// The caller releases the pixel map.
  #[napi]
  pub fn to_pixelmap_sync(&self) -> f64 {
    asset_pixelmap(&self.asset)
  }

  #[napi(ts_return_type = "Promise<number>")]
  pub fn to_pixelmap(&self) -> AsyncTask<PixelmapTask> {
    AsyncTask::new(PixelmapTask { asset: Arc::clone(&self.asset) })
  }
}
