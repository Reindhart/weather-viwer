<script lang="ts">
	import { Navigation2 } from '@lucide/svelte';
	import WeatherIcon from './WeatherIcon.svelte';

	type Hour = {
		time: string;
		temp: number;
		prob: number;
		windDeg: number;
		windSpeed: string; // in the chosen unit
		sky: { label: string; icon: string };
	};
	let { hours, windUnit }: { hours: Hour[]; windUnit: string } = $props();

	// Temperature line across the columns: 64 px each, labels above the points.
	const COL = 64;
	const H = 64;
	const TOP = 22;
	const BOTTOM = 6;
	const hi = $derived(Math.max(...hours.map((h) => h.temp)));
	const lo = $derived(Math.min(...hours.map((h) => h.temp)));
	const x = (i: number) => i * COL + COL / 2;
	const y = (t: number) => TOP + ((hi - t) / Math.max(1, hi - lo)) * (H - TOP - BOTTOM);
	const line = $derived(hours.map((h, i) => `${x(i)},${y(h.temp)}`).join(' '));
	const area = $derived(
		hours.length
			? `M${x(0)},${H} L${line.replaceAll(' ', ' L')} L${x(hours.length - 1)},${H} Z`
			: ''
	);
</script>

<div class="overflow-x-auto pb-2">
	<div style:width="{hours.length * COL}px">
		<ul class="flex">
			{#each hours as h (h.time)}
				<li class="w-16 shrink-0 text-center text-xs font-semibold">{h.time}</li>
			{/each}
		</ul>
		<svg
			width={hours.length * COL}
			height={H}
			class="block"
			role="img"
			aria-label="Temperatura por hora"
		>
			<defs>
				<linearGradient id="hourly-fill" x1="0" y1="0" x2="0" y2="1">
					<stop offset="0" stop-color="#f59e0b" stop-opacity=".3" />
					<stop offset="1" stop-color="#f59e0b" stop-opacity="0" />
				</linearGradient>
			</defs>
			<path d={area} fill="url(#hourly-fill)" />
			<polyline
				points={line}
				fill="none"
				stroke="#f59e0b"
				stroke-width="2"
				stroke-linejoin="round"
			/>
			{#each hours as h, i (h.time)}
				<circle cx={x(i)} cy={y(h.temp)} r="3" fill="#f59e0b" />
				<text x={x(i)} y={y(h.temp) - 8} text-anchor="middle" class="fill-fg text-sm">
					{h.temp}°
				</text>
			{/each}
		</svg>
		<ul class="flex">
			{#each hours as h (h.time)}
				<li
					class="flex w-16 shrink-0 flex-col items-center gap-1 border-r border-dashed border-fg/15 last:border-0"
				>
					<WeatherIcon name={h.sky.icon} label={h.sky.label} class="size-11" />
					<span
						class="text-xs tabular-nums {h.prob > 0
							? 'text-sky-700 dark:text-sky-300'
							: 'text-fg/40'}"
						title="Probabilidad de lluvia"
					>
						{h.prob}%
					</span>
					<!-- Open-Meteo gives where the wind comes from; the arrow points where it blows. -->
					<span
						class="grid size-7 place-items-center rounded-full bg-sky-500/15 text-sky-700 dark:text-sky-300"
						title="Viento"
					>
						<Navigation2 size={14} fill="currentColor" style="rotate: {h.windDeg + 180}deg" />
					</span>
					<span class="text-xs leading-none tabular-nums">{h.windSpeed}</span>
					<span class="text-[10px] leading-none text-fg/60">{windUnit}</span>
				</li>
			{/each}
		</ul>
	</div>
</div>
