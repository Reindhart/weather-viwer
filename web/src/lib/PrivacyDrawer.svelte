<script lang="ts">
	// Asks for consent to real-time (Web Push) notifications. Closing it, or Aceptar with the box unticked,
	// counts as "no": only the alerts that need the site open stay on.
	import { X } from '@lucide/svelte';
	import { fly } from 'svelte/transition';
	import PrivacyNotice from './PrivacyNotice.svelte';

	let {
		open = $bindable(),
		onDecide
	}: {
		open: boolean;
		// Returns an error to show (e.g. the browser blocked notifications) and keeps the drawer open.
		onDecide: (accepted: boolean) => Promise<string | void>;
	} = $props();

	let agreed = $state(false);
	let error = $state('');
	let height = $state(0);
	let box = $state<HTMLInputElement>();
	let notice: PrivacyNotice;
	const still =
		typeof matchMedia !== 'undefined' && matchMedia('(prefers-reduced-motion: reduce)').matches;

	// When reopened from Notificaciones, keyboard and screen-reader users land on the choice.
	export function focus() {
		box?.focus();
	}

	async function decide(accepted: boolean) {
		error = (await onDecide(accepted)) ?? '';
		if (error) return;
		open = false;
		agreed = false;
	}
</script>

{#if open}
	<!-- Room at the end of the page, so the fixed drawer never hides the last content. -->
	<div aria-hidden="true" style:height="{height}px"></div>
	<aside
		class="fixed inset-x-0 bottom-0 z-40 px-3 pb-[max(0.75rem,env(safe-area-inset-bottom))]"
		aria-labelledby="privacy-drawer-title"
		bind:clientHeight={height}
		transition:fly={{ y: 48, duration: still ? 0 : 320, opacity: 0 }}
	>
		<div
			class="mx-auto max-w-2xl rounded-2xl border border-fg/10 bg-surface p-4 text-fg shadow-[0_-6px_28px_-6px_rgb(0_0_0/0.35)] sm:p-5"
		>
			<div class="flex items-start gap-3">
				<div class="min-w-0 flex-1 space-y-1">
					<h2 id="privacy-drawer-title" class="font-semibold">Notificaciones en tiempo real</h2>
					<p class="text-sm leading-relaxed text-pretty text-fg/75">
						Para avisarte aunque cierres el sitio necesitamos guardar tu zona aproximada y un
						identificador de tu navegador. Antes de decidir, lee el
						<button
							type="button"
							class="rounded font-medium text-sky-700 underline decoration-sky-700/40 underline-offset-2 hover:decoration-current focus-visible:outline-2 focus-visible:outline-sky-500 dark:text-sky-300 dark:decoration-sky-300/40"
							aria-haspopup="dialog"
							onclick={() => {
								// Typed by svelte-check; typed linting can't see a component's exported methods.
								// eslint-disable-next-line @typescript-eslint/no-unsafe-call
								notice.open();
							}}
						>
							aviso de privacidad
						</button>.
					</p>
				</div>
				<button
					type="button"
					class="-mt-1 -mr-1 rounded-full p-1 text-fg/70 hover:bg-fg/10 hover:text-fg focus-visible:outline-2 focus-visible:outline-sky-500"
					aria-label="Cerrar sin activar"
					onclick={() => decide(false)}
				>
					<X size={20} />
				</button>
			</div>

			<div class="mt-4 flex flex-wrap items-center justify-between gap-x-4 gap-y-3">
				<label class="flex cursor-pointer items-center gap-2.5 text-sm">
					<input
						bind:this={box}
						type="checkbox"
						bind:checked={agreed}
						class="size-4 shrink-0 accent-sky-600"
					/>
					Leí y acepto el aviso de privacidad
				</label>
				<button
					type="button"
					class="rounded-full bg-sky-600 px-5 py-2 text-sm font-medium text-white transition-colors hover:bg-sky-500 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-sky-500"
					onclick={() => decide(agreed)}
				>
					Aceptar
				</button>
			</div>

			{#if error}
				<p class="mt-3 rounded-lg bg-red-500/15 p-2 text-sm" role="alert">{error}</p>
			{/if}
		</div>
	</aside>
{/if}

<PrivacyNotice bind:this={notice} />
