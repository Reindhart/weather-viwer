<script lang="ts">
	// Next days as temperature-range bars on one shared scale, like mobile's DayRanges; today marks the current temperature.
	import WeatherIcon from './WeatherIcon.svelte';

	type Day = {
		name: string;
		date: string;
		min: number;
		max: number;
		prob: number;
		sky: { label: string; icon: string };
	};
	let { days, now }: { days: Day[]; now: number } = $props();

	const lo = $derived(Math.min(...days.map((d) => d.min)));
	const hi = $derived(Math.max(...days.map((d) => d.max)));
	const pct = (t: number) => ((t - lo) / Math.max(1, hi - lo)) * 100;
</script>

<ul class="divide-y divide-fg/10">
	{#each days as d, i (d.date)}
		<li class="grid grid-cols-[3.5rem_2.5rem_3rem_2.25rem_1fr_2.25rem] items-center gap-2 py-2.5">
			<span class="font-medium capitalize">{d.name}</span>
			<WeatherIcon name={d.sky.icon} label={d.sky.label} class="size-9" />
			<span
				class="text-sm tabular-nums {d.prob >= 10 ? 'text-sky-700 dark:text-sky-300' : 'invisible'}"
			>
				{d.prob}%
			</span>
			<span class="text-right text-fg/60 tabular-nums">{d.min}°</span>
			<span
				class="relative h-1.5 rounded-full bg-fg/10"
				role="img"
				aria-label="Mínima {d.min}°, máxima {d.max}°"
			>
				<span
					class="absolute inset-y-0 rounded-full bg-linear-to-r from-indigo-400 to-amber-400"
					style:left="{pct(d.min)}%"
					style:right="{100 - pct(d.max)}%"
				></span>
				{#if i === 0}
					<span
						class="absolute top-1/2 size-3.5 -translate-1/2 rounded-full border-2 border-white bg-amber-500 shadow"
						style:left="{pct(Math.min(d.max, Math.max(d.min, now)))}%"
						title="Ahora {now}°"
					></span>
				{/if}
			</span>
			<span class="font-medium tabular-nums">{d.max}°</span>
		</li>
	{/each}
</ul>
