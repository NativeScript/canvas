package org.nativescript.canvas

import android.view.InputDevice
import android.view.KeyEvent
import org.json.JSONObject

object NSCKeyboard {
	interface Listener {
		fun onKey(event: String): Boolean
	}

	@JvmStatic
	var listener: Listener? = null

	private var lastEvent: KeyEvent? = null
	private var lastHandled = false

	private val codes: Map<Int, String> = HashMap<Int, String>().apply {
		for (i in 0..25) put(KeyEvent.KEYCODE_A + i, "Key${'A' + i}")
		for (i in 0..9) {
			put(KeyEvent.KEYCODE_0 + i, "Digit$i")
			put(KeyEvent.KEYCODE_NUMPAD_0 + i, "Numpad$i")
		}
		for (i in 0..11) put(KeyEvent.KEYCODE_F1 + i, "F${i + 1}")
		put(KeyEvent.KEYCODE_DPAD_UP, "ArrowUp")
		put(KeyEvent.KEYCODE_DPAD_DOWN, "ArrowDown")
		put(KeyEvent.KEYCODE_DPAD_LEFT, "ArrowLeft")
		put(KeyEvent.KEYCODE_DPAD_RIGHT, "ArrowRight")
		put(KeyEvent.KEYCODE_DPAD_CENTER, "Enter")
		put(KeyEvent.KEYCODE_ENTER, "Enter")
		put(KeyEvent.KEYCODE_NUMPAD_ENTER, "NumpadEnter")
		put(KeyEvent.KEYCODE_ESCAPE, "Escape")
		put(KeyEvent.KEYCODE_SPACE, "Space")
		put(KeyEvent.KEYCODE_TAB, "Tab")
		put(KeyEvent.KEYCODE_DEL, "Backspace")
		put(KeyEvent.KEYCODE_FORWARD_DEL, "Delete")
		put(KeyEvent.KEYCODE_INSERT, "Insert")
		put(KeyEvent.KEYCODE_MOVE_HOME, "Home")
		put(KeyEvent.KEYCODE_MOVE_END, "End")
		put(KeyEvent.KEYCODE_PAGE_UP, "PageUp")
		put(KeyEvent.KEYCODE_PAGE_DOWN, "PageDown")
		put(KeyEvent.KEYCODE_SHIFT_LEFT, "ShiftLeft")
		put(KeyEvent.KEYCODE_SHIFT_RIGHT, "ShiftRight")
		put(KeyEvent.KEYCODE_CTRL_LEFT, "ControlLeft")
		put(KeyEvent.KEYCODE_CTRL_RIGHT, "ControlRight")
		put(KeyEvent.KEYCODE_ALT_LEFT, "AltLeft")
		put(KeyEvent.KEYCODE_ALT_RIGHT, "AltRight")
		put(KeyEvent.KEYCODE_META_LEFT, "MetaLeft")
		put(KeyEvent.KEYCODE_META_RIGHT, "MetaRight")
		put(KeyEvent.KEYCODE_CAPS_LOCK, "CapsLock")
		put(KeyEvent.KEYCODE_NUM_LOCK, "NumLock")
		put(KeyEvent.KEYCODE_SCROLL_LOCK, "ScrollLock")
		put(KeyEvent.KEYCODE_BREAK, "Pause")
		put(KeyEvent.KEYCODE_SYSRQ, "PrintScreen")
		put(KeyEvent.KEYCODE_MENU, "ContextMenu")
		put(KeyEvent.KEYCODE_GRAVE, "Backquote")
		put(KeyEvent.KEYCODE_MINUS, "Minus")
		put(KeyEvent.KEYCODE_EQUALS, "Equal")
		put(KeyEvent.KEYCODE_LEFT_BRACKET, "BracketLeft")
		put(KeyEvent.KEYCODE_RIGHT_BRACKET, "BracketRight")
		put(KeyEvent.KEYCODE_BACKSLASH, "Backslash")
		put(KeyEvent.KEYCODE_SEMICOLON, "Semicolon")
		put(KeyEvent.KEYCODE_APOSTROPHE, "Quote")
		put(KeyEvent.KEYCODE_COMMA, "Comma")
		put(KeyEvent.KEYCODE_PERIOD, "Period")
		put(KeyEvent.KEYCODE_SLASH, "Slash")
		put(KeyEvent.KEYCODE_NUMPAD_ADD, "NumpadAdd")
		put(KeyEvent.KEYCODE_NUMPAD_SUBTRACT, "NumpadSubtract")
		put(KeyEvent.KEYCODE_NUMPAD_MULTIPLY, "NumpadMultiply")
		put(KeyEvent.KEYCODE_NUMPAD_DIVIDE, "NumpadDivide")
		put(KeyEvent.KEYCODE_NUMPAD_DOT, "NumpadDecimal")
		put(KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE, "MediaPlayPause")
	}

	private fun keyOf(event: KeyEvent, code: String): String {
		val shown = event.getUnicodeChar(event.metaState and KeyEvent.META_CTRL_MASK.inv() and KeyEvent.META_META_MASK.inv())
		if (shown and android.view.KeyCharacterMap.COMBINING_ACCENT != 0) return "Dead"
		if (shown >= 32) return String(Character.toChars(shown))
		return when {
			code == "NumpadEnter" -> "Enter"
			code.endsWith("Left") && !code.startsWith("Arrow") -> code.removeSuffix("Left")
			code.endsWith("Right") && !code.startsWith("Arrow") -> code.removeSuffix("Right")
			else -> code
		}
	}

	/** Every canvas in the window is offered the event; only the first offer reaches the page. */
	internal fun dispatch(event: KeyEvent): Boolean {
		val listener = listener ?: return false
		if (event === lastEvent) return lastHandled
		if (event.action != KeyEvent.ACTION_DOWN && event.action != KeyEvent.ACTION_UP) return false
		// A gamepad's buttons are the Gamepad API's.
		if (KeyEvent.isGamepadButton(event.keyCode)) return false
		val gamepad = InputDevice.SOURCE_GAMEPAD
		if (event.source and gamepad == gamepad && event.source and InputDevice.SOURCE_KEYBOARD != InputDevice.SOURCE_KEYBOARD) return false
		val code = codes[event.keyCode] ?: if (event.unicodeChar >= 32) "Unidentified" else return false

		val json = JSONObject()
		json.put("phase", if (event.action == KeyEvent.ACTION_DOWN) "down" else "up")
		json.put("key", keyOf(event, code))
		json.put("code", code)
		json.put("repeat", event.repeatCount > 0)
		json.put("shiftKey", event.isShiftPressed)
		json.put("ctrlKey", event.isCtrlPressed)
		json.put("altKey", event.isAltPressed)
		json.put("metaKey", event.isMetaPressed)
		lastEvent = event
		lastHandled = listener.onKey(json.toString())
		return lastHandled
	}
}
