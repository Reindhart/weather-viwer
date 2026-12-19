// Run: node --test src/lib/glossary.test.ts
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { GLOSSARY, bandIndex } from './glossary.ts';

test('bandIndex uses the gauge thresholds', () => {
	// Same cut points as uvLabel: <3 Bajo, <6 Moderado, <8 Alto, <11 Muy alto, else Extremo.
	assert.deepEqual(
		[0, 2.9, 3, 7.9, 10.9, 11, 15].map((v) => bandIndex(GLOSSARY.uv, v)),
		[0, 0, 1, 2, 3, 4, 4]
	);
	assert.equal(bandIndex(GLOSSARY.uv, null), -1);
	assert.equal(bandIndex(GLOSSARY.sun, 5), -1);
	assert.equal(bandIndex(GLOSSARY.dew, 12), 1);
});
