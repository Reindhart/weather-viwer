// System notifications through the browser while the app is open (also in a background tab), plus the
// Web Push registration (syncPush) the backend uses to send them with every tab closed (push.rs).
import { api } from './api.ts';
import { HEALTH_IDS, type HealthId } from './weather.ts';

export type NotifySettings = {
	startEnd: boolean;
	umbrella: boolean;
	radius: boolean;
	km: 10 | 25 | 50;
	extreme: boolean;
	storms: boolean;
	health: Record<HealthId, boolean>;
};
const KEY = 'notify:settings';
const SENT = 'notify:sent';
const DEFAULTS: NotifySettings = {
	startEnd: false,
	umbrella: false,
	radius: false,
	km: 25,
	extreme: false,
	storms: false,
	health: Object.fromEntries(HEALTH_IDS.map((id) => [id, false])) as Record<HealthId, boolean>
};

export function loadSettings(): NotifySettings {
	try {
		const s = JSON.parse(localStorage.getItem(KEY) ?? '{}') as Partial<NotifySettings>;
		return { ...DEFAULTS, ...s, health: { ...DEFAULTS.health, ...s.health } };
	} catch {
		return DEFAULTS;
	}
}
export const saveSettings = (s: NotifySettings) => localStorage.setItem(KEY, JSON.stringify(s));

export async function ensurePermission(): Promise<boolean> {
	if (!('Notification' in window)) return false;
	if (Notification.permission === 'granted') return true;
	return (await Notification.requestPermission()) === 'granted';
}

// Shows each `key` (default: the text) at most once per `ttl` ms (max 24 h).
export function send(
	body: string,
	{
		force = false,
		key = body,
		ttl = 3_600_000
	}: { force?: boolean; key?: string; ttl?: number } = {}
) {
	if (!('Notification' in window) || Notification.permission !== 'granted') return;
	const now = Date.now();
	const sent = JSON.parse(localStorage.getItem(SENT) ?? '{}') as Record<string, number>;
	if (!force && now - (sent[key] ?? 0) < ttl) return;
	for (const k in sent) if (now - sent[k] > 86_400_000) delete sent[k];
	sent[key] = now;
	localStorage.setItem(SENT, JSON.stringify(sent));
	void show(body, key);
}

// Every switch as the backend names it (push::KINDS); "radius" goes with `km`.
export const pushKinds = (s: NotifySettings): string[] => [
	...(s.startEnd ? ['start_end'] : []),
	...(s.umbrella ? ['umbrella'] : []),
	...(s.radius ? ['radius'] : []),
	...(s.extreme ? ['extreme'] : []),
	...(s.storms ? ['storms'] : []),
	...HEALTH_IDS.filter((id) => s.health[id])
];

const JSON_HEADERS = { 'Content-Type': 'application/json' };

// Consent for real-time (Web Push) notifications, tied to the notice's version: a new notice asks again.
export const PRIVACY_VERSION = 1;
const CONSENT = 'push:consent';
export type Consent = { accepted: boolean; v: number; at: string };
export function loadConsent(): Consent | null {
	try {
		const c = JSON.parse(localStorage.getItem(CONSENT) ?? 'null') as Consent | null;
		return c?.v === PRIVACY_VERSION ? c : null;
	} catch {
		return null;
	}
}
export function saveConsent(accepted: boolean): Consent {
	const c = { accepted, v: PRIVACY_VERSION, at: new Date().toISOString() };
	localStorage.setItem(CONSENT, JSON.stringify(c));
	return c;
}

/** No consent: stop registering and drop the browser's push subscription, so nothing can arrive. The
 * backend row is kept as it was; it is no longer refreshed and the backend deletes it after 60 idle days. */
export async function stopPush() {
	clearTimeout(pushTimer);
	try {
		const reg = await navigator.serviceWorker?.getRegistration();
		await (await reg?.pushManager.getSubscription())?.unsubscribe();
	} catch (e) {
		console.warn('no se pudo cancelar la suscripción push', e);
	}
}

// Switch flips reach the backend after a pause, so flipping on and off quickly costs one request.
// A burst (6 flips in 30 s) stretches the pause to 8 s. On top of that, this browser never sends more than
// MAX_SENDS requests in 30 s, counted across tabs and reloads: the backend flags 6 in 30 s (push.rs BURST),
// so a person switching everything on, one by one, can't be flagged; only something skipping this page can.
let pushTimer: ReturnType<typeof setTimeout> | undefined;
let flips: number[] = [];
const SENDS = 'push:sends';
const MAX_SENDS = 3;
export function syncPushSoon(kinds: string[], lat: number, lon: number, km: number) {
	const now = Date.now();
	flips = [...flips.filter((t) => now - t < 30_000), now];
	clearTimeout(pushTimer);
	const send = () => {
		const at = Date.now();
		const sends = (JSON.parse(localStorage.getItem(SENDS) ?? '[]') as number[]).filter(
			(t) => at - t < 30_000
		);
		// Window full: wait until its oldest request leaves it (a newer flip still replaces this one).
		if (sends.length >= MAX_SENDS)
			return void (pushTimer = setTimeout(send, sends[0] + 30_000 - at));
		localStorage.setItem(SENDS, JSON.stringify([...sends, at]));
		void syncPush(kinds, lat, lon, km);
	};
	pushTimer = setTimeout(send, flips.length >= 6 ? 8_000 : 3_000);
}

/** Registers this browser for Web Push with `kinds` at a ~25 km cell, or forgets it when `kinds` is empty. */
async function syncPush(kinds: string[], lat: number, lon: number, km: number) {
	try {
		if (!('PushManager' in window) || Notification.permission !== 'granted') return;
		const reg = await navigator.serviceWorker?.getRegistration();
		if (!reg) return;
		let sub = await reg.pushManager.getSubscription();
		if (!kinds.length) {
			if (!sub) return;
			await fetch(api('/api/push/subscribe'), {
				method: 'DELETE',
				headers: JSON_HEADERS,
				body: JSON.stringify({ endpoint: sub.endpoint })
			});
			await sub.unsubscribe();
			return;
		}
		if (!sub) {
			const key = await fetch(api('/api/push/key'));
			if (!key.ok) return; // backend without push: the local alerts keep working
			sub = await reg.pushManager.subscribe({
				userVisibleOnly: true,
				applicationServerKey: await key.text()
			});
		}
		const res = await fetch(api('/api/push/subscribe'), {
			method: 'POST',
			headers: JSON_HEADERS,
			body: JSON.stringify({ ...sub.toJSON(), lat, lon, kinds, radius_km: km })
		});
		if (!res.ok) console.warn('suscripción push rechazada', res.status);
	} catch (e) {
		console.warn('suscripción push fallida', e);
	}
}

// Through the service worker when there is one: Chrome on Android only allows that way
// (`new Notification` throws there), and a click then brings the app's tab back.
async function show(body: string, tag: string) {
	const opts: NotificationOptions = { body, tag, icon: '/favicon.png', badge: '/favicon.png' };
	try {
		const reg = await navigator.serviceWorker?.getRegistration();
		if (reg?.active) return await reg.showNotification('Clima', opts);
		new Notification('Clima', opts);
	} catch (e) {
		console.warn('notificación no mostrada', e);
	}
}
