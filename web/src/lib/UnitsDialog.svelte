<script lang="ts">
	import { X } from '@lucide/svelte';
	import { PRESSURE_UNITS, TEMP_UNITS, WIND_UNITS, saveUnits, type Units } from './units.ts';

	let { units = $bindable() }: { units: Units } = $props();
	let dialog: HTMLDialogElement;

	export function open() {
		dialog.showModal();
	}

	function set<K extends keyof Units>(key: K, value: Units[K]) {
		units = { ...units, [key]: value };
		saveUnits(units);
	}

	const ROWS = [
		['temp', 'Temperatura', TEMP_UNITS],
		['wind', 'Viento', WIND_UNITS],
		['pressure', 'Presión', PRESSURE_UNITS]
	] as const;
</script>

<dialog
	bind:this={dialog}
	class="m-auto max-h-[85dvh] w-[min(28rem,92vw)] overflow-y-auto rounded-2xl bg-surface p-5 text-fg shadow-2xl backdrop:bg-black/50"
	onclick={(e) => e.target === dialog && dialog.close()}
	aria-labelledby="units-title"
>
	<header class="mb-2 flex items-center justify-between">
		<h2 id="units-title" class="text-lg font-semibold">Unidades</h2>
		<button
			class="rounded-full p-1 hover:bg-fg/10"
			onclick={() => dialog.close()}
			aria-label="Cerrar"
		>
			<X size={20} />
		</button>
	</header>

	{#each ROWS as [key, label, table] (key)}
		<div class="py-3" role="radiogroup" aria-labelledby="units-{key}">
			<h3 id="units-{key}" class="mb-2 text-sm font-semibold text-sky-700 dark:text-sky-300">
				{label}
			</h3>
			<div class="flex flex-wrap gap-2 text-sm">
				{#each Object.entries(table) as [id, name] (id)}
					{@const on = units[key] === id}
					<button
						role="radio"
						aria-checked={on}
						class="rounded-full px-3 py-1 focus-visible:ring-2 focus-visible:ring-sky-400 focus-visible:outline-none {on
							? 'bg-sky-600 text-white'
							: 'bg-fg/10 hover:bg-fg/20'}"
						onclick={() => set(key, id as Units[typeof key])}
					>
						{name}
					</button>
				{/each}
			</div>
		</div>
	{/each}

	<p class="mt-1 text-xs text-fg/50">
		Cambia lo que ves en pantalla. Los avisos, las leyendas del mapa y los rangos de los botones «i»
		siguen en °C, km/h y hPa.
	</p>
</dialog>
