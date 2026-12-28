import { Screen, Utils } from '@nativescript/core';
import { desktop } from './windowSize';

const TRUE = '(min-width: 0px)';
const FALSE = '(max-width: 0px)';
const FEATURE = /\(\s*([a-z-]+)\s*(?::\s*([^)]+?)\s*)?\)/gi;
const RESOLUTION = /^(\d*\.?\d+)(dppx|x|dpi|dpcm)?$/i;

function reducedMotion(): boolean {
	try {
		if (__APPLE__) {
			return UIAccessibilityIsReduceMotionEnabled();
		}
		if (__ANDROID__) {
			const resolver = (Utils as any).android.getApplicationContext().getContentResolver();
			return android.provider.Settings.Global.getFloat(resolver, android.provider.Settings.Global.TRANSITION_ANIMATION_SCALE, 1) === 0;
		}
	} catch (e) {}
	return false;
}

function resolutionMatches(modifier: string | undefined, value: string | undefined): boolean {
	const ratio = (global as any).devicePixelRatio ?? Screen.mainScreen.scale;
	if (value === undefined) {
		return ratio > 0;
	}
	const parsed = RESOLUTION.exec(value);
	if (!parsed) {
		return false;
	}
	const unit = parsed[2]?.toLowerCase();
	const wanted = parseFloat(parsed[1]) / (unit === 'dpi' ? 96 : unit === 'dpcm' ? 96 / 2.54 : 1);
	if (modifier === 'min') {
		return ratio >= wanted;
	}
	if (modifier === 'max') {
		return ratio <= wanted;
	}
	return Math.abs(ratio - wanted) < 0.001;
}

/** Undefined for a feature core's matchMedia evaluates itself. */
function evaluate(feature: string, value?: string): boolean | undefined {
	const name = feature.toLowerCase();
	const keyword = value?.toLowerCase();
	switch (name) {
		case 'pointer':
		case 'any-pointer':
			return keyword === undefined || keyword === (desktop ? 'fine' : 'coarse');
		case 'hover':
		case 'any-hover':
			return keyword === undefined ? desktop : keyword === (desktop ? 'hover' : 'none');
		case 'prefers-reduced-motion':
			return reducedMotion() === (keyword !== 'no-preference');
	}
	const resolution = /^(?:-webkit-)?(?:(min|max)-)?(?:resolution|device-pixel-ratio)$/.exec(name);
	return resolution ? resolutionMatches(resolution[1], value) : undefined;
}

export function rewriteQuery(query: string): string {
	return query.replace(FEATURE, (text, feature, value) => {
		const matches = evaluate(feature, value);
		return matches === undefined ? text : matches ? TRUE : FALSE;
	});
}

const g = global as any;
if (typeof g.matchMedia === 'function' && !g.matchMedia.__canvasPolyfill) {
	const native = g.matchMedia;
	const matchMedia = (query: string) => native.call(g, rewriteQuery(String(query)));
	(matchMedia as any).__canvasPolyfill = true;
	g.matchMedia = matchMedia;
	if (g.window !== g) {
		g.window.matchMedia = matchMedia;
		g.window.MediaQueryList ??= g.MediaQueryList;
	}
}
