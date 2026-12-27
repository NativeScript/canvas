import '@nativescript/canvas-polyfill';

function initPhaser() {
	(global as any).PIXI = require('phaser-ce/build/custom/pixi');
	(global as any).p2 = (global as any).window.p2 = (global as any).p2 || require('phaser-ce/build/custom/p2');
	const p = require('phaser-ce/build/phaser');

	(global as any).Phaser = (global as any).window.Phaser = (global as any).Phaser || p;

	return (global as any).Phaser;
}

export default initPhaser();
