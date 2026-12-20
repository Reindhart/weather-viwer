// Run: node --test src/lib/weather.test.ts
import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
	backdrop,
	feelsNote,
	mascot,
	mascotLabel,
	pressureTrend,
	windName,
	cycloneClass,
	extremeAlerts,
	healthAlerts,
	nearbyAlert,
	nowcast,
	rainAlert,
	sky,
	stormAlert,
	themeAt,
	umbrellaAlert,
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

test('umbrella names the first likely hour of the next 12', () => {
	const time = [...Array(48).keys()].map(
		(i) => `2026-12-${16 + Math.floor(i / 24)}T${String(i % 24).padStart(2, '0')}:00`
	);
	const h = {
		time,
		precipitation_probability: Array(48).fill(10),
		precipitation: Array(48).fill(0)
	};
	assert.equal(umbrellaAlert(h, 10, '2026-12-16T10:15'), null);
	h.precipitation_probability[14] = 40; // likely enough? no
	h.precipitation[14] = 1;
	h.precipitation_probability[15] = 60; // just a trace
	h.precipitation[15] = 0.1;
	h.precipitation_probability[17] = 70;
	h.precipitation[17] = 0.6;
	assert.deepEqual(umbrellaAlert(h, 10, '2026-12-16T10:15'), {
		key: 'umbrella@2026-12-16',
		text: 'Lleva paraguas: es probable que llueva en tu zona hoy hacia las 17:00 (70 %).'
	});
	// Past the 12-hour window: not yet.
	assert.equal(umbrellaAlert(h, 0, '2026-12-16T00:00')?.key, undefined);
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

test('mascot dresses for the weather', () => {
	assert.equal(backdrop(0, true), 'clear-day');
	assert.equal(backdrop(1, false), 'clear-night');
	assert.equal(backdrop(3, true), 'cloudy');
	assert.equal(backdrop(48, true), 'fog');
	assert.equal(backdrop(81, true), 'rain');
	assert.equal(backdrop(86, true), 'snow');
	assert.equal(backdrop(96, false), 'storm');
	const sunny = mascot(0, true, 25, 40);
	assert.ok(sunny.sunglasses && !sunny.umbrella && !sunny.beanie && !sunny.mask && !sunny.sleepy);
	const rainyNight = mascot(63, false, 10, 181);
	assert.ok(rainyNight.umbrella && rainyNight.beanie && rainyNight.mask && !rainyNight.sleepy);
	assert.ok(mascot(3, false, 18, null).sleepy);
	assert.equal(mascotLabel(rainyNight), 'Pingüino con paraguas, gorro y cubrebocas');
	assert.equal(mascotLabel(mascot(3, false, 18)), 'Pingüino dormido');
});

test('gauge captions', () => {
	assert.equal(windName(270), 'Oeste');
	assert.equal(windName(350), 'Norte');
	assert.equal(windName(-45), 'Noroeste');
	assert.equal(feelsNote(17, 18), 'Igual que la real');
	assert.equal(feelsNote(30, 26), 'Se siente más cálido');
	assert.equal(pressureTrend(1012, 1014), 'Subiendo');
	assert.equal(pressureTrend(1012, 1012.5), 'Estable');
	assert.equal(pressureTrend(1012, null), null);
});

test('healthAlerts flags unhealthy hours and current air', () => {
	const n = 4;
	const h = {
		time: ['2026-07-01T10:00', '2026-07-01T11:00', '2026-07-01T12:00', '2026-07-01T13:00'],
		temperature_2m: Array(n).fill(25),
		apparent_temperature: Array(n).fill(25),
		precipitation: [0, 12, 3, 0],
		weather_code: Array(n).fill(0),
		wind_gusts_10m: Array(n).fill(10),
		uv_index: [5, 9, 10.4, 7],
		wind_speed_10m: [10, 10, 10, 55],
		visibility: [20000, 800, 420, 20000],
		dew_point_2m: [18, 18, 18, 18],
		relative_humidity_2m: [70, 70, 70, 70]
	};
	const a = healthAlerts(h, 0, 160);
	assert.deepEqual(
		a.map((x) => [x.kind, x.at]),
		[
			['uv', '2026-07-01T11:00'],
			['wind', '2026-07-01T13:00'],
			['visibility', '2026-07-01T11:00'],
			['rain', '2026-07-01T11:00'],
			['air', '2026-07-01T10:00']
		]
	);
	assert.match(a[0].detail, /Hasta 10\./);
	assert.match(a[2].detail, /menos de 400 m/);
	assert.match(a[4].detail, /^ICA 160, dañino\./);
	assert.deepEqual(
		healthAlerts(h, 0, 90)
			.map((x) => x.kind)
			.includes('air'),
		false
	);
});

test('units convert like the mobile app', async () => {
	const { t, windText, pressureText, DEFAULT_UNITS } = await import('./units.ts');
	const us = { temp: 'F', wind: 'Kn', pressure: 'InHg' } as const;
	assert.equal(t(DEFAULT_UNITS, 21.6), 22);
	assert.equal(t(us, 20), 68);
	assert.equal(windText(DEFAULT_UNITS, 12.04), '12\u00a0km/h');
	assert.equal(windText(us, 18.52), '10\u00a0nudos');
	assert.equal(pressureText(us, 1013.25), '29.92\u00a0inHg');
	assert.equal(pressureText({ ...us, pressure: 'MmHg' }, 1013.25), '760\u00a0mmHg');
});
