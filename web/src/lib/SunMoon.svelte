<script lang="ts">
	import { ChevronLeft, ChevronRight } from '@lucide/svelte';
	import WeatherIcon from './WeatherIcon.svelte';
	import { MOON_PHASES } from './weather';
	import { api } from './api';

	// Sun and moon data come from the backend (/api/astro, Solunatus) for the location's own timezone.
	let { lat, lon, timezone }: { lat: number; lon: number; timezone: string } = $props();

	type Astro = {
		date: string;
		sunrise: string | null;
		sunset: string | null;
		moonrise: string | null;
		moonset: string | null;
		now: { min: number | null; sun_altitude: number; moon_altitude: number };
		moon: { phase: string; illumination: number };
		next_full: string | null;
		next_new: string | null;
		curve: { min: number; sun: number; moon: number }[];
	};

	const fetchAstro = async (date?: string): Promise<Astro> => {
		const q = new URLSearchParams({
			lat: String(lat),
			lon: String(lon),
			tz: timezone,
			...(date && { date })
		});
		const res = await fetch(api(`/api/astro?${q}`));
		if (!res.ok) throw new Error(await res.text());
		return (await res.json()) as Astro;
	};
	const fail = (e: unknown) => {
		error = (e as Error).message;
	};

	let today = $state<Astro>();
	let error = $state('');
	$effect(() => {
		fetchAstro().then((a) => (today = a), fail);
	});

	// Moon-phase card can browse other days; it refetches only for days other than today.
	let offset = $state(0);
	let browsed = $state<Astro>();
	const shift = (date: string, days: number) => {
		const [y, m, d] = date.split('-').map(Number);
		return new Date(Date.UTC(y, m - 1, d + days)).toISOString().slice(0, 10);
	};
	$effect(() => {
		if (!today || offset === 0) return void (browsed = undefined);
		fetchAstro(shift(today.date, offset)).then((a) => (browsed = a), fail);
	});
	const phaseDay = $derived(browsed ?? today);
	const phase = $derived(
		phaseDay ? (MOON_PHASES[phaseDay.moon.phase] ?? ['—', 'not-available']) : null
	);

	// "2026-12-23" → "23 dic" (parsed as a plain date, no timezone shift).
	const fmtDay = (iso: string | null, year = false) => {
		if (!iso) return '—';
		const [y, m, d] = iso.split('-').map(Number);
		return new Date(y, m - 1, d).toLocaleDateString('es-MX', {
			day: 'numeric',
			month: 'short',
			...(year && { year: 'numeric' })
		});
	};

	// Chart: x = minute of the local day, y = altitude in degrees (horizon at y = 70, ±90° → 10..130).
	const x = (min: number) => 20 + (min / 1440) * 260;
	const y = (alt: number) => 70 - (alt / 90) * 60;
	const chart = $derived.by(() => {
		if (!today) return null;
		const sun = today.curve.map((p) => `${x(p.min)},${y(p.sun)}`).join(' ');
		const mon = today.curve.map((p) => `${x(p.min)},${y(p.moon)}`).join(' ');
		const n = today.now;
		// Marker: the sun by day, the moon by night.
		const byDay = n.sun_altitude > 0;
		const marker =
			n.min === null
				? null
				: {
						x: x(n.min),
						y: y(byDay ? n.sun_altitude : n.moon_altitude),
						icon: byDay ? 'clear-day' : (MOON_PHASES[today.moon.phase]?.[1] ?? 'moon-full')
					};
		return { sun, mon, marker };
	});
</script>

{#if error}
	<div class="card border-red-400/40 bg-red-500/20" role="alert">
		No se pudieron calcular el sol y la luna: {error}
	</div>
{:else if !today || !chart || !phase || !phaseDay}
	<div class="card animate-pulse text-fg/60">Calculando sol y luna…</div>
{:else}
	<div class="card">
		<h2 class="card-title">Amanecer y atardecer</h2>
		<div class="relative">
			<svg
				viewBox="0 0 300 150"
				class="w-full"
				role="img"
				aria-label="Recorrido del sol y la luna hoy"
			>
				<defs>
					<clipPath id="above"><rect x="0" y="0" width="300" height="70" /></clipPath>
					<clipPath id="below"><rect x="0" y="70" width="300" height="80" /></clipPath>
				</defs>
				<line x1="14" y1="70" x2="286" y2="70" stroke="currentColor" stroke-opacity=".35" />
				<polyline
					points={chart.mon}
					fill="none"
					stroke="#3b82f6"
					stroke-width="1.5"
					stroke-dasharray="3 3"
				/>
				<polyline
					points={chart.sun}
					fill="none"
					stroke="#facc15"
					stroke-width="2"
					clip-path="url(#above)"
				/>
				<polyline
					points={chart.sun}
					fill="none"
					stroke="#facc15"
					stroke-width="1.5"
					stroke-dasharray="3 3"
					clip-path="url(#below)"
				/>
				{#each Array.from({ length: 12 }, (_, i) => i * 2) as h (h)}
					<text x={x(h * 60)} y="145" text-anchor="middle" class="fill-fg/60 text-[8px]">
						{String(h).padStart(2, '0')}
					</text>
				{/each}
			</svg>
			{#if chart.marker}
				<!-- HTML overlay keeps the Meteocon animated (an SVG <image> would freeze it). -->
				<span
					class="absolute -translate-x-1/2 -translate-y-1/2"
					style:left="{(chart.marker.x / 300) * 100}%"
					style:top="{(chart.marker.y / 150) * 100}%"
				>
					<WeatherIcon name={chart.marker.icon} class="size-9" />
				</span>
			{/if}
		</div>
		<div class="mt-3 grid grid-cols-2 gap-y-3 text-sm">
			{#each [['sunrise', 'Amanecer', today.sunrise], ['sunset', 'Atardecer', today.sunset], ['moonrise', 'Salida de la luna', today.moonrise], ['moonset', 'Puesta de la luna', today.moonset]] as [icon, label, time] (icon)}
				<div class="flex items-center gap-2 odd:pr-4">
					<WeatherIcon name={icon!} class="size-8" />
					<span class="text-fg/60">{label}</span>
					<b class="ml-auto text-lg font-medium" title={time ? undefined : 'No ocurre este día'}>
						{time ?? '—'}
					</b>
				</div>
			{/each}
		</div>
		<p class="mt-3 text-xs text-fg/50">
			Altitud actual: sol {today.now.sun_altitude.toFixed(1)}° · luna {today.now.moon_altitude.toFixed(
				1
			)}°
		</p>
	</div>

	<div class="card text-center">
		<h2 class="card-title text-left">Fase de la luna</h2>
		<div class="flex items-center justify-between">
			<button
				class="rounded-full p-2 hover:bg-fg/10"
				onclick={() => offset--}
				aria-label="Día anterior"
			>
				<ChevronLeft size={28} />
			</button>
			<div>
				<WeatherIcon name={phase[1]} label={phase[0]} class="mx-auto size-28" />
				<p class="text-lg">{phase[0]}</p>
				<p class="text-sm text-fg/60">
					{fmtDay(phaseDay.date, true)} · Iluminación {(phaseDay.moon.illumination * 100).toFixed(
						0
					)}%
				</p>
				{#if offset !== 0}<button
						class="mt-1 text-xs text-sky-700 underline dark:text-sky-300"
						onclick={() => (offset = 0)}
					>
						Volver a hoy
					</button>{/if}
			</div>
			<button
				class="rounded-full p-2 hover:bg-fg/10"
				onclick={() => offset++}
				aria-label="Día siguiente"
			>
				<ChevronRight size={28} />
			</button>
		</div>
		<div class="mt-4 grid grid-cols-2 divide-x divide-fg/10 border-t border-fg/10 pt-4 text-sm">
			<div>
				<WeatherIcon name="moon-full" class="mx-auto size-10" />
				<p>Próxima luna llena</p>
				<p class="text-fg/60">{fmtDay(phaseDay.next_full)}</p>
			</div>
			<div>
				<WeatherIcon name="moon-new" class="mx-auto size-10" />
				<p>Próxima luna nueva</p>
				<p class="text-fg/60">{fmtDay(phaseDay.next_new)}</p>
			</div>
		</div>
	</div>
{/if}
