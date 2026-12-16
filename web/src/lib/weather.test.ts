// Run: node --test src/lib/weather.test.ts
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { moon, nowcast, windDir } from './weather.ts';

test('nowcast finds next rain episode', () => {
	const t = ['2026-12-15T22:00', '2026-12-15T22:15', '2026-12-15T22:30', '2026-12-15T22:45', '2026-12-15T23:00'];
	assert.equal(nowcast(t, [0, 0, 0, 0, 0], t[0]), null);
	const r = nowcast(t, [0, 0, 0.5, 1, 0], '2026-12-15T22:10');
	assert.deepEqual(r, { inMinutes: 15, durationMinutes: 30, peakMmH: 4, intensity: 'moderada' });
});

test('moon phase on 2026-12-15 matches published calendar (±1 day)', () => {
	const m = moon(new Date(Date.UTC(2026, 11, 15, 12)));
	assert.ok(m.phase > 0.15 && m.phase < 0.25, `phase ${m.phase}`); // waxing, ~6 days old
	const fullDay = m.nextFull.getUTCDate();
	assert.ok(fullDay >= 23 && fullDay <= 25, `next full ${m.nextFull.toISOString()}`);
});

test('windDir wraps', () => {
	assert.equal(windDir(0), 'N');
	assert.equal(windDir(359), 'N');
	assert.equal(windDir(202), 'SSO');
});
