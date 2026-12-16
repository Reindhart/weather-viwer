<script lang="ts">
	import WeatherIcon from './WeatherIcon.svelte';

	type Sky = { label: string; icon: string };
	type Day = {
		name: string;
		date: string;
		max: number;
		min: number;
		prob: number;
		sky: Sky;
		night: Sky;
	};
	let { days }: { days: Day[] } = $props();

	const COL = 64;
	const TOP = 84; // room for the day header and the max label
	const SPAN = 120; // vertical px between the warmest max and the coldest min
	const hi = $derived(Math.max(...days.map((d) => d.max)));
	const lo = $derived(Math.min(...days.map((d) => d.min)));
	// One shared scale for both lines keeps the gap between max and min honest.
	const y = (t: number) => TOP + ((hi - t) / Math.max(1, hi - lo)) * SPAN;
	const cx = (i: number) => i * COL + COL / 2;
	const line = (pick: (d: Day) => number) => days.map((d, i) => `${cx(i)},${y(pick(d))}`).join(' ');
</script>

<div class="overflow-x-auto pb-2">
	<div class="relative" style:width="{days.length * COL}px" style:height="{TOP + SPAN + 44}px">
		<!-- Day columns with dashed separators -->
		{#each days as d, i (d.date)}
			<div
				class="absolute top-0 bottom-0 border-dashed border-fg/15 pt-1 text-center {i <
				days.length - 1
					? 'border-r'
					: ''}"
				style:left="{i * COL}px"
				style:width="{COL}px"
			>
				<p class="text-xs font-semibold uppercase">{d.name}</p>
				<p class="text-xs text-fg/60">{d.date.slice(0, 2)}</p>
			</div>
		{/each}
		<svg
			class="absolute inset-0 overflow-visible"
			width={days.length * COL}
			height={TOP + SPAN + 44}
			aria-hidden="true"
		>
			<polyline points={line((d) => d.max)} fill="none" stroke="#f59e0b" stroke-width="2" />
			<polyline points={line((d) => d.min)} fill="none" stroke="#818cf8" stroke-width="2" />
		</svg>
		{#each days as d, i (d.date)}
			{@const ymax = y(d.max)}
			{@const ymin = y(d.min)}
			<span
				class="absolute -translate-x-1/2 text-sm font-medium"
				style:left="{cx(i)}px"
				style:top="{ymax - 36}px"
			>
				{d.max}°
			</span>
			<span
				class="absolute -translate-x-1/2 -translate-y-1/2"
				style:left="{cx(i)}px"
				style:top="{ymax}px"
			>
				<WeatherIcon name={d.sky.icon} label={d.sky.label} class="size-9" />
			</span>
			{#if d.prob >= 10}
				<span
					class="absolute -translate-x-1/2 text-xs text-sky-700 dark:text-sky-300"
					style:left="{cx(i)}px"
					style:top="{ymax + 16}px"
				>
					{d.prob}%
				</span>
			{/if}
			<span
				class="absolute -translate-x-1/2 -translate-y-1/2"
				style:left="{cx(i)}px"
				style:top="{ymin}px"
			>
				<WeatherIcon name={d.night.icon} label={d.night.label} class="size-8" />
			</span>
			<span
				class="absolute -translate-x-1/2 text-sm text-fg/80"
				style:left="{cx(i)}px"
				style:top="{ymin + 16}px"
			>
				{d.min}°
			</span>
		{/each}
	</div>
</div>
