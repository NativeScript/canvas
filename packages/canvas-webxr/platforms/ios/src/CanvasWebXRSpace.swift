#if os(visionOS)
import ARKit
import CanvasNative
import CompositorServices
import SwiftUI

/// Shows `immersive-vr` sessions. The app lists it in its scenes, after `NativeScriptMainWindow()`.
struct CanvasWebXRSpace: Scene {
    static let id = "NSCCanvasWebXR"

    init() {
        NSCCanvasWebXRSpace.declared = true
    }

    var body: some Scene {
        ImmersiveSpace(id: Self.id) {
            CompositorLayer(configuration: LayerConfiguration()) { renderer in
                NSCCanvasWebXRSpace.headset = Headset(renderer)
            }
        }
        .immersionStyle(selection: .constant(.full), in: .full)
    }
}

private struct LayerConfiguration: CompositorLayerConfiguration {
    func makeConfiguration(capabilities: LayerRenderer.Capabilities, configuration: inout LayerRenderer.Configuration) {
        // The page's view is not sRGB: colours reach the headset encoded, as they do a canvas.
        configuration.colorFormat = .bgra8Unorm_srgb
        configuration.colorUsage = [.renderTarget, .shaderRead]
        configuration.depthFormat = .depth32Float
        // WebXR has no way to tell the page about it.
        configuration.isFoveationEnabled = false
        configuration.layout = capabilities.supportedLayouts(options: []).contains(.layered) ? .layered : .dedicated
    }
}

@objc public class NSCCanvasWebXRSpace: NSObject {
    static var declared = false
    static var headset: Headset?
    private static var closing: LayerRenderer?

    /// Gives the runtime the headset.
    @objc public static func install() {
        canvas_native_webxr_set_headset(CanvasXRHeadset(
            supported: { NSCCanvasWebXRSpace.declared },
            start: { size in
                guard let headset = NSCCanvasWebXRSpace.headset, let size else { return false }
                size[0] = UInt32(headset.viewCount)
                size[1] = UInt32(headset.width)
                size[2] = UInt32(headset.height)
                return true
            },
            stop: { NSCCanvasWebXRSpace.close() },
            state: {
                switch NSCCanvasWebXRSpace.headset?.renderer.state {
                case .running: return 0
                case .paused: return 1
                default: return 2
                }
            },
            begin_frame: { frame in
                guard let frame else { return false }
                return NSCCanvasWebXRSpace.headset?.beginFrame(&frame.pointee) ?? false
            },
            end_frame: { queue, drawn in NSCCanvasWebXRSpace.headset?.endFrame(queue, drawn: drawn) }
        ))
    }

    /// `done` takes what went wrong, if anything did.
    @objc public static func open(_ done: @escaping (String?) -> Void) {
        Task { @MainActor in
            // The system opens one space at a time.
            let ready = await until { closing.map { $0.state == .invalidated } ?? true }
            closing = nil
            if ready {
                post("NativeScriptWindowOpen")
            }
            // The first frame tells how large they are.
            if ready, await until({ headset?.showNothing() ?? false }) {
                done(nil)
            } else {
                close()
                done("The immersive space did not open")
            }
        }
    }

    @MainActor
    private static func until(_ condition: () -> Bool) async -> Bool {
        let deadline = ContinuousClock.now + .seconds(10)
        while !condition() {
            if ContinuousClock.now > deadline {
                return false
            }
            try? await Task.sleep(for: .milliseconds(10))
        }
        return true
    }

    private static func close() {
        guard let headset else { return }
        self.headset = nil
        headset.stop()
        if headset.renderer.state != .invalidated {
            closing = headset.renderer
            post("NativeScriptWindowClose")
        }
    }

    /// To the coordinator in @nativescript/core's NativeScriptMainWindow.swift.
    private static func post(_ name: String) {
        NotificationCenter.default.post(name: Notification.Name(name), object: nil, userInfo: ["type": CanvasWebXRSpace.id, "isImmersive": true])
    }
}

#if targetEnvironment(simulator)
/// The simulator's origin is at the head, not the floor.
private let floorToOrigin: Float = 1.6
#else
private let floorToOrigin: Float = 0
#endif

final class Headset {
    let renderer: LayerRenderer
    private(set) var viewCount = 0
    private(set) var width = 0
    private(set) var height = 0
    private let session = ARKitSession()
    private let tracking = WorldTrackingProvider()
    private let ownQueue: MTLCommandQueue?
    private var frame: (LayerRenderer.Frame, LayerRenderer.Drawable, any MTLTexture)?
    private var head = matrix_identity_float4x4
    private var pinches: [SpatialEventCollection.Event.ID: Int32] = [:]
    private var nextPinch: Int32 = 0

    init(_ renderer: LayerRenderer) {
        self.renderer = renderer
        ownQueue = renderer.device.makeCommandQueue()
        Task { [session, tracking] in try? await session.run([tracking]) }
        renderer.onSpatialEvent = { [weak self] events in
            for event in events {
                self?.pinch(event)
            }
        }
    }

    func stop() {
        endFrame(nil, drawn: false)
        session.stop()
    }

    func showNothing() -> Bool {
        var unused = CanvasXRHeadsetFrame()
        guard renderer.state == .running, beginFrame(&unused) else { return false }
        endFrame(nil, drawn: false)
        return true
    }

    func beginFrame(_ out: inout CanvasXRHeadsetFrame) -> Bool {
        guard frame == nil, let next = renderer.queryNextFrame(), let timing = next.predictTiming() else { return false }
        next.startUpdate()
        next.endUpdate()
        next.startSubmission()
        guard let drawable = next.queryDrawable(), let texture = drawable.colorTextures[0].makeTextureView(pixelFormat: .bgra8Unorm) else {
            next.endSubmission()
            return false
        }
        frame = (next, drawable, texture)
        viewCount = min(drawable.views.count, 2)
        width = texture.width
        height = texture.height

        let (seconds, attoseconds) = LayerRenderer.Clock.Instant.epoch.duration(to: timing.presentationTime).components
        let time = Double(seconds) + Double(attoseconds) / 1e18
        let anchor = tracking.state == .running ? tracking.queryDeviceAnchor(atTimestamp: time) : nil
        drawable.deviceAnchor = anchor
        out.time = time * 1000
        out.texture = Unmanaged.passUnretained(texture).toOpaque()
        out.tracked = anchor?.isTracked ?? false
        if let anchor {
            head = anchor.originFromAnchorTransform
            head.columns.3.y += floorToOrigin
        }
        out.head = CanvasXRPose(head)
        out.view_count = UInt32(viewCount)
        withUnsafeMutableBytes(of: &out.views) { bytes in
            let views = bytes.bindMemory(to: CanvasXRHeadsetView.self)
            for (index, view) in drawable.views.prefix(viewCount).enumerated() {
                let viewport = view.textureMap.viewport
                views[index].pose = CanvasXRPose(head * view.transform)
                views[index].viewport = (UInt32(viewport.originX), UInt32(viewport.originY), UInt32(viewport.width), UInt32(viewport.height))
                let projection = projection(drawable, index)
                withUnsafeMutableBytes(of: &views[index].projection) { bytes in
                    let values = bytes.bindMemory(to: Double.self)
                    for value in 0..<16 {
                        values[value] = Double(projection[value / 4][value % 4])
                    }
                }
            }
        }
        return true
    }

    private func projection(_ drawable: LayerRenderer.Drawable, _ index: Int) -> simd_float4x4 {
        if #available(visionOS 2.0, *) {
            return drawable.computeProjection(viewIndex: index)
        }
        let tangents = drawable.views[index].tangents
        let (left, right, top, bottom) = (tangents[0], tangents[1], tangents[2], tangents[3])
        return simd_float4x4(
            [2 / (left + right), 0, 0, 0],
            [0, 2 / (top + bottom), 0, 0],
            [(right - left) / (left + right), (top - bottom) / (top + bottom), 0, -1],
            [0, 0, 0, 0]
        )
    }

    func endFrame(_ queue: UnsafeMutableRawPointer?, drawn: Bool) {
        guard let (frame, drawable, _) = frame else { return }
        self.frame = nil
        defer { frame.endSubmission() }
        let shared = queue.flatMap { Unmanaged<AnyObject>.fromOpaque($0).takeUnretainedValue() as? any MTLCommandQueue }
        guard let commands = (shared ?? ownQueue)?.makeCommandBuffer() else { return }
        for (color, depth) in zip(drawable.colorTextures, drawable.depthTextures) {
            let pass = MTLRenderPassDescriptor()
            pass.renderTargetArrayLength = color.textureType == .type2DArray ? color.arrayLength : 0
            // The page's depth isn't known, so all of it counts as 100 metres away. Depth is reversed.
            pass.depthAttachment.texture = depth
            pass.depthAttachment.loadAction = .clear
            pass.depthAttachment.storeAction = .store
            pass.depthAttachment.clearDepth = Double(drawable.depthRange.y) / 100
            if !drawn {
                pass.colorAttachments[0].texture = color
                pass.colorAttachments[0].loadAction = .clear
                pass.colorAttachments[0].storeAction = .store
                pass.colorAttachments[0].clearColor = MTLClearColor(red: 0, green: 0, blue: 0, alpha: 1)
            }
            commands.makeRenderCommandEncoder(descriptor: pass)?.endEncoding()
        }
        drawable.encodePresent(commandBuffer: commands)
        commands.commit()
    }

    private func pinch(_ event: SpatialEventCollection.Event) {
        let phase: UInt32
        switch event.phase {
        case .active: phase = pinches[event.id] == nil ? 0 : 1
        case .ended: phase = 2
        default: phase = 3
        }
        if phase == 0 {
            nextPinch += 1
            pinches[event.id] = nextPinch
        }
        guard let pointer = pinches[event.id] else { return }
        if phase > 1 {
            pinches[event.id] = nil
        }
        // An XrHandedness.
        var hand: UInt32 = 0
        if #available(visionOS 2.0, *), let chirality = event.chirality {
            hand = chirality == .left ? 1 : 2
        }
        let up = Double(floorToOrigin)
        var ray: [Double]?
        if let selection = event.selectionRay, selection.direction.length > 0 {
            ray = [selection.origin.x, selection.origin.y + up, selection.origin.z, selection.direction.x, selection.direction.y, selection.direction.z]
        } else if phase == 0 {
            // Taps from UI tests have no ray: point where the head does.
            let (origin, ahead) = (simd_double(head.columns.3), simd_double(-head.columns.2))
            ray = [origin.x, origin.y, origin.z, ahead.x, ahead.y, ahead.z]
        }
        guard let pose = event.inputDevicePose?.pose3D, simd_length(pose.rotation.quaternion.vector) > 0 else {
            return canvas_native_webxr_headset_pinch(pointer, phase, hand, ray, nil)
        }
        let rotation = pose.rotation.quaternion.vector
        var grip = CanvasXRPose(position: (pose.position.x, pose.position.y + up, pose.position.z), orientation: (rotation.x, rotation.y, rotation.z, rotation.w))
        canvas_native_webxr_headset_pinch(pointer, phase, hand, ray, &grip)
    }
}

private extension CanvasXRPose {
    init(_ transform: simd_float4x4) {
        let position = simd_double(transform.columns.3)
        let rotation = simd_double(simd_quatf(transform).normalized.vector)
        self.init(position: (position.x, position.y, position.z), orientation: (rotation.x, rotation.y, rotation.z, rotation.w))
    }
}
#endif
