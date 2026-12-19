// System notifications through the browser while the app is open (also in a background tab).
// shortcut: nothing arrives with every tab closed; that needs Web Push (VAPID + a backend scheduler).
import { HEALTH_IDS, type HealthId } from './weather.ts';

export type NotifySettings = {
	startEnd: boolean;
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
