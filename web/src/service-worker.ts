/// <reference lib="webworker" />
// Only for notifications (notify.ts): no caching, the app always loads from the network.
// SvelteKit registers this file by itself.
const sw = self as unknown as ServiceWorkerGlobalScope;

sw.addEventListener('install', () => void sw.skipWaiting());
sw.addEventListener('activate', (e) => e.waitUntil(sw.clients.claim()));

// Web Push from the backend (push.rs): { body, tag }. The tag matches the one notify.ts uses with the site
// open, so the same alert from both paths replaces itself instead of showing twice.
sw.addEventListener('push', (e) => {
	let msg: { body?: string; tag?: string } = {};
	try {
		msg = (e.data?.json() ?? {}) as typeof msg;
	} catch {
		msg = { body: e.data?.text() };
	}
	if (!msg.body) return;
	e.waitUntil(
		sw.registration.showNotification('Clima', {
			body: msg.body,
			tag: msg.tag,
			icon: '/favicon.png',
			badge: '/favicon.png'
		})
	);
});

// Clicking a notification focuses the app's tab, or opens one.
sw.addEventListener('notificationclick', (e) => {
	e.notification.close();
	e.waitUntil(
		sw.clients.matchAll({ type: 'window', includeUncontrolled: true }).then((tabs) => {
			const tab = tabs.find((t) => new URL(t.url).origin === sw.location.origin);
			return tab ? tab.focus() : sw.clients.openWindow('/');
		})
	);
});
