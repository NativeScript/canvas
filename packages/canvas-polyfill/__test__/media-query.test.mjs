import { test } from 'node:test';
import assert from 'node:assert/strict';
import { load } from './fake-core.mjs';

const TRUE = '(min-width: 0px)';
const FALSE = '(max-width: 0px)';

test('features core does not know are answered, the rest is left to it', async () => {
	globalThis.UIAccessibilityIsReduceMotionEnabled = () => true;
	globalThis.devicePixelRatio = 2;
	const { rewriteQuery } = await load('mediaQuery');
	assert.equal(rewriteQuery('(orientation: portrait)'), '(orientation: portrait)');
	assert.equal(rewriteQuery('(pointer: coarse)'), TRUE);
	assert.equal(rewriteQuery('(hover: hover) and (min-width: 600px)'), `${FALSE} and (min-width: 600px)`);
	assert.equal(rewriteQuery('(prefers-reduced-motion: reduce)'), TRUE);
	assert.equal(rewriteQuery('(prefers-reduced-motion)'), TRUE);
	assert.equal(rewriteQuery('(prefers-reduced-motion: no-preference)'), FALSE);
	assert.equal(rewriteQuery('(resolution: 2dppx)'), TRUE);
	assert.equal(rewriteQuery('(min-resolution: 192dpi)'), TRUE);
	assert.equal(rewriteQuery('(-webkit-min-device-pixel-ratio: 1.5), (min-resolution: 3x)'), `${TRUE}, ${FALSE}`);
	delete globalThis.devicePixelRatio;
});

test('desktop has a mouse', async () => {
	const { rewriteQuery } = await load('mediaQuery', { __WINDOWS__: 'true' });
	assert.equal(rewriteQuery('(pointer: fine) and (hover)'), `${TRUE} and ${TRUE}`);
	assert.equal(rewriteQuery('(prefers-reduced-motion: reduce)'), FALSE);
});
