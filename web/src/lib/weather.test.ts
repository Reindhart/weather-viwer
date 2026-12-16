// Run: node --test src/lib/weather.test.ts
import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
	cycloneClass,
	extremeAlerts,
	nearbyAlert,
	nowcast,
	rainAlert,
	sky,
	stormAlert,
	themeAt,
	windDir
} from './weather.ts';

test('nowcast finds next rain episode', () => {
	const t = [
		'2026-12-15T22:00',
		'2026-12-15T22:15',
		'2026-12-15T22:30',
		'2026-12-15T22:45',
		'2026-12-15T23:00'
	];
	assert.equal(nowcast(t, [0, 0, 0, 0, 0], t[0]), null);
	const r = nowcast(t, [0, 0, 0.5, 1, 0], '2026-12-15T22:10');
	assert.deepEqual(r, { inMinutes: 15, durationMinutes: 30, peakMmH: 4, intensity: 'moderada' });
});

test('rain alerts', () => {
	assert.equal(rainAlert(null), null);
	assert.match(
		rainAlert({ inMinutes: 0, durationMinutes: 30, peakMmH: 1, intensity: 'ligera' })!,
		/Está lloviendo/
	);
	assert.match(
		rainAlert({ inMinutes: 45, durationMinutes: 15, peakMmH: 1, intensity: 'ligera' })!,
		/en ~45 min/
	);
	assert.equal(
		rainAlert({ inMinutes: 90, durationMinutes: 15, peakMmH: 1, intensity: 'ligera' }),
		null
	);
	assert.equal(nearbyAlert([{ bearing: 0, mm: 0 }], 25), null);
	assert.equal(
		nearbyAlert(
			[
				{ bearing: 45, mm: 0.4 },
				{ bearing: 90, mm: 0 },
				{ bearing: 180, mm: 1 }
			],
			25
		),
		'Lluvia a 25 km al NE, S de tu ubicación.'
	);
});

test('night icons swap -day for -night', () => {
	assert.deepEqual(sky(0, false), { label: 'Despejado', icon: 'clear-night' });
	assert.equal(sky(61, false).icon, 'partly-cloudy-night-rain');
	assert.equal(sky(3, false).icon, 'cloudy');
});

test('themeAt switches at 07:00 and 18:30', () => {
	const at = (h: number, m: number) => themeAt(new Date(2026, 11, 16, h, m));
	assert.equal(at(6, 59), 'dark');
	assert.equal(at(7, 0), 'light');
	assert.equal(at(18, 29), 'light');
	assert.equal(at(18, 30), 'dark');
});

test('windDir wraps', () => {
	assert.equal(windDir(0), 'N');
	assert.equal(windDir(359), 'N');
	assert.equal(windDir(202), 'SSO');
});

test('extreme alerts: first hour, worst value, hail over storm', () => {
	const n = 4;
	const h = {
		time: ['2026-12-16T12:00', '2026-12-16T13:00', '2026-12-16T14:00', '2026-12-16T15:00'],
		temperature_2m: [5, 2, -1, -3],
		apparent_temperature: [38, 41, 43, 30],
		precipitation: [0, 20, 30, 0],
		weather_code: [95, 96, 3, 0],
		wind_gusts_10m: Array(n).fill(20),
		uv_index: Array(n).fill(2)
	};
	const a = extremeAlerts(h, 0);
	assert.deepEqual(
		a.map((x) => [x.title, x.at]),
		[
			['Tormenta con granizo', '2026-12-16T13:00'],
			['Lluvia intensa', '2026-12-16T13:00'],
			['Calor extremo', '2026-12-16T13:00'],
			['Helada', '2026-12-16T14:00']
		]
	);
	assert.match(a[1].detail, /30 mm/);
	assert.match(a[3].detail, /-3°C/);
	// Starting after the risky hours finds only what is left in range.
	assert.deepEqual(
		extremeAlerts(h, 3).map((x) => x.title),
		['Helada']
	);
});

test('cyclone class and storm text', () => {
	assert.equal(cycloneClass(50), 'Depresión tropical');
	assert.equal(cycloneClass(100), 'Tormenta tropical');
	assert.equal(cycloneClass(130), 'Huracán categoría 1');
	assert.equal(cycloneClass(260), 'Huracán categoría 5');
	assert.equal(
		stormAlert({ name: 'ERICK', alert: 'Orange', wind_kmh: 180, km: 420 }),
		'Huracán categoría 3 ERICK a 420 km de tu ubicación.'
	);
});
