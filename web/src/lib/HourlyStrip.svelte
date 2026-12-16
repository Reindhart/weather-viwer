<script lang="ts">
	import { Navigation2 } from '@lucide/svelte';
	import WeatherIcon from './WeatherIcon.svelte';

	type Hour = {
		time: string;
		temp: number;
		prob: number;
		windDeg: number;
		windKmh: number;
		sky: { label: string; icon: string };
	};
	let { hours }: { hours: Hour[] } = $props();
</script>

<ul class="flex overflow-x-auto pb-2">
	{#each hours as h (h.time)}
		<li
			class="flex min-w-16 flex-col items-center gap-1 border-r border-dashed border-fg/15 px-1 last:border-0"
		>
			<span class="text-xs font-semibold">{h.time}</span>
			<span class="text-lg">{h.temp}°</span>
			<WeatherIcon name={h.sky.icon} label={h.sky.label} class="size-11" />
			<span
				class="text-xs {h.prob > 0 ? 'text-sky-700 dark:text-sky-300' : 'text-fg/30'}"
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
			<span class="text-xs leading-none">{h.windKmh}</span>
			<span class="text-[10px] leading-none text-fg/50">km/h</span>
		</li>
	{/each}
</ul>
