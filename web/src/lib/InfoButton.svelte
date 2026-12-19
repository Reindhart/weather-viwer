<script lang="ts">
	// Small "i" next to a measurement; opens what it means, how it's measured and what each range indicates.
	import { Info, X } from '@lucide/svelte';
	import { GLOSSARY, bandIndex, type TopicId } from './glossary';

	let {
		topic,
		value = null,
		small = false
	}: { topic: TopicId; value?: number | null; small?: boolean } = $props();
	const t = $derived(GLOSSARY[topic]);
	const now = $derived(bandIndex(t, value));
	let dialog: HTMLDialogElement;
</script>

<button
	type="button"
	class="grid shrink-0 place-items-center rounded-full text-fg/45 transition-colors hover:bg-fg/10 hover:text-fg focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-sky-500 {small
		? 'size-6'
		: '-my-1 -mr-1.5 size-7'}"
	aria-label="Qué significa: {t.title}"
	aria-haspopup="dialog"
	onclick={() => dialog.showModal()}
>
	<Info size={small ? 14 : 16} />
</button>

<dialog
	bind:this={dialog}
	class="m-auto max-h-[85dvh] w-[min(26rem,92vw)] overflow-y-auto rounded-2xl bg-surface p-5 text-left text-fg shadow-2xl backdrop:bg-black/50"
	aria-labelledby="info-{topic}"
	onclick={(e) => e.target === dialog && dialog.close()}
>
	<header class="mb-3 flex items-center justify-between gap-3">
		<h2 id="info-{topic}" class="text-lg font-semibold">{t.title}</h2>
		<button
			class="rounded-full p-1 hover:bg-fg/10"
			onclick={() => dialog.close()}
			aria-label="Cerrar"
		>
			<X size={20} />
		</button>
	</header>

	<div class="space-y-5 text-sm">
		<p class="leading-relaxed text-pretty">{t.what}</p>

		<section class="space-y-1">
			<h3 class="font-semibold text-sky-700 dark:text-sky-300">Cómo se mide</h3>
			<p class="leading-relaxed text-pretty text-fg/75">{t.how}</p>
		</section>

		{#if t.bands.length}
			<section class="space-y-2">
				<h3 class="font-semibold text-sky-700 dark:text-sky-300">Qué indica</h3>
				<ul class="space-y-1">
					{#each t.bands as b, i (b.label)}
						<li
							class="flex gap-3 rounded-xl px-3 py-2 {i === now
								? 'bg-fg/[0.06] ring-1 ring-fg/15'
								: ''}"
							aria-current={i === now ? 'true' : undefined}
						>
							{#if b.color}
								<span
									class="mt-1 size-3 shrink-0 rounded-full ring-1 ring-fg/20"
									style:background={b.color}
								></span>
							{/if}
							<div class="min-w-0 flex-1">
								<p class="flex flex-wrap items-baseline justify-between gap-x-3">
									<span class="flex items-center gap-2 font-medium">
										{b.label}
										{#if i === now}
											<span
												class="rounded-full bg-amber-400 px-1.5 text-[10px] leading-4 font-semibold text-slate-900"
											>
												Ahora
											</span>
										{/if}
									</span>
									<span class="text-xs text-fg/60 tabular-nums">{b.range}</span>
								</p>
								<p class="text-xs leading-relaxed text-fg/70">{b.detail}</p>
							</div>
						</li>
					{/each}
				</ul>
			</section>
		{/if}

		{#if t.note}
			<p class="border-t border-fg/10 pt-3 text-xs leading-relaxed text-fg/60">{t.note}</p>
		{/if}
	</div>
</dialog>
