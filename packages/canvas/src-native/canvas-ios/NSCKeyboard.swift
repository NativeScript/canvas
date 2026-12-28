//
//  NSCKeyboard.swift
//  CanvasNative
//

import Foundation
import UIKit

@objcMembers
@objc(NSCKeyboard)
public class NSCKeyboard: NSObject {
	/// Returns whether the page kept the key from the rest of the app.
	public static var listener: ((String) -> Bool)?

	#if os(tvOS)
	static func install() {}
	#else
	private static var installed = false

	/// Presses nothing in the responder chain took end at the window.
	static func install() {
		if installed { return }
		installed = true
		wrap(#selector(UIResponder.pressesBegan(_:with:)), "down")
		wrap(#selector(UIResponder.pressesEnded(_:with:)), "up")
		wrap(#selector(UIResponder.pressesCancelled(_:with:)), "up")
	}

	private static func wrap(_ selector: Selector, _ phase: String) {
		guard let method = class_getInstanceMethod(UIWindow.self, selector) else { return }
		typealias Presses = @convention(c) (AnyObject, Selector, NSSet, UIPressesEvent?) -> Void
		let original = unsafeBitCast(method_getImplementation(method), to: Presses.self)
		let block: @convention(block) (AnyObject, NSSet, UIPressesEvent?) -> Void = { window, presses, event in
			let rest = NSMutableSet()
			for case let press as UIPress in presses where !dispatch(press, phase) {
				rest.add(press)
			}
			if rest.count > 0 {
				original(window, selector, rest, event)
			}
		}
		let implementation = imp_implementationWithBlock(block)
		if !class_addMethod(UIWindow.self, selector, implementation, method_getTypeEncoding(method)) {
			method_setImplementation(method, implementation)
		}
	}

	private static weak var found: UIResponder?

	private static func isEditingText() -> Bool {
		found = nil
		UIApplication.shared.sendAction(#selector(UIResponder.nscFindFirstResponder), to: nil, from: nil, for: nil)
		return found is UITextInput
	}

	fileprivate static func report(_ responder: UIResponder) {
		found = responder
	}

	private static func dispatch(_ press: UIPress, _ phase: String) -> Bool {
		guard let listener = listener, #available(iOS 13.4, *), let key = press.key, !isEditingText() else { return false }
		return listener(json(usage: key.keyCode.rawValue, characters: key.characters, ignoringModifiers: key.charactersIgnoringModifiers, flags: key.modifierFlags, phase: phase))
	}

	static func json(usage: Int, characters: String, ignoringModifiers: String, flags: UIKeyModifierFlags, phase: String) -> String {
		let code = self.code(usage)
		let shortcut = flags.contains(.control) || flags.contains(.command)
		let event: [String: Any] = [
			"phase": phase,
			"key": self.key(code, shortcut ? ignoringModifiers : characters),
			"code": code,
			"repeat": false,
			"shiftKey": flags.contains(.shift),
			"ctrlKey": flags.contains(.control),
			"altKey": flags.contains(.alternate),
			"metaKey": flags.contains(.command)
		]
		guard let data = try? JSONSerialization.data(withJSONObject: event) else { return "{}" }
		return String(decoding: data, as: UTF8.self)
	}

	private static func key(_ code: String, _ characters: String) -> String {
		for modifier in ["Shift", "Control", "Alt", "Meta"] where code.hasPrefix(modifier) {
			return modifier
		}
		if code == "NumpadEnter" { return "Enter" }
		if named.contains(code) || code.range(of: "^F[0-9]+$", options: .regularExpression) != nil { return code }
		return characters.isEmpty ? "Unidentified" : characters
	}

	private static let named: Set<String> = [
		"Enter", "Escape", "Backspace", "Tab", "CapsLock", "PrintScreen", "ScrollLock", "Pause", "Insert", "Home", "PageUp",
		"Delete", "End", "PageDown", "ArrowRight", "ArrowLeft", "ArrowDown", "ArrowUp", "NumLock", "ContextMenu"
	]

	/// USB HID keyboard usages from 40 on.
	private static let codes: [String] = [
		"Enter", "Escape", "Backspace", "Tab", "Space", "Minus", "Equal", "BracketLeft", "BracketRight", "Backslash",
		"Backslash", "Semicolon", "Quote", "Backquote", "Comma", "Period", "Slash", "CapsLock",
		"F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12",
		"PrintScreen", "ScrollLock", "Pause", "Insert", "Home", "PageUp", "Delete", "End", "PageDown",
		"ArrowRight", "ArrowLeft", "ArrowDown", "ArrowUp", "NumLock",
		"NumpadDivide", "NumpadMultiply", "NumpadSubtract", "NumpadAdd", "NumpadEnter",
		"Numpad1", "Numpad2", "Numpad3", "Numpad4", "Numpad5", "Numpad6", "Numpad7", "Numpad8", "Numpad9", "Numpad0",
		"NumpadDecimal", "IntlBackslash", "ContextMenu"
	]

	private static let modifiers = ["ControlLeft", "ShiftLeft", "AltLeft", "MetaLeft", "ControlRight", "ShiftRight", "AltRight", "MetaRight"]

	private static func code(_ usage: Int) -> String {
		switch usage {
		case 4...29: return "Key" + String(UnicodeScalar(UInt8(65 + usage - 4)))
		case 30...38: return "Digit\(usage - 29)"
		case 39: return "Digit0"
		case 40..<(40 + codes.count): return codes[usage - 40]
		case 104...115: return "F\(usage - 91)"
		case 224...231: return modifiers[usage - 224]
		default: return "Unidentified"
		}
	}
	#endif
}

#if !os(tvOS)
extension UIResponder {
	@objc fileprivate func nscFindFirstResponder() {
		NSCKeyboard.report(self)
	}
}
#endif

/// Hides the status bar and the home indicator.
@objcMembers
@objc(NSCFullscreen)
public class NSCFullscreen: NSObject {
	public static var active = false {
		didSet {
			#if os(iOS)
			guard #available(iOS 13.0, *) else { return }
			for case let scene as UIWindowScene in UIApplication.shared.connectedScenes {
				for window in scene.windows {
					update(window.rootViewController)
				}
			}
			#endif
		}
	}

	#if os(iOS)
	private static var overridden = Set<ObjectIdentifier>()

	private static func update(_ controller: UIViewController?) {
		guard let controller = controller else { return }
		controller.children.forEach(update)
		update(controller.presentedViewController)
		override(type(of: controller))
		controller.setNeedsStatusBarAppearanceUpdate()
		controller.setNeedsUpdateOfHomeIndicatorAutoHidden()
	}

	/// UIKit only asks classes that override these themselves.
	private static func override(_ type: AnyClass) {
		if !overridden.insert(ObjectIdentifier(type)).inserted { return }
		for selector in [#selector(getter: UIViewController.prefersStatusBarHidden), #selector(getter: UIViewController.prefersHomeIndicatorAutoHidden)] {
			guard let method = class_getInstanceMethod(type, selector) else { continue }
			typealias Getter = @convention(c) (AnyObject, Selector) -> Bool
			let original = unsafeBitCast(method_getImplementation(method), to: Getter.self)
			let block: @convention(block) (AnyObject) -> Bool = { controller in active || original(controller, selector) }
			let implementation = imp_implementationWithBlock(block)
			if !class_addMethod(type, selector, implementation, method_getTypeEncoding(method)) {
				method_setImplementation(method, implementation)
			}
		}
	}
	#endif
}
