import Foundation
import QuartzCore

/// requestIdleCallback for the thread that creates it.
@objc(NSCIdleCallbacks)
public class NSCIdleCallbacks: NSObject {
	private static let minRemaining = 1.0

	private let callback: (Int32, Double, Bool) -> Void
	private var order: [Int32] = []
	private var timeouts: [Int32: Timer?] = [:]
	private var link: CADisplayLink?
	private var frameEnd: CFTimeInterval = 0
	private var period: CFTimeInterval = 0

	@objc public init(callback: @escaping (Int32, Double, Bool) -> Void) {
		self.callback = callback
	}

	@objc(request::)
	public func request(_ id: Int32, _ timeout: Double) {
		var timer: Timer?
		if timeout > 0 {
			timer = Timer(timeInterval: timeout / 1000, repeats: false) { [weak self] _ in self?.run(id, 0, true) }
			RunLoop.current.add(timer!, forMode: .common)
		}
		order.append(id)
		timeouts.updateValue(timer, forKey: id)
		waitForFrame()
	}

	@objc(cancel:)
	public func cancel(_ id: Int32) {
		if let timer = timeouts.removeValue(forKey: id) {
			timer?.invalidate()
			order.removeAll { $0 == id }
		}
	}

	private func waitForFrame() {
		guard link == nil, !order.isEmpty else { return }
		link = CADisplayLink(target: self, selector: #selector(onFrame))
		link!.add(to: .current, forMode: .common)
	}

	@objc private func onFrame(_ link: CADisplayLink) {
		link.isPaused = true
		frameEnd = link.targetTimestamp
		period = link.targetTimestamp - link.timestamp
		let observer = CFRunLoopObserverCreateWithHandler(nil, CFRunLoopActivity.beforeWaiting.rawValue, false, 0) { [weak self] _, _ in self?.onIdle() }
		CFRunLoopAddObserver(CFRunLoopGetCurrent(), observer, .commonModes)
	}

	private func onIdle() {
		// A long frame ran past its own end: this one ends at the first vsync still to come.
		let late = CACurrentMediaTime() - frameEnd
		if late > 0, period > 0 { frameEnd += (late / period).rounded(.up) * period }
		// What these request waits for the next frame.
		for id in order {
			let remaining = (frameEnd - CACurrentMediaTime()) * 1000
			if remaining < Self.minRemaining { break }
			run(id, remaining, false)
		}
		if order.isEmpty {
			link?.invalidate()
			link = nil
		} else {
			link?.isPaused = false
		}
	}

	private func run(_ id: Int32, _ remaining: Double, _ didTimeout: Bool) {
		if timeouts[id] != nil {
			cancel(id)
			callback(id, remaining, didTimeout)
		}
	}
}
