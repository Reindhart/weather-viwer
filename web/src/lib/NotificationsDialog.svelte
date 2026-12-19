<script lang="ts">
	import { X } from '@lucide/svelte';
	import { ensurePermission, saveSettings, send, type NotifySettings } from './notify';
	import { HEALTH_IDS, HEALTH_LABELS, type HealthId } from './weather.ts';

	type Toggle = 'startEnd' | 'umbrella' | 'radius' | 'extreme' | 'storms';
	let {
		settings = $bindable(),
		realtime,
		onRealtime
	}: {
		settings: NotifySettings;
		// Whether the visitor accepted the privacy notice for real-time (Web Push) notifications.
		realtime: boolean;
		onRealtime: (on: boolean) => void;
	} = $props();
	let dialog: HTMLDialogElement;
	let denied = $state(false);

	export function open() {
		dialog.showModal();
	}

	async function toggle(key: Toggle) {
		const next = !settings[key];
		if (next && !(await ensurePermission())) {
			denied = true;
			return;
		}
		denied = false;
		settings = { ...settings, [key]: next };
		saveSettings(settings);
	}
	async function toggleHealth(id: HealthId) {
		const next = !settings.health[id];
		if (next && !(await ensurePermission())) {
			denied = true;
			return;
		}
		denied = false;
		settings = { ...settings, health: { ...settings.health, [id]: next } };
		saveSettings(settings);
	}
	function setKm(km: NotifySettings['km']) {
		settings = { ...settings, km };
		saveSettings(settings);
	}
</script>

{#snippet toggleRow(key: Toggle, title: string, desc: string)}
	{@render switchRow(settings[key], () => void toggle(key), title, desc)}
{/snippet}

{#snippet switchRow(on: boolean, flip: () => void, title: string, desc: string)}
	<label class="flex cursor-pointer items-center gap-4 py-3">
		<span class="flex-1">
			<span class="block font-medium">{title}</span>
			<span class="text-sm text-fg/60">{desc}</span>
		</span>
		<input type="checkbox" role="switch" class="peer sr-only" checked={on} onchange={flip} />
		<span
			class="relative h-7 w-12 shrink-0 rounded-full bg-fg/20 transition peer-checked:bg-sky-600 peer-focus-visible:ring-2 peer-focus-visible:ring-sky-400 after:absolute after:top-1 after:left-1 after:size-5 after:rounded-full after:bg-white after:transition peer-checked:after:translate-x-5"
			aria-hidden="true"
		></span>
	</label>
{/snippet}

<dialog
	bind:this={dialog}
	class="m-auto max-h-[85dvh] w-[min(28rem,92vw)] overflow-y-auto rounded-2xl bg-surface p-5 text-fg shadow-2xl backdrop:bg-black/50"
	onclick={(e) => e.target === dialog && dialog.close()}
>
	<header class="mb-2 flex items-center justify-between">
		<h2 class="text-lg font-semibold">Notificaciones</h2>
		<button
			class="rounded-full p-1 hover:bg-fg/10"
			onclick={() => dialog.close()}
			aria-label="Cerrar"
		>
			<X size={20} />
		</button>
	</header>

	<h3 class="mt-3 text-sm font-semibold text-sky-700 dark:text-sky-300">Lluvia, nieve y granizo</h3>
	<div class="divide-y divide-fg/10">
		{@render toggleRow(
			'startEnd',
			'Hora de inicio y fin',
			'Aviso cuando vaya a empezar o terminar de llover en tu ubicación (próxima hora).'
		)}
		{@render toggleRow(
			'umbrella',
			'¿Llevo paraguas?',
			'Una vez al día, si es probable que llueva en tu zona en las próximas 12 h, con la hora estimada.'
		)}
		{@render toggleRow(
			'radius',
			'Precipitación dentro del radio',
			'Aviso cuando llueva alrededor de tu ubicación.'
		)}
	</div>
	{#if settings.radius}
		<div class="flex items-center gap-2 pb-2 text-sm" role="group" aria-label="Radio">
			<span class="text-fg/60">Radio:</span>
			{#each [10, 25, 50] as const as km (km)}
				<button
					class="rounded-full px-3 py-1 {settings.km === km
						? 'bg-sky-600 text-white'
						: 'bg-fg/10 hover:bg-fg/20'}"
					aria-pressed={settings.km === km}
					onclick={() => setKm(km)}
				>
					{km} km
				</button>
			{/each}
		</div>
	{/if}
	{#if denied}
		<p class="rounded-lg bg-red-500/15 p-2 text-sm" role="alert">
			El navegador bloqueó las notificaciones. Actívalas en los permisos del sitio.
		</p>
	{/if}

	<h3 class="mt-4 text-sm font-semibold text-sky-700 dark:text-sky-300">Clima extremo</h3>
	<div class="divide-y divide-fg/10">
		{@render toggleRow(
			'extreme',
			'Condiciones peligrosas',
			'Tormentas, granizo, lluvia intensa, rachas fuertes, calor extremo, heladas o UV extremo en las próximas 24 h, según el pronóstico.'
		)}
		{@render toggleRow(
			'storms',
			'Ciclones tropicales',
			'Depresiones, tormentas tropicales y huracanes activos a menos de 1000 km.'
		)}
	</div>
	<h3 class="mt-4 text-sm font-semibold text-sky-700 dark:text-sky-300">Salud</h3>
	<div class="divide-y divide-fg/10">
		{#each HEALTH_IDS as id (id)}
			{@render switchRow(
				settings.health[id],
				() => void toggleHealth(id),
				HEALTH_LABELS[id][0],
				HEALTH_LABELS[id][1]
			)}
		{/each}
	</div>

	<p class="pb-2 text-xs text-fg/50">
		No son avisos oficiales; consulta siempre a Protección Civil y al Servicio Meteorológico
		Nacional.
	</p>

	<div class="mt-3 flex items-center justify-between border-t border-fg/10 pt-3 text-xs text-fg/50">
		<span>Se revisa cada 10 min mientras la app está abierta.</span>
		<!-- Test button only on the dev server (pnpm dev), never in the production build. -->
		{#if import.meta.env.DEV}
			<button
				class="rounded-full bg-fg/10 px-3 py-1 text-fg hover:bg-fg/20"
				onclick={async () =>
					(await ensurePermission())
						? send('Así se verán los avisos del clima.', { force: true })
						: (denied = true)}
			>
				Probar
			</button>
		{/if}
	</div>

	<div
		class="mt-4 flex flex-wrap items-center justify-between gap-x-4 gap-y-2 rounded-xl bg-fg/[0.05] p-3"
	>
		<p class="min-w-0 flex-1 basis-48 text-xs leading-relaxed text-fg/65">
			{realtime
				? 'Los avisos te llegan aunque cierres el sitio.'
				: 'Ahora los avisos solo llegan con el sitio abierto.'}
		</p>
		<button
			class="rounded-full px-4 py-1.5 text-sm font-medium transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-sky-500 {realtime
				? 'bg-fg/10 hover:bg-fg/20'
				: 'bg-sky-600 text-white hover:bg-sky-500'}"
			onclick={() => {
				// The consent drawer sits under this modal's backdrop, so close first.
				if (!realtime) dialog.close();
				onRealtime(!realtime);
			}}
		>
			{realtime
				? 'Desactivar notificaciones en tiempo real'
				: 'Activar notificaciones en tiempo real'}
		</button>
	</div>
</dialog>
