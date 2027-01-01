//
//  NSCCanvas.swift
//
//  Created by Osei Fortune on 7/14/19.
//  Copyright © 2019 Osei Fortune. All rights reserved.
//

import Foundation
import UIKit
#if !os(visionOS) && !targetEnvironment(macCatalyst)
import OpenGLES
#endif
#if canImport(WebKit)
import WebKit
#endif
import MetalKit

// visionOS has no `UIScreen` (no single main screen). Views render at a 2x scale and the
// display is wide-gamut (P3), so these helpers stand in for the `UIScreen.main` queries.
#if os(visionOS)
@inline(__always) func nscNativeScale() -> CGFloat {
	// Derived from the active scene's trait environment (UIKit sets `current` during
	// layout/draw). Falls back to 2x only if queried before a scene is available.
	let scale = UITraitCollection.current.displayScale
	return scale > 0 ? scale : 2.0
}
@inline(__always) func nscIsWideGamut() -> Bool {
	UITraitCollection.current.displayGamut == .P3
}
#else
@inline(__always) func nscNativeScale() -> CGFloat { UIScreen.main.nativeScale }
@inline(__always) func nscIsWideGamut() -> Bool {
	if #available(iOS 11.0, tvOS 11.0, *) { return UIScreen.main.traitCollection.displayGamut == .P3 }
	return false
}
#endif

@objcMembers
@objc(NSCCanvas)
public class NSCCanvas: UIView {
	public static var forceGL = false
	
	enum Engine {
		case None
		case CPU
		case GL
		case GPU
	}
	
	@objc(CanvasFit)
	public enum CanvasFit: Int, RawRepresentable {
		public typealias RawValue = UInt32
		
		case None
		case Fill
		case FitX
		case FitY
		case ScaleDown
		
		public var rawValue: RawValue {
			switch self {
			case .None:
				return 0
			case .Fill:
				return 1
			case .FitX:
				return 2
			case .FitY:
				return 3
			case .ScaleDown:
				return 4
			}
		}
		
		public init?(rawValue: RawValue) {
			switch rawValue {
			case 0:
				self = .None
			case 1:
				self = .Fill
			case 2:
				self = .FitX
			case 3:
				self = .FitY
			case 4:
				self = .ScaleDown
			default:
				return nil
			}
		}
	}
	
	public var fit = CanvasFit.FitX {
		didSet {
			scaleSurface()
		}
	}
	
	public var weblikeScale = false {
		didSet {
			CATransaction.begin()
			CATransaction.setDisableActions(true)
			glView.layer.transform = CATransform3DIdentity
			mtlView.layer.transform = CATransform3DIdentity
			cpuView.layer.transform = CATransform3DIdentity
			CATransaction.commit()
			lastScaledSurfaceFrame = .null
			lastScaledSurfaceTransform = CATransform3DIdentity
			scaleSurface()
		}
	}
	
	public static let store = NSMutableDictionary()
	
	private static var views: NSMapTable<NSString,NSCCanvas> = NSMapTable(keyOptions: .copyIn, valueOptions: .weakMemory)
	
	public static func getViews() -> NSMapTable<NSString ,NSCCanvas> {
		return views
	}
	
	var glPtr: UnsafeMutableRawPointer? = nil
	var mtlPtr: UnsafeMutableRawPointer? = nil
	var mtlLayerPtr: UnsafeMutableRawPointer? = nil
	
	/// The GL view's `CAEAGLLayer`, which a GL context stores its drawing buffer in.
	public func getGlLayerPtr() -> UnsafeMutableRawPointer {
		if(glPtr == nil){
			glPtr = Unmanaged.passRetained(glView.layer).toOpaque()
		}
		return glPtr!
	}
	
	public func getMtlViewPtr() -> UnsafeMutableRawPointer {
		if(mtlPtr == nil){
			mtlPtr = Unmanaged.passRetained(mtlView).toOpaque()
		}
		return mtlPtr!
	}
	
	
	public func getMtlLayerPtr() -> UnsafeMutableRawPointer {
		if(mtlLayerPtr == nil){
			mtlLayerPtr = Unmanaged.passRetained(mtlView.layer).toOpaque()
		}
		return mtlLayerPtr!
	}
	
	public var autoScale: Bool = true {
		didSet {
			if(!autoScale){
				glView.contentScaleFactor = 1
			}else {
				glView.contentScaleFactor = nscNativeScale()
			}
		}
	}
	
	private(set) public var nativeContext: Int64 = 0
	
	private(set) public var is2D = false
	
	private(set) public var willReadFrequently = false

	/// Read when the 2D context is created.
	@objc public var threaded2D = false

	/// Read when the WebGL context is created: it then lives on the WebGL thread, which presents it.
	@objc public var threadedWebGL = false
	
	internal var engine = Engine.None
	
	internal var mtlView: NSCMTLView
	
	internal var glView: CanvasGLView
	
	internal var cpuView: CanvasCPUView
	
	
	public var drawingBufferWidth: CGFloat {
		if(engine == .GPU){
			// Use drawableSize directly — it's set to the exact pixel dimensions in forceLayout.
			// frame.size * nativeScale suffers float precision loss (e.g. 500/3*3 = 499.999…).
			return mtlView.drawableSize.width
		}
		if(is2D && willReadFrequently){
			return CGFloat(surfaceWidth)
		}
		return CGFloat(surfaceWidth)
	}

	public var drawingBufferHeight: CGFloat {
		if(engine == .GPU){
			return mtlView.drawableSize.height
		}
		if(is2D && willReadFrequently){
			return CGFloat(surfaceHeight)
		}
		return CGFloat(surfaceHeight)
	}
	
	var drawingBufferWidthRaw: CGFloat {
		if(engine == .GPU){
			return mtlView.frame.size.width
		}
		
		if(is2D && willReadFrequently){
			return cpuView.frame.size.width
		}
		
		return glView.frame.size.width
	}
	
	var drawingBufferHeightRaw: CGFloat {
		if(engine == .GPU){
			return mtlView.frame.size.height
		}
		
		if(is2D && willReadFrequently){
			return cpuView.frame.size.height
		}
		
		return glView.frame.size.height
	}
	
	public var width: Float {
		get {
			return Float(frame.size.width)
		}
	}
	
	public var height: Float {
		get {
			return Float(frame.size.height)
		}
	}
	
	
	
	@objc public func toDataURL(_ format: String, _ quality: Float) -> String {
		if let surface = offscreenSurface, let url = canvas_native_offscreen_surface_to_data_url(surface, format, UInt32(max(quality, 0) * 100)) {
			defer { canvas_native_string_destroy(url) }
			return String(cString: url)
		}
		if(engine == .None){
			let rect = CGRect(x: 0, y: 0, width: surfaceWidth, height: surfaceHeight)
			let renderer = UIGraphicsImageRenderer(bounds: rect)
			
			let image = renderer.image { context in
				UIColor.white.setFill()
				context.fill(rect)
			}
			
			let base64ImageString: String
			
			switch format {
			case "image/jpeg", "image/jpg":
				if let data = image.jpegData(compressionQuality: CGFloat(quality)) {
					base64ImageString = data.base64EncodedString()
				} else if let data = image.pngData() {
					base64ImageString = data.base64EncodedString()
				} else {
					return "data:,"
				}
			case "image/heic", "image/heic-sequence":
				if #available(iOS 17.0, tvOS 17.0, *), let data = image.heicData() {
					base64ImageString = data.base64EncodedString()
				} else {
					return "data:,"
				}
			default:
				if let data = image.pngData() {
					base64ImageString = data.base64EncodedString()
				} else {
					return "data:,"
				}
			}
			
			return "data:\(format);base64,\(base64ImageString)"
		}
		return "data:,"
	}
	
	@objc public func initContext(
		_ type: String,
		_ alpha: Bool = true,
		_ antialias: Bool = true,
		_ depth: Bool = true,
		_ failIfMajorPerformanceCaveat: Bool = false,
		_ powerPreference: Int32 = 0,
		_ premultipliedAlpha: Bool = true,
		_ preserveDrawingBuffer: Bool = false,
		_ stencil: Bool = false,
		_ desynchronized: Bool = false,
		_ xrCompatible: Bool = false,
		_ willReadFrequently: Bool = false,
		_ colorSpace: Int32 = 0
	) {
		
		initContextWithContextAttributes(
			type,
			alpha,
			antialias,
			depth,
			failIfMajorPerformanceCaveat,
			powerPreference,
			premultipliedAlpha,
			preserveDrawingBuffer,
			stencil,
			desynchronized,
			xrCompatible,
			willReadFrequently,
			colorSpace
		)
	}
	private var offscreenSurface: OpaquePointer? = nil

	@objc public func transferToOffscreenSurface() -> Int64 {
		if nativeContext != 0 || offscreenSurface != nil {
			return 0
		}
		let density = autoScale ? Float(nscNativeScale()) : 1
		let direction: UInt32 = UIView.userInterfaceLayoutDirection(for: semanticContentAttribute) == .rightToLeft ? 1 : 0
		#if os(visionOS) || targetEnvironment(macCatalyst)
		let glLayer: UnsafeMutableRawPointer? = nil
		#else
		let glLayer: UnsafeMutableRawPointer? = Unmanaged.passUnretained(glView.layer).toOpaque()
		#endif
		let metalLayer = Unmanaged.passUnretained(mtlView.layer).toOpaque()
		guard let surface = canvas_native_offscreen_surface_create_ios(UInt32(surfaceWidth), UInt32(surfaceHeight), density, density * 160, direction, CanvasColorSpaceSrgb, metalLayer, mtlView.getDevicePtr(), mtlView.getQueuePtr(), mtlView.sampleCount, glLayer) else {
			return 0
		}
		offscreenSurface = surface
		let sink = Unmanaged.passRetained(NSCOffscreenSink(self)).toOpaque()
		canvas_native_offscreen_surface_set_ui_sink(surface, CanvasOffscreenUiSink(data: sink, call: nscOffscreenSinkCall, release: nscOffscreenSinkRelease))
		canvas_native_offscreen_surface_reference(surface)
		return Int64(Int(bitPattern: surface))
	}

	fileprivate func offscreenEvent(_ event: CanvasOffscreenEvent, _ a: Int, _ b: Int) {
		if event == CanvasOffscreenEventResize {
			setSurfaceSize(a, b)
		} else if event == CanvasOffscreenEventEngine {
			let alpha = b == 1
			isOpaque = !alpha
			// 2: CanvasOffscreenEngine::GL.
			if a == 2 {
				glView.isOpaque = !alpha
				glView.layer.isOpaque = !alpha
				glView.isHidden = false
			} else {
				mtlView.isOpaque = !alpha
				mtlView.isHidden = false
			}
		}
	}

	@objc public func initWebGPUContext(_ instance: Int64){
		if (nativeContext != 0) {
			return
		}
		nativeContext = CanvasHelpers.initWebGPUWithView(instance, self, UInt32(surfaceWidth) as UInt32, UInt32(surfaceHeight) as UInt32)
		mtlView.isHidden = false
		engine = .GPU
	}
	
	
	func initContextWithContextAttributes(
		_ type: String,
		_ alpha: Bool,
		_ antialias: Bool,
		_ depth: Bool,
		_ failIfMajorPerformanceCaveat: Bool,
		_ powerPreference: Int32,
		_ premultipliedAlpha: Bool,
		_ preserveDrawingBuffer: Bool,
		_ stencil: Bool,
		_ desynchronized: Bool,
		_ xrCompatible: Bool,
		_ willReadFrequently: Bool,
		_ colorSpace: Int32
	) {
		if (nativeContext != 0) {
			return
		}
		var version: Int32 = -1
		var isCanvas = false
		switch (type) {
		case "2d":
			version = 0
			isCanvas = true
			is2D = isCanvas
			self.willReadFrequently = willReadFrequently
			break
		case "experimental-webgl", "webgl":
			version = 1
			break
		case "experimental-webgl2", "webgl2":
			version = 2
			break
		default:
			break
		}
		
		if (version == -1) {
			return
		}
		
		var density = Float(nscNativeScale())
		
		if (!autoScale) {
			density = 1
		}
		
		var direction: Int32 = 0
		if(UIView.userInterfaceLayoutDirection(for: semanticContentAttribute) == .rightToLeft){
			direction = 1
		}
		
		var isWideGamutSupported: Bool = false
		
		var cs = colorSpace
		if nscIsWideGamut() {
			isWideGamutSupported = true
		}
		
		if(!isWideGamutSupported && cs == 1){
			cs = 0
		}
		
		
		if(is2D && willReadFrequently){
			isOpaque = !alpha
			var cs = CanvasColorSpaceSrgb
			if(colorSpace == 1){
				cs = CanvasColorSpaceP3
			}
			
			nativeContext = canvas_native_ios_context_init_context_with_custom_surface(Float(drawingBufferWidth), Float(drawingBufferHeight), density, alpha, -16777216, density * 160, direction, cs)
			
			cpuView.data = NSMutableData(length: Int(drawingBufferWidth * drawingBufferHeight) * 4)
			
			canvas_native_context_set_render_func(nativeContext, Unmanaged.passRetained(cpuView).toOpaque(), CPURender)
			engine = .CPU
			cpuView.isHidden = false
		}else if((is2D && NSCCanvas.forceGL) || version == 1 || version == 2){
			// visionOS and Mac Catalyst have no OpenGL ES, so GL-backed 2D and WebGL are unavailable.
			// This branch compiles out; 2D falls through to the Metal path below, and a WebGL
			// request leaves nativeContext == 0 (gracefully unsupported).
			#if !os(visionOS) && !targetEnvironment(macCatalyst)
			var properties: [String: Any] = [:]
			let useWebGL = !isCanvas
			if(useWebGL && preserveDrawingBuffer){
				properties[kEAGLDrawablePropertyRetainedBacking] = NSNumber(value: preserveDrawingBuffer)
			}
			
			if(alpha){
				properties[kEAGLDrawablePropertyColorFormat] = kEAGLColorFormatRGBA8
				isOpaque = false
				glView.isOpaque = false
				glView.eaglLayer.isOpaque = false
			}else {
				properties[kEAGLDrawablePropertyColorFormat] = kEAGLColorFormatRGBA8
				isOpaque = true
				glView.eaglLayer.isOpaque = true
				glView.isOpaque = true
			}
			
			
			if(!properties.isEmpty){
				glView.eaglLayer.drawableProperties = properties
			}
			
			// Depth and stencil come with the context's drawing buffer, from its attributes.
			if(is2D){
				// Use surfaceWidth/Height directly — at this point engine is still .None so
				// drawingBufferWidth would return glView.frame * scale, which has float
				// precision loss from the divide-then-multiply round-trip in forceLayout.
				nativeContext = CanvasHelpers.create2DContext(self, Int32(surfaceWidth), Int32(surfaceHeight), alpha, density, -16777216, density * 160, direction, colorSpace)
			}else {
				nativeContext = CanvasHelpers.initWebGLWithView(self, alpha, antialias, depth, failIfMajorPerformanceCaveat, powerPreference, premultipliedAlpha, preserveDrawingBuffer, stencil, desynchronized, xrCompatible, version, threadedWebGL)
			}
			
			engine = .GL
			
			glView.isHidden = false
			#endif
		}else if(is2D) {
			isOpaque = !alpha
			mtlView.isOpaque = !alpha
			
			if(cs == 1){
				if #available(iOS 13.0, tvOS 13.0, *) {
					(mtlView.layer as! CAMetalLayer).colorspace = CGColorSpace(name: CGColorSpace.displayP3)
				}
			}
			
			
			nativeContext = CanvasHelpers.create2DContextMetal(self, alpha, density, -16777216, density * 160, direction, cs)
			engine = .GPU
			mtlView.isHidden = false
			updateDisplayed()
		}
		
		
		
	}
	
	@objc public func create2DContext(
		_ alpha: Bool,
		_ antialias: Bool,
		_ depth: Bool,
		_ failIfMajorPerformanceCaveat: Bool,
		_ powerPreference: Int32,
		_ premultipliedAlpha: Bool,
		_ preserveDrawingBuffer: Bool,
		_ stencil: Bool,
		_ desynchronized: Bool,
		_ xrCompatible: Bool,
		_ fontColor: Int32,
		_ willReadFrequently: Bool,
		_ colorSpace: Int32
	) -> Int64 {
		
		if(nativeContext != 0){
			return nativeContext
		}
		
		initContext(
			"2d",
			alpha,
			antialias,
			depth,
			failIfMajorPerformanceCaveat,
			powerPreference,
			premultipliedAlpha,
			preserveDrawingBuffer,
			stencil,
			desynchronized,
			xrCompatible,
			willReadFrequently,
			colorSpace
		)
		
		return nativeContext
	}
	
	
	
	public func snapshot(_ flip: Bool) -> UIImage?{
		if(is2D && !willReadFrequently){
			CanvasHelpers.flush2DContext(nativeContext)
		}
		var snapshot: UIImage? = nil
		if(engine == .GL){
			if(is2D){
				snapshot = CanvasHelpers.snapshot2DContext(nativeContext, surfaceWidth, surfaceHeight)
			}else {
				snapshot = CanvasHelpers.snapshotWebGL(nativeContext)
			}
		}else if(engine == .GPU){
			if(is2D && nativeContext != 0){
				snapshot = CanvasHelpers.snapshot2DContext(nativeContext, surfaceWidth, surfaceHeight)
			}
		}else if(engine == .CPU){
			snapshot = cpuView.snapshot()
		}
		
		if(flip){
			return snapshot?.withHorizontallyFlippedOrientation()
		}
		return snapshot
	}
	
	
	#if !os(visionOS) && !targetEnvironment(macCatalyst)
	var renderer: NSCRender? = nil
	#endif
	@discardableResult public func render() -> Bool{
		if(engine == .GL){
			return CanvasHelpers.flushWebGL(nativeContext)
		}
		
		if(is2D && engine == .GPU){
			mtlView.present()
		}
		
		return false
	}
	
	private var enterBackgroundNotification: Any?
	private var becomeActiveNotification: Any?
	var enterBackgroundListener: (()-> Void)?
	var becomeActiveListener: (()-> Void)?
	private func setup(){
		self.enterBackgroundNotification = NotificationCenter.default.addObserver(forName: UIApplication.didEnterBackgroundNotification, object: nil, queue: nil){ _ in
			self.enterBackgroundListener?()
		}
		
		self.becomeActiveNotification = NotificationCenter.default.addObserver(forName: UIApplication.didBecomeActiveNotification, object: nil, queue: nil) { _ in
			self.becomeActiveListener?()
		}
	}
	
	private var handler: NSCTouchHandler?
	
	public var touchEventListener: ((String, UIGestureRecognizer) -> Void)?

	// MARK: - Remote / keyboard presses
	//
	// On tvOS the Siri Remote and game controllers deliver UIPress events instead of touches.
	// They are forwarded through the same listener as touch events, as a `key` event carrying DOM
	// key names (ArrowUp, ArrowDown, ArrowLeft, ArrowRight, Enter, Escape, MediaPlayPause) so the JS
	// side can dispatch KeyboardEvents. tvOS only: on iOS the canvas keeps its default responder
	// behaviour and does not intercept UIPress events.
	#if os(tvOS)
	public override var canBecomeFirstResponder: Bool { true }

	// tvOS routes remote presses through the focus engine: the canvas must be focusable to receive
	// them when it is the only content on screen.
	public override var canBecomeFocused: Bool { true }

	private func focusOnWindow() {
		if window != nil {
			becomeFirstResponder()
			setNeedsFocusUpdate()
		}
	}

	private static func domKey(for type: UIPress.PressType) -> (key: String, code: String)? {
		switch type {
		case .upArrow: return ("ArrowUp", "ArrowUp")
		case .downArrow: return ("ArrowDown", "ArrowDown")
		case .leftArrow: return ("ArrowLeft", "ArrowLeft")
		case .rightArrow: return ("ArrowRight", "ArrowRight")
		case .select: return ("Enter", "Enter")
		case .menu: return ("Escape", "Escape")
		case .playPause: return ("MediaPlayPause", "MediaPlayPause")
		@unknown default: return nil
		}
	}

	private func forwardPresses(_ presses: Set<UIPress>, phase: String) -> Bool {
		guard let listener = touchEventListener else { return false }
		var handled = false
		for press in presses {
			guard let mapped = NSCCanvas.domKey(for: press.type) else { continue }
			let json = "{\"event\":\"key\",\"phase\":\"\(phase)\",\"key\":\"\(mapped.key)\",\"code\":\"\(mapped.code)\"}"
			listener(json, handler?.gestureRecognizer ?? UIGestureRecognizer())
			handled = true
		}
		return handled
	}

	// The presses are forwarded and then passed up the responder chain, so system behaviour
	// (Menu returning to the home screen, focus navigation) is preserved.
	public override func pressesBegan(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
		_ = forwardPresses(presses, phase: "down")
		super.pressesBegan(presses, with: event)
	}

	public override func pressesEnded(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
		_ = forwardPresses(presses, phase: "up")
		super.pressesEnded(presses, with: event)
	}

	public override func pressesCancelled(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
		_ = forwardPresses(presses, phase: "up")
		super.pressesCancelled(presses, with: event)
	}
	#endif
	
	required init?(coder: NSCoder) {
		let scale = nscNativeScale()
		// passing 300 px * 150 px
		// by default it will use dpi but we want px
		let unscaledWidth = (300 / scale).rounded(.down)
		let unscaledHeight = (150 / scale).rounded(.down)
		
		let frame = CGRect(x: 0, y: 0, width: unscaledWidth, height: unscaledHeight)
		mtlView = NSCMTLView(frame: frame)
		glView = CanvasGLView(frame: frame)
		cpuView	= CanvasCPUView(frame: frame)
		mtlView.drawableSize = CGSize(width: 300, height: 150)
		super.init(coder: coder)
		initializeView()
	}
	
	
	public override init(frame: CGRect) {
		let scale = nscNativeScale()
		// passing 300 px * 150 px
		// by default it will use dpi but we want px
		let unscaledWidth = (300 / scale).rounded(.down)
		let unscaledHeight = (150 / scale).rounded(.down)
		
		mtlView = NSCMTLView(frame: CGRect(x: 0, y: 0, width: unscaledWidth, height: unscaledHeight))
		glView = CanvasGLView(frame: CGRect(x: 0, y: 0, width: unscaledWidth, height: unscaledHeight))
		cpuView	= CanvasCPUView(frame: CGRect(x: 0, y: 0, width: unscaledWidth, height: unscaledHeight))
		mtlView.drawableSize = CGSize(width: 300, height: 150)
		super.init(frame: frame)
		initializeView()
	}
	
	
	
	private func initializeView(){
		setup()
		let scale = nscNativeScale()
		glView.contentScaleFactor = scale
		mtlView.contentScaleFactor = scale
		
		glView.canvas = self
		mtlView.canvas = self
		cpuView.canvas = self
		handler = NSCTouchHandler(canvas: self)
		backgroundColor = .clear
		glView.isHidden = true
		mtlView.isHidden = true
		cpuView.isHidden = true
		addSubview(glView)
		addSubview(mtlView)
		addSubview(cpuView)
		scaleSurface()
		
		self.isOpaque = false
		mtlView.isOpaque = false
		cpuView.isOpaque = false
		handler!.attach()
		NSCKeyboard.install()
	}
	
	/// Whether a page listens for wheel events: the views around the canvas scroll otherwise.
	public var handlesWheel = false {
		didSet {
			handler?.updateWheel()
		}
	}
	
	public var ignoreTouchEvents = false {
		didSet {
			if(ignoreTouchEvents){
				handler!.detach()
			}else {
				handler!.attach()
			}
		}
	}
	
	
	var readyListener: NSCCanvasListener?
	public func setListener(_ listener: NSCCanvasListener?){
		readyListener = listener
	}
	
	private var isLoaded: Bool = false
	private var lastLayoutBoundsSize: CGSize = .zero
	private var lastScaledSurfaceFrame: CGRect = .null
	private var lastScaledSurfaceTransform: CATransform3D = CATransform3DIdentity
	
	
	private var batchingSizeChange = false
	
	public var surfaceWidth: Int = 300 {
		didSet {
			if(!batchingSizeChange) {
				forceLayout(CGFloat(surfaceWidth), CGFloat(surfaceHeight))
				resize()
			}
		}
	}
	
	
	public var surfaceHeight: Int = 150 {
		didSet {
			if(!batchingSizeChange) {
				forceLayout(CGFloat(surfaceWidth), CGFloat(surfaceHeight))
				resize()
			}
		}
	}
	
	@objc public func setSurfaceSize(_ width: Int, _ height: Int) {
		if(width == surfaceWidth && height == surfaceHeight) {
			return
		}
		batchingSizeChange = true
		surfaceWidth = width
		surfaceHeight = height
		batchingSizeChange = false
		forceLayout(CGFloat(width), CGFloat(height))
		resize()
	}
	
	private func resize(){
		if let surface = offscreenSurface {
			scaleSurface()
			canvas_native_offscreen_surface_view_resized(surface)
			return
		}
		if(nativeContext == 0){
			scaleSurface()
			return
		}
		if(!is2D && engine == .GPU){
			let width = UInt32(surfaceWidth)
			let height =  UInt32(surfaceHeight)
			CanvasHelpers.resizeWebGPUWithView(nativeContext, self, width, height)
			scaleSurface()
			return
		}
		// A 2D context reallocates its GL drawable as it resizes.
		if(engine == .GL && !is2D){
			CanvasHelpers.resizeWebGL(nativeContext, surfaceWidth, surfaceHeight)
		}
		if(is2D){
			CanvasHelpers.resize2DContext(nativeContext, Float(surfaceWidth), Float(surfaceHeight))
		}
		
		scaleSurface()
		
		if(is2D && willReadFrequently){
			cpuView.setNeedsDisplay()
		}
	}
	
	public func forceLayout(_ width: CGFloat, _ height: CGFloat){
		var unscaledWidth = width.rounded(.down)
		var unscaledHeight = height.rounded(.down)
		let scale = nscNativeScale()
		if(unscaledWidth.isZero || unscaledWidth.isLess(than: .zero)){
			unscaledWidth = 1
		}else {
			unscaledWidth = unscaledWidth / scale
		}

		if(unscaledHeight.isZero || unscaledHeight.isLess(than: .zero)){
			unscaledHeight = 1
		}else {
			unscaledHeight = unscaledHeight / scale
		}

		// MUST reset transforms to identity before setting frame.
		// Apple docs: "If the transform property is not the identity transform, the value of
		// this property [frame] is undefined and therefore should be ignored."
		// Setting frame on a view with a non-identity transform (applied by scaleSurface)
		// causes UIKit to compute wrong layer.position, resulting in misplaced child views.
		CATransaction.begin()
		CATransaction.setDisableActions(true)
		glView.layer.transform = CATransform3DIdentity
		mtlView.layer.transform = CATransform3DIdentity
		cpuView.layer.transform = CATransform3DIdentity
		CATransaction.commit()
		lastScaledSurfaceFrame = .null
		lastScaledSurfaceTransform = CATransform3DIdentity

		glView.frame = CGRect(x: 0, y: 0, width: unscaledWidth, height: unscaledHeight)
		mtlView.frame = CGRect(x: 0, y: 0, width: unscaledWidth, height: unscaledHeight)
		// A transferred view's drawable is sized by its render thread.
		if offscreenSurface == nil {
			mtlView.drawableSize = CGSize(width: width.rounded(.down), height: height.rounded(.down))
		}

		cpuView.frame = CGRect(x: 0, y: 0, width: unscaledWidth, height: unscaledHeight)

		cpuView.data = NSMutableData(length: Int(surfaceWidth * surfaceHeight) * 4)

		glView.setNeedsLayout()
		mtlView.setNeedsLayout()
		cpuView.setNeedsLayout()
		glView.layoutIfNeeded()
		mtlView.layoutIfNeeded()
		cpuView.layoutIfNeeded()
	}
	
	public func context2DTest(_ context: Int64){
		canvas_native_context_2d_test(context)
	}
	
	public func context2DPathTest(_ context: Int64){
		canvas_native_context_2d_path_test(context)
	}
	
	public func context2DConic(_ context: Int64){
		canvas_native_context_2d_conic_test(context)
	}
	
	private func makeSurfaceTransform() -> CATransform3D? {
		if(weblikeScale || surfaceWidth <= 0 || surfaceHeight <= 0){
			return nil
		}
		
		let viewSize = bounds.size
		guard viewSize.width > 0,
			  viewSize.height > 0,
			  viewSize.width.isFinite,
			  viewSize.height.isFinite else {
			return nil
		}
		
		let density = autoScale ? nscNativeScale() : 1
		let contentWidth = CGFloat(surfaceWidth) / density
		let contentHeight = CGFloat(surfaceHeight) / density
		
		guard contentWidth > 0, contentHeight > 0 else {
			return nil
		}
		
		let scaleX = viewSize.width / contentWidth
		let scaleY = viewSize.height / contentHeight
		
		guard scaleX.isFinite, scaleY.isFinite, scaleX > 0, scaleY > 0 else {
			return nil
		}
		
		let finalScaleX: CGFloat
		let finalScaleY: CGFloat
		
		switch(fit){
		case .None:
			return CATransform3DIdentity
		case .Fill:
			finalScaleX = scaleX
			finalScaleY = scaleY
		case .FitX:
			finalScaleX = scaleX
			finalScaleY = scaleX
		case .FitY:
			finalScaleX = scaleY
			finalScaleY = scaleY
		case .ScaleDown:
			let scale = min(min(scaleX, scaleY), 1)
			finalScaleX = scale
			finalScaleY = scale
		}
		
		return CATransform3DMakeScale(finalScaleX, finalScaleY, 1)
	}
	
	private func scaleSurface(){
		guard let transform = makeSurfaceTransform() else {
			CATransaction.begin()
			CATransaction.setDisableActions(true)
			glView.layer.transform = CATransform3DIdentity
			mtlView.layer.transform = CATransform3DIdentity
			cpuView.layer.transform = CATransform3DIdentity
			CATransaction.commit()
			lastScaledSurfaceFrame = .null
			lastScaledSurfaceTransform = CATransform3DIdentity
			return
		}
		
		let density = autoScale ? nscNativeScale() : 1
		let contentWidth = CGFloat(surfaceWidth) / density
		let contentHeight = CGFloat(surfaceHeight) / density
		let viewSize = bounds.size
		
		guard contentWidth > 0,
			  contentHeight > 0,
			  viewSize.width > 0,
			  viewSize.height > 0 else {
			return
		}
		
		let originX: CGFloat
		let originY: CGFloat
		switch(fit){
		case .None:
			originX = 0
			originY = 0
		default:
			originX = (viewSize.width - contentWidth) / 2
			originY = (viewSize.height - contentHeight) / 2
		}
		
		let surfaceFrame = CGRect(x: originX, y: originY, width: contentWidth, height: contentHeight)
		let frameChanged = !surfaceFrame.equalTo(lastScaledSurfaceFrame)
		let transformChanged = !CATransform3DEqualToTransform(transform, lastScaledSurfaceTransform)
		
		if(!frameChanged && !transformChanged){
			return
		}
		
		CATransaction.begin()
		CATransaction.setDisableActions(true)
		if(frameChanged){
			glView.layer.transform = CATransform3DIdentity
			mtlView.layer.transform = CATransform3DIdentity
			cpuView.layer.transform = CATransform3DIdentity
			
			glView.frame = surfaceFrame
			mtlView.frame = surfaceFrame
			cpuView.frame = surfaceFrame
		}
		
		if(transformChanged){
			glView.layer.transform = transform
			mtlView.layer.transform = transform
			cpuView.layer.transform = transform
		}
		CATransaction.commit()
		
		lastScaledSurfaceFrame = surfaceFrame
		lastScaledSurfaceTransform = transform
	}
	
	
	public override func didMoveToWindow() {
		super.didMoveToWindow()
		updateDisplayed()
		#if os(tvOS)
		focusOnWindow()
		#endif
	}

	/// A Metal 2D canvas outside a window (e.g. one a library draws text into) does not present.
	private func updateDisplayed() {
		if is2D && engine == .GPU && nativeContext != 0 {
			canvas_native_ios_context_set_displayed(nativeContext, window != nil)
		}
	}

	public override func layoutSubviews() {
		super.layoutSubviews()
		let currentBoundsSize = bounds.size
		let boundsChanged = currentBoundsSize != lastLayoutBoundsSize
		lastLayoutBoundsSize = currentBoundsSize

		if(!isLoaded && surfaceWidth > 0 && surfaceHeight > 0){
			self.isLoaded = true
			scaleSurface()
			let event = Timer(timeInterval: 0, repeats: false) { _ in
				self.readyListener?.contextReady()
			}
			RunLoop.current.add(event, forMode: .common)
		}else if(boundsChanged) {
			// A UIKit/NativeScript layout pass changed the on-screen view size without changing
			// the backing surface dimensions. Recompute the transform only; avoid an expensive
			// context resize/rebind when the drawing buffer size is unchanged.
			scaleSurface()
		}
	}
	
	deinit {
		if let surface = offscreenSurface {
			canvas_native_offscreen_surface_detach_view(surface)
			canvas_native_offscreen_surface_release(surface)
			offscreenSurface = nil
		}
		if(nativeContext != 0){
			if(is2D){
				CanvasHelpers.release2DContext(nativeContext)
			}else if(engine == .GL){
				CanvasHelpers.releaseWebGL(nativeContext)
			}else if(engine == .GPU){
				CanvasHelpers.releaseWebGPU(nativeContext)
			}
			nativeContext = 0
		}
		
		if(glPtr != nil){
			let _ = Unmanaged<AnyObject>.fromOpaque(glPtr!).takeRetainedValue()
		}
		
		if(mtlPtr != nil){
			let _ = Unmanaged<AnyObject>.fromOpaque(mtlPtr!).takeRetainedValue()
		}
		
		if(mtlLayerPtr != nil){
			let _ = Unmanaged<AnyObject>.fromOpaque(mtlLayerPtr!).takeRetainedValue()
		}
		
		
		if(enterBackgroundNotification != nil){
			NotificationCenter.default.removeObserver(enterBackgroundNotification!)
		}
		
		if(becomeActiveNotification != nil){
			NotificationCenter.default.removeObserver(becomeActiveNotification!)
		}
	}
	
	@objc public static func getBoundingClientRect(_ view: UIView, _ buffer: UnsafeMutableRawPointer) {
		view.getBoundingClientRect(buffer)
	}
	
}

extension UIView {
	@objc public func getBoundingClientRect(_ buffer: UnsafeMutableRawPointer){
		let bytes = buffer.assumingMemoryBound(to: Float.self)
		let x = Float(self.frame.origin.x)
		let y = Float(self.frame.origin.y)
		let width = Float(self.frame.size.width)
		let height = Float(self.frame.size.height)
		bytes.pointee = y
		(bytes + 1).pointee = x + width
		(bytes + 2).pointee = y + height
		(bytes + 3).pointee = x
		(bytes + 4).pointee = width
		(bytes + 5).pointee = height
		(bytes + 6).pointee = x
		(bytes + 7).pointee = y
	}
}

extension String {
	subscript(_ range: CountableRange<Int>) -> String {
		let idx1 = index(startIndex, offsetBy: max(0, range.lowerBound))
		let idx2 = index(startIndex, offsetBy: min(self.count, range.upperBound))
		return String(self[idx1..<idx2])
	}
}


extension MTLTexture {
	
	func toImage() -> UIImage? {
		let ciImage = CIImage(mtlTexture: self, options: nil)?.oriented(.downMirrored)
		
		let ciContext = CIContext(mtlDevice: self.device)
		
		guard let cgImage = ciContext.createCGImage(ciImage!, from: ciImage!.extent) else {
			return nil
		}
		
		return UIImage(cgImage: cgImage)
	}
}

private final class NSCOffscreenSink {
	weak var canvas: NSCCanvas?

	init(_ canvas: NSCCanvas) {
		self.canvas = canvas
	}

	func send(_ event: CanvasOffscreenEvent, _ a: UInt32, _ b: UInt32) {
		let run: () -> Void = { [weak self] in
			self?.canvas?.offscreenEvent(event, Int(a), Int(b))
		}
		if Thread.isMainThread {
			run()
		} else {
			DispatchQueue.main.async(execute: run)
		}
	}
}

private let nscOffscreenSinkCall: @convention(c) (UnsafeMutableRawPointer?, CanvasOffscreenEvent, UInt32, UInt32) -> Void = { data, event, a, b in
	guard let data = data else { return }
	Unmanaged<NSCOffscreenSink>.fromOpaque(data).takeUnretainedValue().send(event, a, b)
}

private let nscOffscreenSinkRelease: @convention(c) (UnsafeMutableRawPointer?) -> Void = { data in
	guard let data = data else { return }
	Unmanaged<NSCOffscreenSink>.fromOpaque(data).release()
}
