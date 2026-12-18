<script lang="ts">
	// The mascot on its weather backdrop: an original penguin, ported from mobile's Art.kt (same 100×100 geometry).
	// Every 4 s it holds a short pose (a wave, or a happy blink); the sky moves on its own. Still with reduced motion.
	import { mascotLabel, type Backdrop, type Mascot } from './weather.ts';

	let { m, class: cls = 'size-32' }: { m: Mascot; class?: string } = $props();
	const id = $props.id();

	// Top and bottom of each sky (Tailwind sky / slate / indigo), as in mobile.
	const SKY: Record<Backdrop, [string, string]> = {
		'clear-day': ['#38bdf8', '#bae6fd'],
		'clear-night': ['#1e1b4b', '#3730a3'],
		cloudy: ['#64748b', '#94a3b8'],
		fog: ['#94a3b8', '#cbd5e1'],
		rain: ['#334155', '#475569'],
		storm: ['#0f172a', '#334155'],
		snow: ['#93c5fd', '#e0f2fe']
	};
	const STARS = [
		[10, 12],
		[24, 30],
		[40, 8],
		[58, 22],
		[15, 48],
		[90, 46],
		[68, 6]
	];
	const DROPS = [
		[8, 10],
		[20, 42],
		[33, 20],
		[12, 70],
		[86, 30],
		[92, 62],
		[78, 5],
		[60, 12],
		[6, 90],
		[95, 85]
	];
	const ZS = [
		[77, 46, 5],
		[83, 36, 6.5],
		[89, 24, 8]
	];

	const wave = $derived(!m.umbrella && !m.sleepy);
	const restAngle = $derived(m.umbrella ? -35 : -18);
</script>

{#snippet cloud(cx: number, cy: number, r: number, fill: string, opacity: number)}
	<g {fill} fill-opacity={opacity}>
		<circle cx={cx - r * 0.9} cy={cy + r * 0.25} r={r * 0.7} />
		<circle {cx} cy={cy - r * 0.1} {r} />
		<circle cx={cx + r * 0.95} cy={cy + r * 0.3} r={r * 0.62} />
		<rect x={cx - r * 1.55} y={cy + r * 0.2} width={r * 3.1} height={r * 0.72} rx={r * 0.36} />
	</g>
{/snippet}

{#snippet flipper(px: number, py: number, angle: number)}
	<ellipse cx={px} cy={py + 12} rx="5" ry="14" transform="rotate({angle} {px} {py})" />
{/snippet}

<svg viewBox="0 0 100 100" class="penguin {cls}" role="img" aria-label={mascotLabel(m)}>
	<defs>
		<linearGradient id="{id}-sky" x1="0" y1="0" x2="0" y2="1">
			<stop offset="0" stop-color={SKY[m.backdrop][0]} />
			<stop offset="1" stop-color={SKY[m.backdrop][1]} />
		</linearGradient>
		<mask id="{id}-moon">
			<circle cx="80" cy="20" r="11" fill="#fff" />
			<circle cx="85" cy="17" r="10" fill="#000" />
		</mask>
	</defs>
	<rect width="100" height="100" fill="url(#{id}-sky)" />

	{#if m.backdrop === 'clear-day'}
		<circle cx="82" cy="20" r="20" fill="#fde68a" fill-opacity=".33" class="halo" />
		<circle cx="82" cy="20" r="12" fill="#fbbf24" />
	{:else if m.backdrop === 'clear-night'}
		<circle cx="80" cy="20" r="11" fill="#fde68a" mask="url(#{id}-moon)" />
		{#each STARS as [x, y], i (i)}
			<circle cx={x} cy={y} r="1.2" fill="#fff" class="star" style:animation-delay="{i * -0.6}s" />
		{/each}
	{:else if m.backdrop === 'cloudy'}
		<g class="drift">{@render cloud(22, 24, 10, '#f1f5f9', 0.55)}</g>
		{@render cloud(80, 16, 8, '#f1f5f9', 0.4)}
	{:else if m.backdrop === 'fog'}
		{#each [18, 32, 46] as y, i (y)}
			<rect
				x="8"
				{y}
				width="84"
				height="4.5"
				rx="2.25"
				fill="#fff"
				fill-opacity=".35"
				class="drift"
				style:animation-delay="{i * -1.3}s"
			/>
		{/each}
	{:else if m.backdrop === 'rain' || m.backdrop === 'storm'}
		{@render cloud(
			24,
			18,
			9,
			m.backdrop === 'storm' ? '#475569' : '#e2e8f0',
			m.backdrop === 'storm' ? 0.6 : 0.35
		)}
		<g stroke="#7dd3fc" stroke-opacity=".7" stroke-width="1.2" stroke-linecap="round">
			{#each DROPS as [x, y], i (i)}
				<line
					x1={x}
					y1={y}
					x2={x - 2}
					y2={y + 6}
					class="fall"
					style:animation-delay="{-(y / 100) * 0.9}s"
				/>
			{/each}
		</g>
		{#if m.backdrop === 'storm'}
			<path d="M82 10 74 26h6l-4 14 12-19h-6z" fill="#facc15" class="bolt" />
		{/if}
	{:else}
		{#each DROPS as [x, y], i (i)}
			<circle
				cx={x}
				cy={y}
				r={i % 2 ? 1.1 : 1.6}
				fill="#fff"
				fill-opacity=".9"
				class="flake"
				style:animation-delay="{-(y / 100) * 3}s"
			/>
		{/each}
	{/if}

	<!-- The penguin, standing bottom-center at 94 % of the height. -->
	<g transform="translate(3 6) scale(.94)">
		<g class="bob">
			<ellipse cx="50" cy="96" rx="22" ry="3" fill="#000" fill-opacity=".2" />
			<g fill="#f97316">
				<ellipse cx="39.5" cy="93" rx="7.5" ry="4" />
				<ellipse cx="60.5" cy="93" rx="7.5" ry="4" />
			</g>

			{#if m.umbrella}
				<line
					x1="80"
					y1="70"
					x2="68"
					y2="14"
					stroke="#334155"
					stroke-width="1.8"
					stroke-linecap="round"
				/>
				<path
					d="M40 14A28 13 0 0 1 96 14Q89 9.5 82 14Q75 9.5 68 14Q61 9.5 54 14Q47 9.5 40 14Z"
					fill="#facc15"
				/>
				<g stroke="#ca8a04" stroke-width=".8" stroke-linecap="round">
					<line x1="68" y1="1.5" x2="54" y2="13.5" />
					<line x1="68" y1="1.5" x2="68" y2="13.5" />
					<line x1="68" y1="1.5" x2="82" y2="13.5" />
				</g>
				<circle cx="68" cy="1.2" r="1.2" fill="#334155" />
			{/if}

			<g fill="#1e293b">
				{@render flipper(31, 56, 18)}
				<g class={wave ? 'rest' : ''}>{@render flipper(69, 56, restAngle)}</g>
				{#if wave}<g class="pose">{@render flipper(69, 56, -140)}</g>{/if}
				<ellipse cx="50" cy="62" rx="24" ry="32" />
			</g>

			<g fill="#f8fafc">
				<ellipse cx="50" cy="71" rx="16" ry="21" />
				<circle cx="43" cy="46" r="9.5" />
				<circle cx="57" cy="46" r="9.5" />
			</g>
			<g fill="#fb7185" fill-opacity=".4">
				<circle cx="37.5" cy="53.5" r="3" />
				<circle cx="62.5" cy="53.5" r="3" />
			</g>

			{#if m.sunglasses}
				<g fill="#0f172a">
					<rect x="35.5" y="41" width="12" height="8" rx="3" />
					<rect x="52.5" y="41" width="12" height="8" rx="3" />
				</g>
				<line x1="47.5" y1="43.5" x2="52.5" y2="43.5" stroke="#0f172a" stroke-width="1.5" />
				<g stroke="#fff" stroke-opacity=".6" stroke-width="1.1" stroke-linecap="round">
					<line x1="38" y1="43" x2="41" y2="42.5" />
					<line x1="55" y1="43" x2="58" y2="42.5" />
				</g>
			{:else if m.sleepy}
				<path
					d="M40.5 45.25a3.5 2.75 0 0 0 7 0M52.5 45.25a3.5 2.75 0 0 0 7 0"
					fill="none"
					stroke="#0f172a"
					stroke-width="1.6"
					stroke-linecap="round"
				/>
			{:else}
				<g class="rest">
					<g fill="#0f172a">
						<circle cx="44" cy="45" r="3.2" />
						<circle cx="56" cy="45" r="3.2" />
					</g>
					<g fill="#f8fafc">
						<circle cx="45" cy="44" r="1.1" />
						<circle cx="57" cy="44" r="1.1" />
					</g>
				</g>
				<path
					class="pose"
					d="M40.5 45.25a3.5 2.75 0 0 1 7 0M52.5 45.25a3.5 2.75 0 0 1 7 0"
					fill="none"
					stroke="#0f172a"
					stroke-width="1.6"
					stroke-linecap="round"
				/>
			{/if}

			{#if m.mask}
				<g stroke="#cbd5e1" stroke-width="1.2" stroke-linecap="round">
					<line x1="39.5" y1="50.5" x2="34.5" y2="46" />
					<line x1="60.5" y1="50.5" x2="65.5" y2="46" />
				</g>
				<rect x="39" y="48.5" width="22" height="10.5" rx="4" fill="#e0f2fe" />
				<g stroke="#93c5fd" stroke-width=".9" stroke-linecap="round">
					<line x1="42" y1="52" x2="58" y2="52" />
					<line x1="42" y1="55.5" x2="58" y2="55.5" />
				</g>
			{:else}
				<path d="M45.5 51h9L50 57z" fill="#f97316" />
			{/if}

			{#if m.beanie}
				<path d="M29 36a21 15 0 0 1 42 0z" fill="#ef4444" />
				<rect x="28" y="33" width="44" height="7" rx="3" fill="#b91c1c" />
				<circle cx="50" cy="20.5" r="4.5" fill="#f8fafc" />
			{/if}

			{#if m.sleepy}
				<g
					fill="none"
					stroke="#fff"
					stroke-opacity=".85"
					stroke-width="1.4"
					stroke-linecap="round"
					stroke-linejoin="round"
				>
					{#each ZS as [x, y, s], i (i)}
						<path d="M{x} {y}h{s}l{-s} {s}h{s}" class="z" style:animation-delay="{i * 0.5}s" />
					{/each}
				</g>
			{/if}
		</g>
	</g>
</svg>

<style>
	.penguin {
		display: block;
		border-radius: 1.25rem;
	}
	.bob {
		animation: bob 2s ease-in-out infinite alternate;
	}
	/* The pose takes the last 15 % of every 4 s, like mobile. */
	.rest {
		animation: rest 4s step-end infinite;
	}
	.pose {
		opacity: 0;
		animation: pose 4s step-end infinite;
	}
	.star {
		animation: twinkle 1.8s ease-in-out infinite alternate;
	}
	.drift {
		animation: drift 5s ease-in-out infinite alternate;
	}
	.fall {
		animation: fall 0.9s linear infinite;
	}
	.flake {
		animation: fall 3s linear infinite;
	}
	.bolt {
		animation: flash 4s step-end infinite;
	}
	.z {
		animation: z 3s ease-in-out infinite;
	}
	.halo {
		transform-origin: 82px 20px;
		animation: halo 3s ease-in-out infinite alternate;
	}
	@keyframes bob {
		to {
			transform: translateY(-2px);
		}
	}
	@keyframes rest {
		85% {
			opacity: 0;
		}
	}
	@keyframes pose {
		85% {
			opacity: 1;
		}
	}
	@keyframes twinkle {
		to {
			opacity: 0.35;
		}
	}
	@keyframes drift {
		to {
			transform: translateX(4px);
		}
	}
	@keyframes fall {
		from {
			transform: translateY(-12px);
			opacity: 0;
		}
		15% {
			opacity: 1;
		}
		to {
			transform: translateY(30px);
			opacity: 0;
		}
	}
	@keyframes flash {
		0% {
			fill-opacity: 0.75;
		}
		85% {
			fill-opacity: 1;
		}
		92% {
			fill-opacity: 0.75;
		}
	}
	@keyframes z {
		0%,
		100% {
			opacity: 0.35;
		}
		50% {
			opacity: 1;
		}
	}
	@keyframes halo {
		to {
			transform: scale(1.12);
		}
	}
	@media (prefers-reduced-motion: reduce) {
		* {
			animation: none !important;
		}
		.pose {
			opacity: 0;
		}
	}
</style>
