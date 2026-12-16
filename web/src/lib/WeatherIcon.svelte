<script lang="ts" module>
	// Meteocons (MIT, Bas Milius): animated SVGs, served as URLs so the browser caches them.
	const ICONS = import.meta.glob('/node_modules/@bybas/weather-icons/production/fill/all/*.svg', {
		eager: true,
		query: '?url',
		import: 'default'
	}) as Record<string, string>;
	const url = (name: string) =>
		ICONS[`/node_modules/@bybas/weather-icons/production/fill/all/${name}.svg`];
</script>

<script lang="ts">
	let {
		name,
		label = '',
		class: cls = 'size-10'
	}: { name: string; label?: string; class?: string } = $props();
	const src = $derived(url(name) ?? url('not-available'));
</script>

<img
	{src}
	alt={label}
	title={label || undefined}
	class="inline-block shrink-0 {cls}"
	draggable="false"
/>
