/// <reference lib="webworker" />
// Only for notifications (notify.ts): no caching, the app always loads from the network.
// SvelteKit registers this file by itself.
const sw = self as unknown as ServiceWorkerGlobalScope;

sw.addEventListener('install', () => void sw.skipWaiting());
sw.addEventListener('activate', (e) => e.waitUntil(sw.clients.claim()));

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
