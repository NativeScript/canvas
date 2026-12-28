import { Connectivity, Device } from '@nativescript/core';
import { GPU } from '@nativescript/canvas';
import { gamepads } from './gamepad';

const gpu = new GPU();

function processorCount(): number {
	if (__APPLE__) {
		return NSProcessInfo.processInfo.activeProcessorCount;
	}
	if (__ANDROID__) {
		return java.lang.Runtime.getRuntime().availableProcessors();
	}
	return 4;
}

export class Navigator {
	appCodeName = 'Mozilla';
	appName = 'Netscape';
	product = 'NativeScript';
	userAgent = `Mozilla/5.0 (${this.platform === 'Android' ? 'Linux' : this.platform}; ${this.platform} ${Device.osVersion};) (KHTML, like Gecko) ${__APPLE__ ? 'Version/18.6' + Device.osVersion : ''} ${__ANDROID__ ? 'Chrome/100.3.22.0' : ''} Mobile Safari/537.36 NativeScript/` + `${global.__runtimeVersion ?? '8.0.0'}`.replaceAll('"', '');
	vendor = '';
	vendorSub = '';
	appVersion = `5.0 (${this.platform === 'Android' ? 'Linux' : this.platform}; ${this.platform} ${Device.osVersion};) (KHTML, like Gecko) ${__APPLE__ ? 'Version/18.6' : ''} ${__ANDROID__ ? 'Chrome/100.3.22.0' : ''}  Mobile Safari/537.36 NativeScript/` + `${global.__runtimeVersion ?? '8.0.0'}`.replaceAll('"', '');
	maxTouchPoints = 5;
	standalone = true;
	get language() {
		const language = Device.language.replace(/_/g, '-');
		return language.includes('-') || !Device.region ? language : `${language}-${Device.region}`;
	}
	get languages() {
		return Object.freeze([this.language]);
	}
	get onLine() {
		try {
			return Connectivity.getConnectionType() !== Connectivity.connectionType.none;
		} catch (e) {
			// Android without ACCESS_NETWORK_STATE.
			return true;
		}
	}
	get hardwareConcurrency() {
		return processorCount();
	}
	get gpu() {
		return gpu;
	}
	get platform() {
		if (__APPLE__) {
			if (Device.os === 'iPadOS') {
				return 'MacIntel';
			}
			return Device.deviceType === 'Tablet' ? 'iPad' : 'iPhone';
		}
		return Device.os;
	}
	getGamepads() {
		return gamepads()?.getGamepads() ?? [];
	}
}
