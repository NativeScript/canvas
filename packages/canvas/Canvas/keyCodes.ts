const NAMED: Record<string, number> = {
	Backspace: 8,
	Tab: 9,
	Enter: 13,
	NumpadEnter: 13,
	ShiftLeft: 16,
	ShiftRight: 16,
	ControlLeft: 17,
	ControlRight: 17,
	AltLeft: 18,
	AltRight: 18,
	Pause: 19,
	CapsLock: 20,
	Escape: 27,
	Space: 32,
	PageUp: 33,
	PageDown: 34,
	End: 35,
	Home: 36,
	ArrowLeft: 37,
	ArrowUp: 38,
	ArrowRight: 39,
	ArrowDown: 40,
	PrintScreen: 44,
	Insert: 45,
	Delete: 46,
	MetaLeft: 91,
	MetaRight: 92,
	ContextMenu: 93,
	NumpadMultiply: 106,
	NumpadAdd: 107,
	NumpadSubtract: 109,
	NumpadDecimal: 110,
	NumpadDivide: 111,
	NumLock: 144,
	ScrollLock: 145,
	MediaPlayPause: 179,
	Semicolon: 186,
	Equal: 187,
	Comma: 188,
	Minus: 189,
	Period: 190,
	Slash: 191,
	Backquote: 192,
	BracketLeft: 219,
	Backslash: 220,
	BracketRight: 221,
	Quote: 222,
};

/** The deprecated KeyboardEvent.keyCode, for a US layout where the key itself does not say. */
export function keyCodeOf(key: string, code: string): number {
	if (/^[a-z0-9]$/i.test(key) && !code.startsWith('Numpad')) {
		return key.toUpperCase().charCodeAt(0);
	}
	const digit = /^(?:Digit|(Numpad))([0-9])$/.exec(code);
	if (digit) {
		return (digit[1] ? 96 : 48) + Number(digit[2]);
	}
	const letter = /^Key([A-Z])$/.exec(code);
	if (letter) {
		return letter[1].charCodeAt(0);
	}
	const fn = /^F([0-9]{1,2})$/.exec(code);
	if (fn) {
		return 111 + Number(fn[1]);
	}
	return NAMED[code] ?? NAMED[key] ?? 0;
}

/** KeyboardEvent.location: 1 left, 2 right, 3 numpad. */
export function keyLocationOf(code: string): number {
	if (code.startsWith('Numpad')) {
		return 3;
	}
	const side = /^(?:Shift|Control|Alt|Meta)(Left|Right)$/.exec(code);
	return side ? (side[1] === 'Left' ? 1 : 2) : 0;
}
