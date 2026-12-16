// Browser notifications while the app is open. Background push needs a service worker + Web Push (next step).

export type NotifySettings = {
	startEnd: boolean;
	radius: boolean;
	km: 10 | 25 | 50;
	extreme: boolean;
	storms: boolean;
};
const KEY = 'notify:settings';
const SENT = 'notify:sent';
const DEFAULTS: NotifySettings = {
	startEnd: false,
	radius: false,
	km: 25,
	extreme: false,
	storms: false
};

export function loadSettings(): NotifySettings {
	try {
		return { ...DEFAULTS, ...JSON.parse(localStorage.getItem(KEY) ?? '{}') };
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
	new Notification('Clima', { body, tag: body, icon: '/favicon.png' });
}
