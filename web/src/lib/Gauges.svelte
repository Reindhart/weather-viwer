<script lang="ts">
	// Six gauge tiles (UV, humidity, feels-like, wind, sun, pressure), same scales as mobile's Gauges.kt.
	import type { Snippet } from 'svelte';
	import { feelsNote, pressureTrend, uvLabel, windName } from './weather.ts';
	import InfoButton from './InfoButton.svelte';
	import {
		PRESSURE_UNITS,
		deg,
		pressureText,
		pressureValue,
		windText,
		type Units
	} from './units.ts';
	import type { TopicId } from './glossary';

	type GaugeData = {
		uv: number;
		humidity: number;
		dew: number;
		feels: number;
		temp: number;
		windKmh: number;
		gustsKmh: number;
		windDeg: number;
		pressure: number;
		pressureIn3h: number | null;
		sunrise: string; // "HH:mm"
		sunset: string;
		nowMin: number;
	};
	let { g, u }: { g: GaugeData; u: Units } = $props();

	// 240° ring opening at the bottom, in a 120×72 box.
	const W = 120;
	const H = 72;
	const STROKE = 7;
	const R = Math.min((H - STROKE) / 1.5, W / 2 - STROKE);
	const C = { x: W / 2, y: STROKE / 2 + R };
	const START = 150;
	const SWEEP = 240;
	const clamp = (f: number) => Math.min(1, Math.max(0, f));
	const at = (f: number, r = R) => {
		const a = ((START + SWEEP * clamp(f)) * Math.PI) / 180;
		return { x: C.x + r * Math.cos(a), y: C.y + r * Math.sin(a) };
	};
	const arc = (from: number, to: number) => {
		const a = at(from);
		const b = at(to);
		return `M${a.x} ${a.y}A${R} ${R} 0 ${SWEEP * (to - from) > 180 ? 1 : 0} 1 ${b.x} ${b.y}`;
	};
	// Colored segments ending at the given fractions, with a hairline gap between them.
	const bands = (ends: [number, string][]) =>
		ends.map(([to, color], i) => {
			const from = i ? ends[i - 1][0] : 0;
			const gap = i < ends.length - 1 ? 1 / SWEEP : 0;
			return { d: arc(from, Math.max(from + 0.002, to - gap)), color };
		});

	const hm = (s: string) => +s.slice(0, 2) * 60 + +s.slice(3, 5);
	const rise = $derived(hm(g.sunrise));
	const set = $derived(hm(g.sunset));
	const daytime = $derived(g.nowMin >= rise && g.nowMin < set);
	const sunF = $derived(daytime ? (g.nowMin - rise) / (set - rise) : null);
	const trend = $derived(pressureTrend(g.pressure, g.pressureIn3h));
	const note = $derived(feelsNote(g.feels, g.temp));

	const UV_BANDS = bands([
		[3 / 12, '#4ade80'],
		[6 / 12, '#facc15'],
		[8 / 12, '#fb923c'],
		[11 / 12, '#f87171'],
		[1, '#c084fc']
	]);
	// -10 °C to 45 °C: cold blue below 10 °C, comfortable green, hot red above 30 °C.
	const FEELS_BANDS = bands([
		[20 / 55, '#60a5fa'],
		[40 / 55, '#4ade80'],
		[1, '#f87171']
	]);
	const TRACK = arc(0, 1);

	// Sun arc: half circle from sunrise (left) to sunset (right).
	const SR = Math.min(W / 2 - 10, H - 8);
	const SC = { x: W / 2, y: H - 4 };
	const sunAt = (f: number) => {
		const a = Math.PI + Math.PI * f;
		return { x: SC.x + SR * Math.cos(a), y: SC.y + SR * Math.sin(a) };
	};
</script>

{#snippet tile(
	title: string,
	value: string,
	caption: string,
	label: string,
	art: Snippet,
	topic: TopicId,
	reading: number | null
)}
	<figure class="card flex flex-col items-center gap-1 text-center" aria-label={label}>
		<figcaption class="flex w-full items-center justify-between gap-2 text-left text-sm text-fg/70">
			<span class="truncate">{title}</span>
			<InfoButton {topic} value={reading} />
		</figcaption>
		<svg viewBox="0 0 {W} {H}" class="mt-1 h-18 w-full overflow-visible" aria-hidden="true">
			{@render art()}
		</svg>
		<p class="text-2xl font-medium tabular-nums">{value}</p>
		<p class="truncate text-xs text-fg/60">{caption}</p>
	</figure>
{/snippet}

{#snippet marker(f: number, color: string)}
	{@const p = at(f)}
	<circle cx={p.x} cy={p.y} r={STROKE * 0.85} fill="#fff" />
	<circle cx={p.x} cy={p.y} r={STROKE * 0.55} fill={color} />
{/snippet}

{#snippet uvArt()}
	{#each UV_BANDS as b (b.d)}<path
			d={b.d}
			stroke={b.color}
			stroke-width={STROKE}
			fill="none"
		/>{/each}
	{@render marker(g.uv / 12, 'currentColor')}
{/snippet}

{#snippet humidityArt()}
	<path d={TRACK} class="stroke-fg/10" stroke-width={STROKE} fill="none" />
	{#if g.humidity > 0}
		<path d={arc(0, g.humidity / 100)} stroke="#38bdf8" stroke-width={STROKE} fill="none" />
	{/if}
{/snippet}

{#snippet feelsArt()}
	{@const tip = at((g.feels + 10) / 55, R - STROKE * 1.4)}
	{#each FEELS_BANDS as b (b.d)}<path
			d={b.d}
			stroke={b.color}
			stroke-width={STROKE}
			fill="none"
		/>{/each}
	<line
		x1={C.x}
		y1={C.y}
		x2={tip.x}
		y2={tip.y}
		stroke="currentColor"
		stroke-width="2.5"
		stroke-linecap="round"
	/>
	<circle cx={C.x} cy={C.y} r="4" fill="currentColor" />
{/snippet}

{#snippet windArt()}
	{@const r = H / 2 - 2}
	<g transform="translate({W / 2} {H / 2})">
		<circle {r} fill="none" class="stroke-fg/15" stroke-width="1.5" />
		{#each Array.from({ length: 24 }, (_, k) => k).filter((k) => k % 6) as k (k)}
			<line
				y1={-r + 3}
				y2={-r}
				transform="rotate({k * 15})"
				class="stroke-fg/40"
				stroke-width="1"
			/>
		{/each}
		{#each ['N', 'E', 'S', 'O'] as l, k (l)}
			{@const a = (k * Math.PI) / 2}
			<text
				x={r * Math.sin(a)}
				y={-r * Math.cos(a)}
				dy=".35em"
				text-anchor="middle"
				class="text-[10px] font-semibold {k ? 'fill-fg/60' : 'fill-fg'}"
			>
				{l}
			</text>
		{/each}
		<!-- Open-Meteo gives where the wind comes from; the arrow points where it blows. -->
		<g transform="rotate({g.windDeg + 180})" class="text-amber-500 dark:text-amber-400">
			<line
				y1={(r - 9) * 0.7}
				y2={-(r - 9) + 8}
				stroke="currentColor"
				stroke-width="2.5"
				stroke-linecap="round"
			/>
			<path d="M0 {-(r - 9)}l-5 10h10z" fill="currentColor" />
		</g>
	</g>
{/snippet}

{#snippet sunArt()}
	<line
		x1={SC.x - SR - 8}
		y1={SC.y}
		x2={SC.x + SR + 8}
		y2={SC.y}
		class="stroke-fg/25"
		stroke-width="1"
	/>
	<path
		d="M{SC.x - SR} {SC.y}A{SR} {SR} 0 0 1 {SC.x + SR} {SC.y}"
		fill="none"
		class="stroke-fg/30"
		stroke-width="2"
		stroke-dasharray="5 4"
	/>
	{#if sunF != null}
		{@const s = sunAt(sunF)}
		<path
			d="M{SC.x - SR} {SC.y}A{SR} {SR} 0 0 1 {s.x} {s.y}"
			fill="none"
			stroke="#fbbf24"
			stroke-width="2.5"
			stroke-linecap="round"
		/>
		<circle cx={s.x} cy={s.y} r="9" fill="#fbbf24" fill-opacity=".3" />
		<circle cx={s.x} cy={s.y} r="6" fill="#fbbf24" />
	{/if}
{/snippet}

{#snippet pressureArt()}
	<path d={TRACK} class="stroke-fg/10" stroke-width={STROKE} fill="none" />
	{@render marker((g.pressure - 970) / 80, '#818cf8')}
{/snippet}

<div class="grid grid-cols-2 gap-4 sm:grid-cols-3">
	{@render tile(
		'Índice UV',
		g.uv.toFixed(0),
		uvLabel(g.uv),
		`Índice UV ${g.uv.toFixed(0)}, ${uvLabel(g.uv)}`,
		uvArt,
		'uv',
		g.uv
	)}
	{@render tile(
		'Humedad',
		`${g.humidity} %`,
		`Punto de rocío ${deg(u, g.dew)}`,
		`Humedad ${g.humidity} por ciento`,
		humidityArt,
		'humidity',
		g.humidity
	)}
	{@render tile(
		'Sensación real',
		deg(u, g.feels),
		note,
		`Sensación térmica ${deg(u, g.feels)}, ${note}`,
		feelsArt,
		'feels',
		g.feels
	)}
	{@render tile(
		windName(g.windDeg),
		windText(u, g.windKmh),
		`Rachas ${windText(u, g.gustsKmh)}`,
		`Viento del ${windName(g.windDeg)}, ${windText(u, g.windKmh)}`,
		windArt,
		'wind',
		g.windKmh
	)}
	{@render tile(
		daytime ? 'Atardecer' : 'Amanecer',
		daytime ? g.sunset : g.sunrise,
		`${g.sunrise} – ${g.sunset}`,
		`${daytime ? 'Atardecer' : 'Amanecer'} a las ${daytime ? g.sunset : g.sunrise}`,
		sunArt,
		'sun',
		null
	)}
	{@render tile(
		'Presión',
		pressureValue(u, g.pressure),
		trend ? `${trend} · ${PRESSURE_UNITS[u.pressure]}` : PRESSURE_UNITS[u.pressure],
		`Presión ${pressureText(u, g.pressure)}${trend ? `, ${trend.toLowerCase()}` : ''}`,
		pressureArt,
		'pressure',
		g.pressure
	)}
</div>
