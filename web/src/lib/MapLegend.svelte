<script lang="ts">
	import { X } from '@lucide/svelte';
	import {
		OWM_SCALES,
		RAIN_GRADIENT,
		RAIN_LEVELS,
		SNOW_GRADIENT,
		SNOW_LEVELS,
		gradient,
		type Level
	} from './legend';

	// Active OpenWeather layers get their scale shown too.
	let { radar, owm }: { radar: boolean; owm: string[] } = $props();
	let dialog: HTMLDialogElement;
</script>

{#snippet levels(title: string, bar: string, items: Level[])}
	<section class="space-y-2">
		<h3 class="text-sm font-semibold text-sky-700 dark:text-sky-300">{title}</h3>
		<div class="flex gap-3">
			<div class="w-2 shrink-0 rounded-full" style:background={bar}></div>
			<ul class="flex-1 space-y-2">
				{#each items as l (l.label)}
					<li class="flex items-center gap-3">
						<span class="size-3 shrink-0 rounded-full ring-1 ring-fg/20" style:background={l.color}
						></span>
						<span>
							<span class="block text-sm">{l.label}</span><span class="text-xs text-fg/60">
								{l.detail}
							</span>
						</span>
					</li>
				{/each}
			</ul>
		</div>
	</section>
{/snippet}

<!-- Compact bar on the map; click opens the detailed legend. -->
<button
	class="absolute bottom-2 left-2 flex gap-1 rounded-lg bg-surface/80 p-1 backdrop-blur"
	onclick={() => dialog.showModal()}
	aria-label="Ver leyenda de colores"
>
	{#if radar}
		<span class="flex flex-col items-center gap-1">
			<span class="h-24 w-2.5 rounded-full" style:background={gradient(RAIN_GRADIENT)}></span>
			<span class="rotate-180 text-[9px] text-fg/80 [writing-mode:vertical-rl]">Lluvia</span>
		</span>
		<span class="flex flex-col items-center gap-1">
			<span class="h-24 w-2.5 rounded-full" style:background={gradient(SNOW_GRADIENT)}></span>
			<span class="rotate-180 text-[9px] text-fg/80 [writing-mode:vertical-rl]">Nieve</span>
		</span>
	{/if}
	{#each owm as id (id)}
		<span class="flex flex-col items-center gap-1">
			<span
				class="h-24 w-2.5 rounded-full ring-1 ring-fg/10"
				style:background={gradient(OWM_SCALES[id].stops)}
			></span>
			<span class="rotate-180 text-[9px] text-fg/80 [writing-mode:vertical-rl]">
				{OWM_SCALES[id].title}
			</span>
		</span>
	{/each}
</button>

<dialog
	bind:this={dialog}
	class="m-auto max-h-[85dvh] w-[min(26rem,92vw)] overflow-y-auto rounded-2xl bg-surface p-5 text-fg shadow-2xl backdrop:bg-black/50"
	onclick={(e) => e.target === dialog && dialog.close()}
>
	<header class="mb-4 flex items-center justify-between">
		<h2 class="text-lg font-semibold">Leyenda</h2>
		<button
			class="rounded-full p-1 hover:bg-fg/10"
			onclick={() => dialog.close()}
			aria-label="Cerrar"
		>
			<X size={20} />
		</button>
	</header>
	<div class="space-y-5">
		{@render levels('Lluvia', gradient(RAIN_GRADIENT, 'to bottom'), RAIN_LEVELS)}
		{@render levels('Nieve', gradient(SNOW_GRADIENT, 'to bottom'), SNOW_LEVELS)}
		{#each Object.entries(OWM_SCALES) as [id, s] (id)}
			<section class="space-y-2">
				<h3 class="text-sm font-semibold text-sky-700 dark:text-sky-300">
					{s.title} <span class="font-normal text-fg/50">· OpenWeather</span>
				</h3>
				<div
					class="h-3 rounded-full ring-1 ring-fg/10"
					style:background={gradient(s.stops, 'to right')}
				></div>
				<div class="flex justify-between text-xs text-fg/60">
					{#each s.stops as st, i (i)}<span>{st.value}</span>{/each}
				</div>
				<p class="text-xs text-fg/50">{s.unit}</p>
			</section>
		{/each}
		<p class="border-t border-fg/10 pt-3 text-xs text-fg/50">
			Radar: RainViewer, esquema «Universal Blue» (el único del plan gratuito, que no distingue
			granizo ni lluvia helada). Nubes reales: satélite NOAA GOES-East vía NASA GIBS (color real,
			sin escala).
		</p>
	</div>
</dialog>
