<script lang="ts">
	import { onMount } from 'svelte';
	import * as maplibregl from 'maplibre-gl';
	import 'maplibre-gl/dist/maplibre-gl.css';

	let { lat, lon }: { lat: number; lon: number } = $props();

	let container: HTMLDivElement;
	let frames = $state<{ time: number; id: string }[]>([]);
	let current = $state(0);
	let playing = $state(true);
	let mapRef: maplibregl.Map | undefined;

	$effect(() => {
		const i = current;
		frames.forEach((f, j) => mapRef?.setPaintProperty(f.id, 'raster-opacity', i === j ? 0.75 : 0));
	});

	onMount(() => {
		const map = new maplibregl.Map({
			container,
			style: 'https://tiles.openfreemap.org/styles/dark',
			center: [lon, lat],
			zoom: 6,
			attributionControl: { compact: true }
		});
		new maplibregl.Marker({ color: '#f59e0b' }).setLngLat([lon, lat]).addTo(map);
		// The container can be display:none (mobile tab), so resize when it becomes visible.
		const ro = new ResizeObserver(() => map.resize());
		ro.observe(container);

		map.on('load', async () => {
			const res = await fetch('https://api.rainviewer.com/public/weather-maps.json');
			const data: { host: string; radar: { past: { time: number; path: string }[]; nowcast?: { time: number; path: string }[] } } =
				await res.json();
			const all = [...data.radar.past, ...(data.radar.nowcast ?? [])];
			for (const f of all) {
				const id = `radar-${f.time}`;
				// RainViewer free tier: color scheme 2, max zoom 7 (MapLibre overzooms above that).
				map.addSource(id, { type: 'raster', tiles: [`${data.host}${f.path}/256/{z}/{x}/{y}/2/1_1.png`], tileSize: 256, maxzoom: 7 });
				map.addLayer({ id, type: 'raster', source: id, paint: { 'raster-opacity': 0, 'raster-fade-duration': 0 } });
			}
			frames = all.map((f) => ({ time: f.time, id: `radar-${f.time}` }));
			current = data.radar.past.length - 1;
		});

		const timer = setInterval(() => {
			if (playing && frames.length) current = (current + 1) % frames.length;
		}, 700);
		mapRef = map;

		return () => {
			clearInterval(timer);
			ro.disconnect();
			map.remove();
		};
	});

	const label = $derived(
		frames[current] ? new Date(frames[current].time * 1000).toLocaleTimeString('es-MX', { hour: '2-digit', minute: '2-digit' }) : '—'
	);
	const isForecast = $derived(frames[current] && frames[current].time * 1000 > Date.now());
</script>

<div class="relative h-full min-h-80 overflow-hidden rounded-2xl">
	<div bind:this={container} class="h-full w-full"></div>
	<div class="absolute top-2 right-2 left-2 flex items-center gap-3 rounded-xl bg-slate-900/80 px-3 py-2 text-sm backdrop-blur">
		<button
			class="grid size-8 place-items-center rounded-full bg-white/15 hover:bg-white/25"
			onclick={() => (playing = !playing)}
			aria-label={playing ? 'Pausar animación' : 'Reproducir animación'}>{playing ? '⏸' : '▶'}</button
		>
		<input
			type="range"
			min="0"
			max={Math.max(frames.length - 1, 0)}
			bind:value={current}
			oninput={() => (playing = false)}
			class="flex-1 accent-amber-400"
			aria-label="Fotograma del radar"
		/>
		<span class="w-24 text-right tabular-nums">{label}{isForecast ? ' (prev.)' : ''}</span>
	</div>
</div>
