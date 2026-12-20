<script lang="ts">
	import { onMount } from 'svelte';
	import * as maplibregl from 'maplibre-gl';
	import 'maplibre-gl/dist/maplibre-gl.css';
	// MapLibre 6 builds its worker URL at runtime next to its own file, which the bundle never ships
	// (404 in production: vector tiles, i.e. streets and labels, stop rendering). `?url` makes Vite emit it.
	import workerUrl from 'maplibre-gl/dist/maplibre-gl-worker.mjs?url';
	maplibregl.setWorkerUrl(workerUrl);
	import { LocateFixed, Minus, Pause, Play, Plus } from '@lucide/svelte';
	import { fade } from 'svelte/transition';
	import MapLegend from './MapLegend.svelte';
	import { RAIN_LEVELS } from './legend';
	import { API_BASE, api } from './api';

	let { lat, lon, theme }: { lat: number; lon: number; theme: 'light' | 'dark' } = $props();

	// /api/rain-grid: model precipitation (mm per 15 min) on an n×n grid around the user, `mm[slot][point]`,
	// points row by row from the south-west centre (lat0, lon0).
	type Grid = {
		n: number;
		lat0: number;
		lon0: number;
		dlat: number;
		dlon: number;
		times: number[];
		mm: number[][];
	};
	// Cells as squares carrying their rain rate (mm/h) per slot as m0, m1…
	function gridCells(g: Grid) {
		return {
			type: 'FeatureCollection' as const,
			features: [...Array(g.n * g.n).keys()].map((i) => {
				const la = g.lat0 + Math.floor(i / g.n) * g.dlat;
				const lo = g.lon0 + (i % g.n) * g.dlon;
				const [s, n, w, e] = [la - g.dlat / 2, la + g.dlat / 2, lo - g.dlon / 2, lo + g.dlon / 2];
				return {
					type: 'Feature' as const,
					properties: Object.fromEntries(g.mm.map((row, t) => [`m${t}`, row[i] * 4])),
					geometry: {
						type: 'Polygon' as const,
						coordinates: [
							[
								[w, s],
								[e, s],
								[e, n],
								[w, n],
								[w, s]
							]
						]
					}
				};
			})
		};
	}
	// Same bands as the radar legend: 0.1, 0.5, 2.5, 10, 50, 100, 205 mm/h.
	const RAIN_STOPS = [0.5, 2.5, 10, 50, 100, 205];

	const STYLES = {
		light: 'https://tiles.openfreemap.org/styles/liberty',
		dark: 'https://tiles.openfreemap.org/styles/fiord'
	};
	// Each layer comes from the free source that does it best:
	// rain = RainViewer (real radar, animated), clouds = NASA GIBS GOES-East (real satellite),
	// the rest = OpenWeather Maps 1.0 (model data, proxied by the backend to hide the key).
	const OVERLAYS = [
		{ id: 'radar', label: 'Lluvia', source: 'RainViewer' },
		{ id: 'satellite', label: 'Nubes (satélite)', source: 'NASA GOES' },
		{ id: 'clouds_new', label: 'Nubes (modelo)', source: 'OpenWeather' },
		{ id: 'temp_new', label: 'Temperatura', source: 'OpenWeather' },
		{ id: 'wind_new', label: 'Viento', source: 'OpenWeather' },
		{ id: 'pressure_new', label: 'Presión', source: 'OpenWeather' }
	] as const;
	type OverlayId = (typeof OVERLAYS)[number]['id'];
	const OWM = ['clouds_new', 'temp_new', 'wind_new', 'pressure_new'] as const;
	const REFRESH_MS = 5 * 60_000;

	let container: HTMLDivElement;
	let map = $state<maplibregl.Map>();
	let marker: maplibregl.Marker | undefined;
	let styleReady = $state(0); // bumps on every (re)loaded style so effects re-apply
	let frames = $state<{ time: number; path: string }[]>([]);
	let host = '';
	let current = $state(0);
	let grid = $state<Grid | null>(null);
	let playing = $state(false);
	let speed = $state<1 | 2>(1);
	let range = $state<1 | 2>(2); // hours of history
	let now = $state(Date.now());
	let owmDown = $state(false);
	let active = $state<Record<OverlayId, boolean>>({
		radar: true,
		satellite: true,
		clouds_new: false,
		temp_new: false,
		wind_new: false,
		pressure_new: false
	});

	// One timeline: radar frames (past, 10 min apart) up to `last`, then the model's 15-min slots after the
	// newest radar frame, up to `end`.
	const last = $derived(frames.length - 1);
	const future = $derived(
		grid
			? grid.times
					.map((time, slot) => ({ time, slot }))
					.filter((f) => f.time > (frames.at(-1)?.time ?? 0))
			: []
	);
	const end = $derived(last + future.length);
	// 10-minute frames: 1 h = 7 frames (incl. now), 2 h = all 13.
	const first = $derived(Math.max(0, frames.length - (range === 1 ? 7 : 13)));
	const slot = $derived(current > last ? future[current - last - 1]?.slot : undefined);
	const mode = $derived(
		current > last ? 'forecast' : current === last && !playing ? 'live' : 'history'
	);
	const fmt = (ms: number) =>
		new Date(ms).toLocaleTimeString('es-MX', { hour: '2-digit', minute: '2-digit' });

	function addOverlays(m: maplibregl.Map) {
		// Bottom to top: satellite, model layers, radar.
		m.addSource('satellite', {
			type: 'raster',
			tiles: [
				'https://gibs.earthdata.nasa.gov/wmts/epsg3857/best/GOES-East_ABI_GeoColor/default/default/GoogleMapsCompatible_Level7/{z}/{y}/{x}.png'
			],
			tileSize: 256,
			maxzoom: 7,
			attribution: 'NASA GIBS / NOAA GOES'
		});
		m.addLayer({
			id: 'satellite',
			type: 'raster',
			source: 'satellite',
			paint: { 'raster-opacity': 0.55 }
		});
		for (const id of OWM) {
			m.addSource(id, {
				type: 'raster',
				// MapLibre needs an absolute URL: the backend's in production, this origin (Vite proxy) in dev.
				tiles: [`${API_BASE || location.origin}/api/tiles/${id}/{z}/{x}/{y}.png`],
				tileSize: 256,
				maxzoom: 12,
				attribution: 'OpenWeather'
			});
			m.addLayer({ id, type: 'raster', source: id, paint: { 'raster-opacity': 0.7 } });
		}
		// The model's prediction, under the radar: shown only on future slots of the timeline.
		m.addSource('rain-grid', {
			type: 'geojson',
			data: grid ? gridCells(grid) : { type: 'FeatureCollection', features: [] }
		});
		m.addLayer({
			id: 'rain-grid',
			type: 'fill',
			source: 'rain-grid',
			layout: { visibility: 'none' },
			paint: { 'fill-antialias': false, 'fill-opacity': 0 }
		});
		addRadar(m);
	}

	function addRadar(m: maplibregl.Map) {
		for (const f of frames) {
			const id = `radar-${f.time}`;
			if (m.getSource(id)) continue;
			// RainViewer free tier: color scheme 2 only, max zoom 7 (MapLibre overzooms above that).
			m.addSource(id, {
				type: 'raster',
				tiles: [`${host}${f.path}/256/{z}/{x}/{y}/2/1_1.png`],
				tileSize: 256,
				maxzoom: 7,
				attribution: 'RainViewer'
			});
			m.addLayer({
				id,
				type: 'raster',
				source: id,
				paint: { 'raster-opacity': 0, 'raster-fade-duration': 0 }
			});
		}
		styleReady++;
	}

	async function loadFrames(m: maplibregl.Map, styleLoaded: () => boolean) {
		const data = (await (
			await fetch('https://api.rainviewer.com/public/weather-maps.json')
		).json()) as {
			host: string;
			radar: { past: { time: number; path: string }[] };
		};
		const fresh = data.radar.past; // free tier: past ~2 h only, nowcast comes back empty
		if (fresh.at(-1)?.time === frames.at(-1)?.time) return;
		// Drop frames that fell out of the 2 h window.
		for (const f of frames) {
			const id = `radar-${f.time}`;
			if (!fresh.some((n) => n.time === f.time) && m.getLayer(id)) {
				m.removeLayer(id);
				m.removeSource(id);
			}
		}
		host = data.host;
		// Live stays on the newest frame and a forecast view keeps its distance from it; history stays put.
		const ahead = mode === 'history' ? null : frames.length ? Math.max(0, current - last) : 0;
		frames = fresh;
		if (ahead !== null) current = fresh.length - 1 + ahead;
		if (styleLoaded()) addRadar(m);
	}

	onMount(() => {
		appliedTheme = theme;
		const m = new maplibregl.Map({
			container,
			style: STYLES[theme],
			center: [lon, lat],
			zoom: HOME_ZOOM,
			// Below ~2 the world is shorter than the map and MapLibre moves the center, so zooming back in lands elsewhere.
			minZoom: 2,
			attributionControl: { compact: true }
		});
		marker = new maplibregl.Marker({ color: '#f59e0b' }).setLngLat([lon, lat]).addTo(m);
		// Compact attribution opens expanded by default and covers the legend on phones; start collapsed.
		m.once('load', () =>
			container
				.querySelector('.maplibregl-ctrl-attrib')
				?.classList.remove('maplibregl-compact-show')
		);
		// The container can be display:none (mobile tab), so resize when it becomes visible.
		const ro = new ResizeObserver(() => m.resize());
		ro.observe(container);

		// Fires on the first style and on every setStyle (theme change), which drops custom layers.
		let styleLoaded = false;
		m.on('style.load', () => {
			styleLoaded = true;
			addOverlays(m);
		});
		void loadFrames(m, () => styleLoaded);
		void loadGrid();
		// One probe tells whether the OpenWeather key works, instead of a wall of tile errors.
		fetch(api('/api/tiles/clouds_new/0/0/0.png')).then(
			(r) => (owmDown = !r.ok),
			() => (owmDown = true)
		);

		m.on('rotate', () => (bearing = m.getBearing()));
		m.on('zoom', () => {
			const z = m.getZoom();
			atMinZoom = z <= m.getMinZoom() + 0.01;
			atMaxZoom = z >= m.getMaxZoom() - 0.01;
		});

		const refresh = setInterval(() => {
			void loadFrames(m, () => styleLoaded);
			void loadGrid();
		}, REFRESH_MS);
		const clock = setInterval(() => (now = Date.now()), 30_000);
		map = m;
		return () => {
			clearInterval(refresh);
			clearInterval(clock);
			clearTimeout(compassTimer);
			ro.disconnect();
			m.remove();
		};
	});

	// Optional: without the grid the timeline simply ends at the newest radar frame.
	async function loadGrid() {
		try {
			const r = await fetch(api(`/api/rain-grid?lat=${lat}&lon=${lon}`));
			grid = r.ok ? ((await r.json()) as Grid) : null;
		} catch {
			grid = null;
		}
	}

	// Playback loop: past radar, then the prediction, then back to the start.
	$effect(() => {
		if (!playing) return;
		const t = setInterval(() => (current = current >= end ? first : current + 1), 700 / speed);
		return () => clearInterval(t);
	});

	$effect(() => {
		void styleReady;
		const src = map?.getSource<maplibregl.GeoJSONSource>('rain-grid');
		if (grid) void src?.setData(gridCells(grid));
	});

	let appliedTheme: string | undefined;
	$effect(() => {
		if (map && theme !== appliedTheme) {
			appliedTheme = theme;
			map.setStyle(STYLES[theme]);
		}
	});

	$effect(() => {
		void styleReady;
		if (!map) return;
		for (const id of ['satellite', ...OWM] as const) {
			if (map.getLayer(id))
				map.setLayoutProperty(
					id,
					'visibility',
					active[id] && !(owmDown && id !== 'satellite') ? 'visible' : 'none'
				);
		}
		frames.forEach((f, j) => {
			const id = `radar-${f.time}`;
			if (map!.getLayer(id))
				map!.setPaintProperty(id, 'raster-opacity', active.radar && j === current ? 0.8 : 0);
		});
		if (map.getLayer('rain-grid')) {
			const on = active.radar && slot !== undefined;
			map.setLayoutProperty('rain-grid', 'visibility', on ? 'visible' : 'none');
			if (on) {
				const rate: maplibregl.ExpressionSpecification = ['get', `m${slot}`];
				const color: maplibregl.ExpressionSpecification = [
					'step',
					rate,
					RAIN_LEVELS[0].color,
					...RAIN_STOPS.flatMap((s, k) => [s, RAIN_LEVELS[k + 1].color])
				];
				map.setPaintProperty('rain-grid', 'fill-color', color);
				map.setPaintProperty('rain-grid', 'fill-opacity', ['case', ['>=', rate, 0.1], 0.55, 0]);
			}
		}
	});

	// Zoom the map opens at and recenter flies back to: close enough to see streets (radar tiles overzoom past 7).
	// Same value in every port.
	const HOME_ZOOM = 9;
	function recenter() {
		marker?.setLngLat([lon, lat]);
		map?.flyTo({ center: [lon, lat], zoom: HOME_ZOOM, essential: true });
	}

	// The compass only shows while the map is turned. After a click it stays 1.5 s, so the turn back to north
	// has visible feedback, then fades out.
	let bearing = $state(0);
	let holdCompass = $state(false);
	let compassTimer: ReturnType<typeof setTimeout> | undefined;
	let atMinZoom = $state(false);
	let atMaxZoom = $state(false);
	const still =
		typeof matchMedia !== 'undefined' && matchMedia('(prefers-reduced-motion: reduce)').matches;
	function resetNorth() {
		map?.resetNorthPitch({ duration: still ? 0 : 500 });
		holdCompass = true;
		clearTimeout(compassTimer);
		compassTimer = setTimeout(() => (holdCompass = false), 1500);
	}

	function goLive() {
		playing = false;
		current = last;
	}
	// Plays the whole timeline from where it is (from the start once at the end); never switches views.
	function togglePlay() {
		playing = !playing;
		if (playing && current >= end) current = first;
	}
	function togglePrediction() {
		playing = false;
		current = mode === 'forecast' ? last : last + 1;
	}

	const owmActive = $derived(OWM.filter((id) => active[id] && !owmDown));
	const at = $derived(current > last ? future[current - last - 1]?.time : frames[current]?.time);
	const label = $derived(at ? fmt(at * 1000) : '—');
	// Where "now" (the newest radar frame) sits on the slider, and how far the prediction reaches.
	const nowPct = $derived(end > first ? ((last - first) / (end - first)) * 100 : 100);
	const dryAhead = $derived(future.every((f) => grid!.mm[f.slot].every((mm) => mm * 4 < 0.1)));
	const aheadMin = $derived(
		future.length ? Math.round((future.at(-1)!.time * 1000 - now) / 60_000) : 0
	);
	const chip = 'rounded-full px-2.5 py-1 text-xs transition';
	const on = 'bg-amber-400 font-medium text-slate-900';
	const off = 'bg-fg/10 hover:bg-fg/20';
	const control =
		'grid place-items-center bg-surface/85 text-fg shadow backdrop-blur transition hover:bg-surface focus-visible:outline-2 focus-visible:outline-sky-500';
	const zoomButton =
		'grid size-10 place-items-center transition hover:bg-fg/10 focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-sky-500 disabled:cursor-not-allowed disabled:opacity-35 disabled:hover:bg-transparent';
</script>

<div class="flex h-full min-h-96 flex-col overflow-hidden rounded-2xl border border-fg/10">
	<div class="relative min-h-0 flex-1">
		<div bind:this={container} class="h-full w-full"></div>

		<div
			class="absolute top-2 right-2 left-2 flex flex-wrap gap-1.5"
			role="group"
			aria-label="Capas del mapa"
		>
			{#each OVERLAYS as o (o.id)}
				{@const disabled = owmDown && o.source === 'OpenWeather'}
				<button
					aria-pressed={active[o.id]}
					{disabled}
					title="{o.source}{disabled ? ' — no disponible (revisa OPENWEATHER_API_KEY)' : ''}"
					onclick={() => (active[o.id] = !active[o.id])}
					class="rounded-full px-3 py-1 text-xs shadow backdrop-blur transition disabled:cursor-not-allowed disabled:opacity-40 {active[
						o.id
					]
						? on
						: 'bg-surface/85 text-fg hover:bg-surface'}"
				>
					{o.label}
				</button>
			{/each}
		</div>

		<!-- Bottom-anchored, so the compass fading in on top never moves the buttons under it. -->
		<div class="absolute right-2 bottom-10 flex flex-col items-center gap-2">
			{#if Math.abs(bearing) > 0.5 || holdCompass}
				<button
					type="button"
					class="{control} size-10 rounded-full"
					transition:fade={{ duration: still ? 0 : 250 }}
					onclick={resetNorth}
					aria-label="Orientar el mapa al norte"
					title="Orientar al norte"
				>
					<svg
						viewBox="0 0 24 24"
						class="size-6"
						style:transform="rotate({-bearing}deg)"
						aria-hidden="true"
					>
						<path d="M12 2.5 15.2 12H8.8Z" fill="#ef4444" />
						<path d="M12 21.5 8.8 12h6.4Z" fill="currentColor" opacity="0.45" />
					</svg>
				</button>
			{/if}

			<div
				class="flex flex-col overflow-hidden rounded-full bg-surface/85 text-fg shadow backdrop-blur"
				role="group"
				aria-label="Zoom del mapa"
			>
				<button
					type="button"
					class={zoomButton}
					onclick={() => map?.zoomIn()}
					disabled={atMaxZoom}
					aria-label="Acercar"
					title="Acercar"
				>
					<Plus size={20} />
				</button>
				<span class="mx-2.5 h-px bg-fg/15" aria-hidden="true"></span>
				<button
					type="button"
					class={zoomButton}
					onclick={() => map?.zoomOut()}
					disabled={atMinZoom}
					aria-label="Alejar"
					title="Alejar"
				>
					<Minus size={20} />
				</button>
			</div>

			<button
				type="button"
				class="{control} size-10 rounded-full"
				onclick={recenter}
				aria-label="Centrar en mi ubicación"
				title="Centrar en mi ubicación"
			>
				<LocateFixed size={20} />
			</button>
		</div>

		<MapLegend radar={active.radar} owm={owmActive} />
	</div>

	{#if active.radar}
		<div class="space-y-2 bg-surface/90 px-3 py-2.5 text-fg backdrop-blur">
			<div class="flex flex-wrap items-center gap-1.5">
				<button
					class="grid size-8 place-items-center rounded-full bg-fg/10 hover:bg-fg/20"
					onclick={togglePlay}
					aria-label={playing ? 'Pausar animación' : 'Reproducir historial'}
				>
					{#if playing}<Pause size={16} />{:else}<Play size={16} />{/if}
				</button>
				<div class="flex gap-1" role="group" aria-label="Rango del historial">
					{#each [1, 2] as const as h (h)}
						<button
							class="{chip} {range === h ? on : off}"
							aria-pressed={range === h}
							onclick={() => (range = h)}
						>
							{h} h
						</button>
					{/each}
				</div>
				<button
					class="{chip} {off}"
					onclick={() => (speed = speed === 1 ? 2 : 1)}
					aria-label="Velocidad de reproducción"
				>
					{speed}x
				</button>
				<span class="flex-1"></span>
				<button
					class="{chip} flex items-center gap-1 {mode === 'live'
						? 'bg-red-600 font-semibold text-white'
						: off}"
					aria-pressed={mode === 'live'}
					onclick={goLive}
				>
					<span
						class="size-1.5 rounded-full {mode === 'live'
							? 'animate-pulse bg-white'
							: 'bg-red-500'}"
					></span>EN VIVO
				</button>
				<button
					class="{chip} {mode === 'forecast'
						? on
						: off} disabled:cursor-not-allowed disabled:opacity-40"
					aria-pressed={mode === 'forecast'}
					disabled={!future.length}
					title={future.length
						? 'Lluvia prevista por el modelo Open-Meteo las próximas horas'
						: 'Predicción no disponible por ahora'}
					onclick={togglePrediction}
				>
					Predicción
				</button>
			</div>

			<div>
				<p class="mb-1 text-center text-sm font-medium tabular-nums">
					{label}{#if mode === 'forecast'}<span class="ml-1 font-normal text-fg/60">
							(predicción)
						</span>{/if}
				</p>
				<div class="relative">
					<input
						type="range"
						min={first}
						max={Math.max(end, 0)}
						bind:value={current}
						oninput={() => (playing = false)}
						class="w-full accent-amber-400"
						aria-label="Momento del radar"
						aria-valuetext="{label}{mode === 'forecast' ? ', predicción' : ''}"
					/>
					<!-- "Now": radar to its left, the model's prediction to its right. -->
					{#if future.length}
						<span
							class="pointer-events-none absolute -top-1 -bottom-1 w-0.5 -translate-x-1/2 rounded bg-red-500"
							style:left="{nowPct}%"
							aria-hidden="true"
						></span>
					{/if}
				</div>
				<div class="relative h-4 text-[10px] text-fg/50 tabular-nums">
					<span class="absolute left-0">−{range} h</span>
					{#if future.length}
						<span
							class="absolute -translate-x-1/2 font-semibold text-red-500"
							style:left="{nowPct}%"
						>
							Ahora
						</span>
						<span class="absolute right-0">+{Math.round(aheadMin / 60)} h</span>
					{:else}
						<span class="absolute right-0">{fmt(now)}</span>
					{/if}
				</div>
			</div>
			{#if mode === 'forecast'}
				<p class="text-[11px] text-fg/60">
					{dryAhead
						? 'Sin lluvia prevista en la zona las próximas horas.'
						: 'Lluvia prevista por el modelo Open-Meteo, no por el radar: cuadros de ~15 km cada 15 min.'}
				</p>
			{/if}
		</div>
	{/if}
</div>
