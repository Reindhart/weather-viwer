<script lang="ts">
	import { onMount } from 'svelte';
	import RadarMap from '#lib/RadarMap.svelte';
	import { aqiLevel, moon, nowcast, sky, uvLabel, windDir } from '#lib/weather.ts';

	type Tab = 'ahora' | 'horas' | 'dias' | 'sol' | 'radar';
	const TABS: [Tab, string][] = [
		['ahora', 'Ahora'],
		['horas', 'Por horas'],
		['dias', 'Por días'],
		['sol', 'Sol y luna'],
		['radar', 'Radar']
	];
	const DEFAULT = { lat: 20.7517, lon: -103.39, label: 'Guadalajara (predeterminada)' };

	let tab = $state<Tab>('ahora');
	let place = $state(DEFAULT);
	// shortcut: Open-Meteo JSON is untyped; add interfaces once the backend has its own DTOs.
	// eslint-disable-next-line @typescript-eslint/no-explicit-any
	let data = $state<any>();
	let error = $state('');

	async function load(p: typeof DEFAULT) {
		place = p;
		try {
			const res = await fetch(`/api/weather?lat=${p.lat}&lon=${p.lon}`);
			if (!res.ok) throw new Error(await res.text());
			data = await res.json();
		} catch (e) {
			error = `No se pudo cargar el clima: ${(e as Error).message}`;
		}
	}

	onMount(() => {
		// Show the default right away: getCurrentPosition can hang forever while the permission prompt is pending.
		load(DEFAULT);
		navigator.geolocation?.getCurrentPosition((pos) =>
			load({ lat: +pos.coords.latitude.toFixed(4), lon: +pos.coords.longitude.toFixed(4), label: 'Mi ubicación' })
		);
	});

	const f = $derived(data?.forecast);
	const cur = $derived(f?.current);
	const aq = $derived(data?.air_quality?.current);
	const now = $derived(cur ? sky(cur.weather_code, !!cur.is_day) : null);

	const hours = $derived.by(() => {
		if (!f) return [];
		const h = f.hourly;
		const start = Math.max(0, h.time.findIndex((t: string) => t.slice(0, 13) === cur.time.slice(0, 13)));
		return h.time.slice(start, start + 24).map((t: string, k: number) => {
			const i = start + k;
			return {
				time: k === 0 ? 'Ahora' : t.slice(11, 16),
				temp: Math.round(h.temperature_2m[i]),
				feels: Math.round(h.apparent_temperature[i]),
				prob: h.precipitation_probability[i],
				precip: h.precipitation[i],
				sky: sky(h.weather_code[i], !!h.is_day[i]),
				visibility: h.visibility[i] / 1000,
				pressure: Math.round(h.pressure_msl[i]),
				wind: `${windDir(h.wind_direction_10m[i])} ${Math.round(h.wind_speed_10m[i])} km/h`,
				gusts: Math.round(h.wind_gusts_10m[i]),
				uv: h.uv_index[i],
				dew: Math.round(h.dew_point_2m[i])
			};
		});
	});

	const days = $derived(
		f
			? f.daily.time.map((t: string, i: number) => {
					const d = f.daily;
					const date = new Date(`${t}T12:00`);
					return {
						name: i === 0 ? 'Hoy' : date.toLocaleDateString('es-MX', { weekday: 'short' }),
						date: date.toLocaleDateString('es-MX', { day: '2-digit', month: '2-digit' }),
						sky: sky(d.weather_code[i]),
						max: Math.round(d.temperature_2m_max[i]),
						min: Math.round(d.temperature_2m_min[i]),
						prob: d.precipitation_probability_max[i],
						precip: d.precipitation_sum[i],
						wind: `${windDir(d.wind_direction_10m_dominant[i])} ${Math.round(d.wind_speed_10m_max[i])} km/h`,
						gusts: Math.round(d.wind_gusts_10m_max[i]),
						uv: d.uv_index_max[i],
						sunrise: d.sunrise[i].slice(11, 16),
						sunset: d.sunset[i].slice(11, 16)
					};
				})
			: []
	);

	const rain = $derived(f ? nowcast(f.minutely_15.time, f.minutely_15.precipitation, cur.time) : null);
	const lunar = moon(new Date());

	// Sun position along today's arc: 0 = sunrise, 1 = sunset.
	const sun = $derived.by(() => {
		if (!f) return null;
		const mins = (s: string) => +s.slice(11, 13) * 60 + +s.slice(14, 16);
		const rise = mins(f.daily.sunrise[0]);
		const set = mins(f.daily.sunset[0]);
		const t = Math.min(1, Math.max(0, (mins(cur.time) - rise) / (set - rise)));
		const pt = (u: number) => [20 + 260 * u, 110 - 90 * Math.sin(Math.PI * u)];
		const path = Array.from({ length: 41 }, (_, k) => pt(k / 40).join(',')).join(' ');
		const daylight = f.daily.daylight_duration[0] / 3600;
		return { t, path, dot: pt(t), daylight: `${Math.floor(daylight)} h ${Math.round((daylight % 1) * 60)} min` };
	});

	const fmtDate = (d: Date) => d.toLocaleDateString('es-MX', { day: 'numeric', month: 'short' });
	const AQI_MAX = 300;
</script>

<svelte:head><title>{cur ? `${Math.round(cur.temperature_2m)}° · ${now?.label}` : 'Clima'}</title></svelte:head>

{#snippet stat(icon: string, label: string, value: string)}
	<div class="flex flex-col items-center gap-1 bg-slate-900/40 px-2 py-3 text-center">
		<span class="text-xl" aria-hidden="true">{icon}</span>
		<span class="text-xs text-white/60">{label}</span>
		<span class="text-sm font-medium">{value}</span>
	</div>
{/snippet}

<div
	class="min-h-dvh bg-linear-to-b text-white {cur && !cur.is_day
		? 'from-[#0b1d45] via-[#06122e] to-[#020617]'
		: 'from-sky-600 via-blue-800 to-slate-900'}"
>
	<header class="sticky top-0 z-20 border-b border-white/10 bg-slate-950/50 backdrop-blur-md">
		<div class="mx-auto flex max-w-7xl items-center justify-between gap-3 px-4 pt-3 pb-2">
			<div class="min-w-0">
				<p class="truncate font-medium">📍 {place.label}</p>
				<p class="text-xs text-white/50">{place.lat}, {place.lon}{f ? ` · ${f.timezone}` : ''}</p>
			</div>
			{#if cur}
				<p class="shrink-0 text-sm text-white/80">
					{now?.icon}
					{Math.round(cur.temperature_2m)}°C · {windDir(cur.wind_direction_10m)}
					{Math.round(cur.wind_speed_10m)} km/h
				</p>
			{/if}
		</div>
		<div class="mx-auto flex max-w-7xl gap-1 overflow-x-auto px-4 pb-2 [scrollbar-width:none]" role="tablist" aria-label="Secciones">
			{#each TABS as [id, label] (id)}
				<button
					role="tab"
					aria-selected={tab === id}
					onclick={() => (tab = id)}
					class="rounded-full px-4 py-1.5 text-sm whitespace-nowrap transition {tab === id
						? 'bg-white/25 font-medium'
						: 'text-white/70 hover:bg-white/10'} {id === 'radar' ? 'lg:hidden' : ''}">{label}</button
				>
			{/each}
		</div>
	</header>

	<main class="mx-auto max-w-7xl gap-6 p-4 lg:grid lg:grid-cols-[minmax(0,1fr)_minmax(0,1.15fr)]">
		<section class="space-y-4 {tab === 'radar' ? 'hidden lg:block' : ''}">
			{#if error}
				<div class="card border-red-400/40 bg-red-500/20" role="alert">{error}</div>
			{:else if !f}
				<div class="card animate-pulse text-white/60">Cargando pronóstico…</div>
			{:else if tab === 'ahora' || tab === 'radar'}
				<!-- Nowcasting: the project's key feature, so it goes first. -->
				<div
					class="card flex items-center gap-3 {rain ? 'border-amber-400/50 bg-amber-500/20' : ''}"
					role="status"
				>
					<span class="text-3xl" aria-hidden="true">{rain ? '🌧️' : '🌂'}</span>
					<div>
						{#if rain}
							<p class="font-semibold">
								{rain.inMinutes === 0 ? `Lluvia ${rain.intensity} ahora` : `Lluvia ${rain.intensity} en ~${rain.inMinutes} min`}
							</p>
							<p class="text-sm text-white/70">
								Duración estimada ~{rain.durationMinutes} min · máx. {rain.peakMmH.toFixed(1)} mm/h
							</p>
						{:else}
							<p class="font-semibold">Sin lluvia prevista en las próximas 3 horas</p>
							<p class="text-sm text-white/60">Alerta de precipitación cada 15 min</p>
						{/if}
					</div>
				</div>

				<div class="card">
					<div class="flex justify-between text-sm text-white/70">
						<span>Tiempo actual</span><span>{cur.time.slice(11, 16)}</span>
					</div>
					<div class="flex items-center justify-around py-4">
						<div class="text-center">
							<span class="text-7xl" aria-hidden="true">{now?.icon}</span>
							<p class="mt-2 text-lg">{now?.label}</p>
						</div>
						<div class="text-center">
							<p class="text-7xl font-light">{Math.round(cur.temperature_2m)}<span class="align-top text-3xl">°C</span></p>
							<p class="mt-2 text-lg">{days[0].max}° / {days[0].min}°</p>
						</div>
					</div>
					<p class="text-center text-sm text-white/70">Sensación térmica {cur.apparent_temperature.toFixed(1)}°</p>
				</div>

				<div class="card">
					<h2 class="card-title">24 horas</h2>
					<ul class="flex gap-4 overflow-x-auto pb-2">
						{#each hours as h (h.time)}
							<li class="flex min-w-12 flex-col items-center gap-1 text-sm">
								<span>{h.temp}°</span>
								<span class="text-2xl" title={h.sky.label}>{h.sky.icon}</span>
								<span class="text-xs text-sky-300">💧{h.prob}%</span>
								<span class="text-white/70">{h.time}</span>
							</li>
						{/each}
					</ul>
				</div>

				<div class="card">
					<h2 class="card-title">Detalles</h2>
					<div class="stats">
						{@render stat('☁️', 'Nubes', `${cur.cloud_cover}%`)}
						{@render stat('👁️', 'Visibilidad', `${(cur.visibility / 1000).toFixed(0)} km`)}
						{@render stat('💧', 'Humedad', `${cur.relative_humidity_2m}%`)}
						{@render stat('🧭', 'Presión', `${cur.pressure_msl.toFixed(1)} hPa`)}
						{@render stat('🌬️', 'Viento', `${windDir(cur.wind_direction_10m)} ${cur.wind_speed_10m} km/h`)}
						{@render stat('💨', 'Ráfagas', `${cur.wind_gusts_10m} km/h`)}
						{@render stat('🔆', 'Índice UV', `${cur.uv_index.toFixed(0)} ${uvLabel(cur.uv_index)}`)}
						{@render stat('🌡️', 'Punto de rocío', `${cur.dew_point_2m.toFixed(0)}°`)}
						{@render stat('🌧️', 'Precipitación', `${cur.precipitation} mm`)}
					</div>
				</div>

				{#if aq}
					{@const lvl = aqiLevel(aq.us_aqi)}
					<div class="card">
						<h2 class="card-title">Calidad del aire</h2>
						<div class="flex flex-wrap items-center justify-around gap-4">
							<svg viewBox="0 0 120 120" class="size-36" role="img" aria-label="ICA {aq.us_aqi}, {lvl.label}">
								<circle cx="60" cy="60" r="50" fill="none" stroke="rgb(255 255 255 / .15)" stroke-width="10" />
								<circle
									cx="60"
									cy="60"
									r="50"
									fill="none"
									stroke={lvl.color}
									stroke-width="10"
									stroke-linecap="round"
									pathLength="100"
									stroke-dasharray="{Math.min(aq.us_aqi / AQI_MAX, 1) * 100} 100"
									transform="rotate(-90 60 60)"
								/>
								<text x="60" y="58" text-anchor="middle" class="fill-white text-3xl">{aq.us_aqi}</text>
								<text x="60" y="78" text-anchor="middle" class="fill-white/60 text-[9px]">ICA (EE. UU.)</text>
							</svg>
							<div class="space-y-1 text-sm">
								<p class="font-semibold" style:color={lvl.color}>{lvl.label}</p>
								<p>PM2.5 <b>{aq.pm2_5}</b> µg/m³</p>
								<p>PM10 <b>{aq.pm10}</b> µg/m³</p>
								<p>Ozono <b>{aq.ozone}</b> µg/m³</p>
								<p>NO₂ <b>{aq.nitrogen_dioxide}</b> µg/m³</p>
							</div>
						</div>
					</div>
				{/if}

				<div class="card flex justify-between">
					<div><p class="text-sm text-white/60">Amanecer</p><p class="text-xl">🌅 {days[0].sunrise}</p></div>
					<div class="text-right"><p class="text-sm text-white/60">Atardecer</p><p class="text-xl">{days[0].sunset} 🌇</p></div>
				</div>
			{:else if tab === 'horas'}
				{#each hours as h (h.time)}
					<details class="card group">
						<summary class="flex items-center gap-3">
							<span class="w-12 text-sm">{h.time}</span>
							<span class="w-10 text-lg font-medium">{h.temp}°</span>
							<span class="text-xl" aria-hidden="true">{h.sky.icon}</span>
							<span class="flex-1 truncate text-sm">{h.sky.label}</span>
							<span class="text-sm text-sky-300">💧{h.prob}%</span>
							<span class="chevron text-white/60 transition" aria-hidden="true">⌄</span>
						</summary>
						<div class="stats mt-4">
							{@render stat('🌡️', 'Sensación', `${h.feels}°`)}
							{@render stat('👁️', 'Visibilidad', `${h.visibility.toFixed(0)} km`)}
							{@render stat('🧭', 'Presión', `${h.pressure} hPa`)}
							{@render stat('🌬️', 'Viento', h.wind)}
							{@render stat('💨', 'Ráfagas', `${h.gusts} km/h`)}
							{@render stat('🔆', 'Índice UV', `${h.uv.toFixed(0)} ${uvLabel(h.uv)}`)}
							{@render stat('💧', 'Punto de rocío', `${h.dew}°`)}
							{@render stat('🌧️', 'Precipitación', `${h.precip} mm`)}
						</div>
					</details>
				{/each}
			{:else if tab === 'dias'}
				{#each days as d, i (d.date)}
					<details class="card" open={i === 0}>
						<summary class="flex items-center gap-3">
							<span class="w-14 text-sm leading-tight capitalize">{d.name}<br /><span class="text-white/60">{d.date}</span></span>
							<span class="text-2xl" aria-hidden="true">{d.sky.icon}</span>
							<span class="flex-1 text-sm">{d.sky.label}</span>
							<span class="font-medium">{d.max}°/{d.min}°</span>
							<span class="text-sm text-sky-300">💧{d.prob}%</span>
							<span class="chevron text-white/60 transition" aria-hidden="true">⌄</span>
						</summary>
						<div class="stats mt-4">
							{@render stat('🌧️', 'Precipitación', `${d.precip} mm`)}
							{@render stat('🌬️', 'Viento máx.', d.wind)}
							{@render stat('💨', 'Ráfagas', `${d.gusts} km/h`)}
							{@render stat('🔆', 'UV máx.', `${d.uv.toFixed(0)} ${uvLabel(d.uv)}`)}
							{@render stat('🌅', 'Amanecer', d.sunrise)}
							{@render stat('🌇', 'Atardecer', d.sunset)}
						</div>
					</details>
				{/each}
			{:else if tab === 'sol' && sun}
				<div class="card">
					<h2 class="card-title">Amanecer y atardecer</h2>
					<svg viewBox="0 0 300 130" class="w-full" role="img" aria-label="Recorrido del sol hoy">
						<line x1="10" y1="110" x2="290" y2="110" stroke="rgb(255 255 255 / .3)" />
						<polyline points={sun.path} fill="none" stroke="#facc15" stroke-width="2" stroke-dasharray="4 4" />
						{#if sun.t > 0 && sun.t < 1}
							<circle cx={sun.dot[0]} cy={sun.dot[1]} r="8" fill="#facc15" />
						{/if}
					</svg>
					<div class="mt-2 grid grid-cols-3 text-center text-sm">
						<div><p class="text-white/60">Amanecer</p><p class="text-lg">{days[0].sunrise}</p></div>
						<div><p class="text-white/60">Luz de día</p><p class="text-lg">{sun.daylight}</p></div>
						<div><p class="text-white/60">Atardecer</p><p class="text-lg">{days[0].sunset}</p></div>
					</div>
				</div>
				<div class="card text-center">
					<h2 class="card-title text-left">Fase de la luna</h2>
					<p class="text-7xl" aria-hidden="true">{lunar.icon}</p>
					<p class="mt-2 text-lg">{lunar.name}</p>
					<p class="text-sm text-white/60">Iluminación {(lunar.illumination * 100).toFixed(0)}%</p>
					<div class="mt-4 grid grid-cols-2 border-t border-white/10 pt-4 text-sm">
						<div><p>🌕 Próxima luna llena</p><p class="text-white/70">{fmtDate(lunar.nextFull)}</p></div>
						<div><p>🌑 Próxima luna nueva</p><p class="text-white/70">{fmtDate(lunar.nextNew)}</p></div>
					</div>
				</div>
			{/if}
		</section>

		<aside
			class="h-[calc(100dvh-8rem)] lg:sticky lg:top-28 lg:block {tab === 'radar' ? 'block' : 'hidden'}"
			aria-label="Radar de precipitación"
		>
			{#key place}<RadarMap lat={place.lat} lon={place.lon} />{/key}
		</aside>
	</main>

	<footer class="px-4 pb-6 text-center text-xs text-white/50">
		Datos: <a class="underline" href="https://open-meteo.com/">Open-Meteo</a> (CC BY 4.0) · Radar:
		<a class="underline" href="https://www.rainviewer.com/">RainViewer</a> · Mapa: OpenFreeMap / © OpenStreetMap
	</footer>
</div>
