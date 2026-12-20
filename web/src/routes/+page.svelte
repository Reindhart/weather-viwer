<script lang="ts">
	import { onMount, tick } from 'svelte';
	import {
		Bell,
		ChevronDown,
		Eye,
		MapPin,
		Moon,
		SlidersHorizontal,
		Sun,
		SunMoon as SunMoonIcon
	} from '@lucide/svelte';
	import RadarMap from '#lib/RadarMap.svelte';
	import WeatherIcon from '#lib/WeatherIcon.svelte';
	import HourlyStrip from '#lib/HourlyStrip.svelte';
	import DailyChart from '#lib/DailyChart.svelte';
	import DayRanges from '#lib/DayRanges.svelte';
	import Gauges from '#lib/Gauges.svelte';
	import InfoButton from '#lib/InfoButton.svelte';
	import type { TopicId } from '#lib/glossary.ts';
	import Penguin from '#lib/Penguin.svelte';
	import SunMoon from '#lib/SunMoon.svelte';
	import NotificationsDialog from '#lib/NotificationsDialog.svelte';
	import UnitsDialog from '#lib/UnitsDialog.svelte';
	import {
		TEMP_UNITS,
		WIND_UNITS,
		deg,
		loadUnits,
		pressureText,
		t as toTemp,
		windText,
		windValue
	} from '#lib/units.ts';
	import {
		ensurePermission,
		loadConsent,
		loadSettings,
		pushKinds,
		saveConsent,
		send,
		stopPush,
		syncPushSoon
	} from '#lib/notify.ts';
	import PrivacyDrawer from '#lib/PrivacyDrawer.svelte';
	import { api } from '#lib/api.ts';
	import type { Forecast, WeatherResponse } from '#lib/forecast.ts';
	import {
		ALERT_ICONS,
		aqiLevel,
		extremeAlerts,
		healthAlerts,
		type HealthId,
		mascot,
		nearbyAlert,
		nowcast,
		rainAlert,
		sky,
		stormAlert,
		themeAt,
		umbrellaAlert,
		type Storm,
		uvIcon,
		uvLabel,
		windDir
	} from '#lib/weather.ts';

	type Tab = 'ahora' | 'horas' | 'dias' | 'sol' | 'radar';
	const TABS: [Tab, string][] = [
		['ahora', 'Ahora'],
		['horas', 'Por horas'],
		['dias', 'Por días'],
		['sol', 'Sol y luna'],
		['radar', 'Radar']
	];
	const DEFAULT = { lat: 20.7517, lon: -103.39, label: 'Guadalajara (predeterminada)' };
	const REFRESH_MS = 10 * 60_000;

	let tab = $state<Tab>('ahora');
	let place = $state(DEFAULT);
	let data = $state<WeatherResponse>();
	let error = $state('');
	let notify = $state(loadSettings());
	let units = $state(loadUnits());
	let unitsDialog: { open(): void };
	let storms = $state<Storm[]>([]);
	let notifications: { open(): void };
	// Keeps this browser's Web Push registration in step with the switches and a ~25 km cell (the exact
	// position never goes to it). Runs on every visit too, which tells the backend the browser is alive.
	const pushKey = $derived(
		JSON.stringify([
			pushKinds(notify),
			Math.round(place.lat * 4) / 4,
			Math.round(place.lon * 4) / 4,
			notify.km
		])
	);
	// Real-time (Web Push) notifications only with the privacy notice accepted; asked until answered.
	let consent = $state(loadConsent());
	let askConsent = $state(loadConsent() === null);
	let drawer: { focus(): void };
	$effect(() => {
		const [kinds, lat, lon, km] = JSON.parse(pushKey) as [string[], number, number, number];
		if (consent?.accepted) syncPushSoon(kinds, lat, lon, km);
	});

	async function decideRealtime(accepted: boolean): Promise<string | void> {
		if (accepted && !(await ensurePermission()))
			return 'El navegador bloqueó las notificaciones. Actívalas en los permisos del sitio y vuelve a intentarlo.';
		consent = saveConsent(accepted);
		if (!accepted) void stopPush();
	}
	async function setRealtime(on: boolean) {
		if (!on) {
			consent = saveConsent(false);
			void stopPush();
			return;
		}
		askConsent = true;
		await tick();
		drawer.focus();
	}

	async function load(p: typeof DEFAULT) {
		place = p;
		try {
			const [res, s] = await Promise.all([
				fetch(api(`/api/weather?lat=${p.lat}&lon=${p.lon}`)),
				loadStorms(p)
			]);
			if (!res.ok) throw new Error(await res.text());
			data = (await res.json()) as WeatherResponse;
			storms = s;
			error = '';
			void checkAlerts();
		} catch (e) {
			error = `No se pudo cargar el clima: ${(e as Error).message}`;
		}
	}

	async function checkAlerts() {
		if (notify.startEnd) {
			const msg = rainAlert(rain);
			if (msg) send(msg);
		}
		if (notify.umbrella) {
			const u = umbrellaAlert(f!.hourly, start, cur.time);
			if (u) send(u.text, { key: u.key, ttl: 86_400_000 });
		}
		if (notify.radius) {
			const res = await fetch(api(`/api/nearby?lat=${place.lat}&lon=${place.lon}&km=${notify.km}`));
			if (res.ok) {
				const n = (await res.json()) as { points: { bearing: number; mm: number }[]; km: number };
				const msg = nearbyAlert(n.points, n.km);
				if (msg) send(msg);
			}
		}
		// Each alert notifies once per 12 h (per day for forecast rules, per name for cyclones).
		const ttl = 12 * 3_600_000;
		if (notify.extreme)
			for (const a of alerts) send(`${a.title}, ${when(a.at)}. ${a.detail}`, { key: a.id, ttl });
		if (notify.storms) for (const s of storms) send(stormAlert(s), { key: `storm:${s.name}`, ttl });
		for (const a of health)
			if (notify.health[a.kind as HealthId])
				send(`${a.title}, ${when(a.at)}. ${a.detail}`, { key: `health:${a.id}`, ttl });
	}

	// Optional: without the cyclone provider the page keeps working with an empty list.
	async function loadStorms(p: typeof DEFAULT): Promise<Storm[]> {
		try {
			const res = await fetch(api(`/api/storms?lat=${p.lat}&lon=${p.lon}`));
			return res.ok ? ((await res.json()) as { storms: Storm[] }).storms : [];
		} catch {
			return [];
		}
	}

	// "2026-12-16T15:00" → "ahora" / "hoy 15:00" / "mañana 15:00", relative to the forecast's current time.
	function when(at: string) {
		const c = cur.time;
		if (at.slice(0, 13) === c.slice(0, 13)) return 'ahora';
		return `${at.slice(0, 10) === c.slice(0, 10) ? 'hoy' : 'mañana'} ${at.slice(11, 16)}`;
	}

	// 'auto' follows the clock (themeAt); the choice persists in localStorage, read by app.html too.
	type ThemeMode = 'auto' | 'light' | 'dark';
	const THEME_MODES: Record<ThemeMode, [label: string, next: ThemeMode]> = {
		auto: ['automático', 'light'],
		light: ['claro', 'dark'],
		dark: ['oscuro', 'auto']
	};
	const stored = localStorage.getItem('theme');
	let mode = $state<ThemeMode>(stored === 'light' || stored === 'dark' ? stored : 'auto');
	let clockTheme = $state(themeAt(new Date()));
	const theme = $derived(mode === 'auto' ? clockTheme : mode);
	$effect(() => {
		const root = document.documentElement;
		const dark = theme === 'dark';
		if (root.classList.contains('dark') === dark) return;
		const flip = () => void root.classList.toggle('dark', dark);
		// Cross-fade the whole page; browsers without View Transitions (or with reduced motion) switch at once.
		if (!document.startViewTransition || matchMedia('(prefers-reduced-motion: reduce)').matches)
			flip();
		else document.startViewTransition(flip);
	});

	function cycleTheme() {
		mode = THEME_MODES[mode][1];
		if (mode === 'auto') localStorage.removeItem('theme');
		else localStorage.setItem('theme', mode);
	}

	onMount(() => {
		const clock = setInterval(() => (clockTheme = themeAt(new Date())), 60_000);
		// The backend caches for 10 min, so refreshing faster would only return the same data.
		const refresh = setInterval(() => void load(place), REFRESH_MS);
		void (async () => {
			const perm = await navigator.permissions?.query({ name: 'geolocation' }).catch(() => null);
			// Without a granted permission the prompt can hang forever, so show the default meanwhile.
			if (perm?.state !== 'granted') void load(DEFAULT);
			navigator.geolocation?.getCurrentPosition(
				(pos) =>
					void load({
						lat: +pos.coords.latitude.toFixed(4),
						lon: +pos.coords.longitude.toFixed(4),
						label: 'Mi ubicación'
					}),
				() => !data && void load(DEFAULT)
			);
		})();
		return () => {
			clearInterval(clock);
			clearInterval(refresh);
		};
	});

	const f = $derived(data?.forecast);
	// shortcut: typed as present; every use sits behind the `!f` guard or an `f ?` check, revisit with a loaded-state type.
	const cur = $derived(f?.current as Forecast['current']);
	const aq = $derived(data?.air_quality?.current);
	const now = $derived(cur ? sky(cur.weather_code, !!cur.is_day) : null);

	const hours = $derived.by(() => {
		if (!f) return [];
		const h = f.hourly;
		const start = Math.max(
			0,
			h.time.findIndex((t) => t.slice(0, 13) === cur.time.slice(0, 13))
		);
		return h.time.slice(start, start + 24).map((t, k) => {
			const i = start + k;
			return {
				time: k === 0 ? 'Ahora' : t.slice(11, 16),
				temp: toTemp(units, h.temperature_2m[i]),
				feels: toTemp(units, h.apparent_temperature[i]),
				prob: h.precipitation_probability[i],
				humidity: h.relative_humidity_2m[i],
				precip: h.precipitation[i],
				sky: sky(h.weather_code[i], !!h.is_day[i]),
				visibility: h.visibility[i] / 1000,
				pressure: pressureText(units, h.pressure_msl[i]),
				windDeg: h.wind_direction_10m[i],
				windSpeed: windValue(units, h.wind_speed_10m[i]),
				wind: `${windDir(h.wind_direction_10m[i])} ${windText(units, h.wind_speed_10m[i])}`,
				gusts: windText(units, h.wind_gusts_10m[i]),
				uv: h.uv_index[i],
				dew: toTemp(units, h.dew_point_2m[i])
			};
		});
	});

	const days = $derived(
		f
			? f.daily.time.map((t, i) => {
					const d = f.daily;
					const date = new Date(`${t}T12:00`);
					return {
						name:
							i === 0
								? 'Hoy'
								: date.toLocaleDateString('es-MX', { weekday: 'short' }).replace('.', ''),
						date: date.toLocaleDateString('es-MX', { day: '2-digit', month: '2-digit' }),
						sky: sky(d.weather_code[i]),
						night: sky(d.weather_code[i], false),
						max: toTemp(units, d.temperature_2m_max[i]),
						min: toTemp(units, d.temperature_2m_min[i]),
						prob: d.precipitation_probability_max[i],
						humidity: Math.round(d.relative_humidity_2m_mean[i]),
						precip: d.precipitation_sum[i],
						wind: `${windDir(d.wind_direction_10m_dominant[i])} ${windText(units, d.wind_speed_10m_max[i])}`,
						gusts: windText(units, d.wind_gusts_10m_max[i]),
						uv: d.uv_index_max[i],
						sunrise: d.sunrise[i].slice(11, 16),
						sunset: d.sunset[i].slice(11, 16)
					};
				})
			: []
	);

	const rain = $derived(
		f ? nowcast(f.minutely_15.time, f.minutely_15.precipitation, cur.time) : null
	);
	// First hourly slot of the current hour.
	const start = $derived(
		f
			? Math.max(
					0,
					f.hourly.time.findIndex((t) => t.slice(0, 13) === cur.time.slice(0, 13))
				)
			: 0
	);
	const alerts = $derived(f ? extremeAlerts(f.hourly, start) : []);
	const health = $derived(f ? healthAlerts(f.hourly, start, aq?.us_aqi ?? null) : []);
	const AQI_MAX = 300;

	const penguin = $derived(
		cur ? mascot(cur.weather_code, !!cur.is_day, cur.temperature_2m, aq?.us_aqi) : null
	);
	const gauges = $derived.by(() => {
		if (!f) return null;
		const start = Math.max(
			0,
			f.hourly.time.findIndex((t) => t.slice(0, 13) === cur.time.slice(0, 13))
		);
		return {
			uv: cur.uv_index,
			humidity: cur.relative_humidity_2m,
			dew: cur.dew_point_2m,
			feels: cur.apparent_temperature,
			temp: cur.temperature_2m,
			windKmh: cur.wind_speed_10m,
			gustsKmh: cur.wind_gusts_10m,
			windDeg: cur.wind_direction_10m,
			pressure: cur.pressure_msl,
			pressureIn3h: f.hourly.pressure_msl[start + 3] ?? null,
			sunrise: days[0].sunrise,
			sunset: days[0].sunset,
			nowMin: +cur.time.slice(11, 13) * 60 + +cur.time.slice(14, 16)
		};
	});
</script>

<svelte:head>
	<title>{cur ? `${deg(units, cur.temperature_2m)} · ${now?.label}` : 'Clima'}</title>
</svelte:head>

<!-- Tile for the detail grids (por horas / por días). -->
{#snippet stat(icon: string, label: string, value: string)}
	<div class="flex flex-col items-center gap-1 bg-surface/40 px-2 py-3 text-center">
		{#if icon === 'eye'}<Eye size={28} class="my-1.5 text-sky-500" />{:else}<WeatherIcon
				name={icon}
				class="size-10"
			/>{/if}
		<span class="text-xs text-fg/60">{label}</span>
		<span class="text-sm font-medium">{value}</span>
	</div>
{/snippet}

<!-- Row for "Condiciones actuales": round icon badge + label + value. -->
{#snippet cond(icon: string, label: string, value: string, topic: TopicId, reading: number)}
	<div class="flex items-center gap-3">
		<span class="grid size-11 shrink-0 place-items-center rounded-full bg-fg/5">
			{#if icon === 'eye'}<Eye size={22} class="text-sky-500" />{:else}<WeatherIcon
					name={icon}
					class="size-9"
				/>{/if}
		</span>
		<span class="min-w-0">
			<span class="flex items-center gap-0.5 text-xs text-fg/60">
				{label}<InfoButton {topic} value={reading} small />
			</span>
			<span class="block font-medium">{value}</span>
		</span>
	</div>
{/snippet}

<div
	class="min-h-dvh bg-linear-to-b from-sky-300 via-sky-100 to-slate-50 text-fg dark:from-[#0b1d45] dark:via-[#06122e] dark:to-[#020617]"
>
	<header class="sticky top-0 z-20 border-b border-fg/10 bg-surface/60 backdrop-blur-md">
		<div class="mx-auto flex max-w-7xl items-center justify-between gap-3 px-4 pt-3 pb-2">
			<div class="min-w-0">
				<p class="flex items-center gap-1 truncate font-medium">
					<MapPin size={16} class="shrink-0 text-red-500" />{data?.place ?? place.label}
				</p>
				<p class="text-xs text-fg/50">{place.lat}, {place.lon}{f ? ` · ${f.timezone}` : ''}</p>
			</div>
			<div class="flex shrink-0 items-center gap-2 text-sm text-fg/80">
				{#if cur && now}
					<WeatherIcon name={now.icon} label={now.label} class="size-8" />
					<span>{toTemp(units, cur.temperature_2m)}{TEMP_UNITS[units.temp]}</span>
				{/if}
				<button
					class="grid size-9 place-items-center rounded-full hover:bg-fg/10"
					onclick={cycleTheme}
					aria-label="Tema: {THEME_MODES[mode][0]}"
					title="Tema: {THEME_MODES[mode][0]}"
				>
					{#if mode === 'light'}<Sun size={18} />{:else if mode === 'dark'}<Moon
							size={18}
						/>{:else}<SunMoonIcon size={18} />{/if}
				</button>
				<button
					class="grid size-9 place-items-center rounded-full hover:bg-fg/10"
					onclick={() => unitsDialog.open()}
					aria-label="Unidades"
					title="Unidades"
				>
					<SlidersHorizontal size={18} />
				</button>
				<button
					class="relative grid size-9 place-items-center rounded-full hover:bg-fg/10"
					onclick={() => notifications.open()}
					aria-label="Notificaciones"
				>
					<Bell size={18} />
					{#if notify.startEnd || notify.umbrella || notify.radius || notify.extreme || notify.storms || Object.values(notify.health).some(Boolean)}<span
							class="absolute top-1.5 right-1.5 size-2 rounded-full bg-sky-500"
						></span>{/if}
				</button>
			</div>
		</div>
		<div
			class="mx-auto flex max-w-7xl scrollbar-none gap-1 overflow-x-auto px-4 pb-2"
			role="tablist"
			aria-label="Secciones"
		>
			{#each TABS as [id, label] (id)}
				<button
					role="tab"
					aria-selected={tab === id}
					onclick={() => (tab = id)}
					class="rounded-full px-4 py-1.5 text-sm whitespace-nowrap transition {tab === id
						? 'bg-fg/20 font-medium'
						: 'text-fg/70 hover:bg-fg/10'} {id === 'radar' ? 'lg:hidden' : ''}"
				>
					{label}
				</button>
			{/each}
		</div>
	</header>

	<main class="mx-auto max-w-7xl gap-6 p-4 lg:grid lg:grid-cols-[minmax(0,1fr)_minmax(0,1.15fr)]">
		<section class="space-y-4 {tab === 'radar' ? 'hidden lg:block' : ''}">
			{#if error}
				<div class="card border-red-400/40 bg-red-500/20" role="alert">{error}</div>
			{:else if !f}
				<div class="card animate-pulse text-fg/60">Cargando pronóstico…</div>
			{:else if tab === 'ahora' || tab === 'radar'}
				{#if alerts.length || storms.length}
					<div class="card border-red-400/50 bg-red-500/15" role="alert">
						<h2 class="card-title">Clima extremo</h2>
						<ul class="divide-y divide-fg/10">
							{#each storms as s (s.name)}
								<li class="flex items-center gap-3 py-2">
									<WeatherIcon name={ALERT_ICONS.cyclone} class="size-10 shrink-0" />
									<p class="font-medium">{stormAlert(s)}</p>
								</li>
							{/each}
							{#each alerts as a (a.id)}
								<li class="flex items-center gap-3 py-2">
									<WeatherIcon name={ALERT_ICONS[a.kind]} class="size-10 shrink-0" />
									<div>
										<p class="font-medium">{a.title} · {when(a.at)}</p>
										<p class="text-sm text-fg/70">{a.detail}</p>
									</div>
								</li>
							{/each}
						</ul>
						<p class="mt-1 text-xs text-fg/50">
							Estimado con el pronóstico, no es un aviso oficial.
						</p>
					</div>
				{/if}
				<!-- Nowcasting: the project's key feature, so it goes first. -->
				<div
					class="card flex items-center gap-3 {rain ? 'border-amber-400/50 bg-amber-500/20' : ''}"
					role="status"
				>
					<WeatherIcon name={rain ? 'raindrops' : 'umbrella'} class="size-12" />
					<div>
						{#if rain}
							<p class="font-semibold">
								{rain.inMinutes === 0
									? `Lluvia ${rain.intensity} ahora`
									: `Lluvia ${rain.intensity} en ~${rain.inMinutes} min`}
							</p>
							<p class="text-sm text-fg/70">
								Duración estimada ~{rain.durationMinutes} min · máx. {rain.peakMmH.toFixed(1)} mm/h
							</p>
						{:else}
							<p class="font-semibold">Sin lluvia prevista en las próximas 3 horas</p>
							<p class="text-sm text-fg/60">Alerta de precipitación cada 15 min</p>
						{/if}
					</div>
				</div>

				<div class="card">
					<div class="flex justify-between text-sm text-fg/70">
						<span>Tiempo actual</span><span>{cur.time.slice(11, 16)}</span>
					</div>
					<div class="flex items-center justify-around py-2">
						<div class="text-center">
							<Penguin m={penguin!} class="size-36 shadow-lg shadow-black/10" />
							<p class="mt-2 text-lg">{now!.label}</p>
						</div>
						<div class="text-center">
							<p class="text-7xl font-light">
								{toTemp(units, cur.temperature_2m)}<span class="align-top text-3xl">
									{TEMP_UNITS[units.temp]}
								</span>
							</p>
							<p class="mt-2 text-lg">
								<span class="text-amber-600 dark:text-amber-400">↑ {days[0].max}°</span>
								<span class="text-indigo-600 dark:text-indigo-300">↓ {days[0].min}°</span>
							</p>
							{#if aq}
								{@const lvl = aqiLevel(aq.us_aqi)}
								<p
									class="mt-3 inline-flex items-center gap-1.5 rounded-full bg-fg/10 px-3 py-1 text-sm"
								>
									<span class="size-2 rounded-full" style:background={lvl.color}></span>
									ICA {aq.us_aqi} · {lvl.label}
								</p>
							{/if}
						</div>
					</div>
					<p class="text-center text-sm text-fg/70">
						Sensación térmica {deg(units, cur.apparent_temperature)}
					</p>
				</div>

				<div class="card">
					<h2 class="card-title">Próximas 24 horas</h2>
					<HourlyStrip {hours} windUnit={WIND_UNITS[units.wind]} />
				</div>

				<div class="card">
					<h2 class="card-title">Pronóstico de 5 días</h2>
					<DayRanges days={days.slice(0, 5)} now={toTemp(units, cur.temperature_2m)} />
					<button
						class="mt-2 ml-auto block rounded-full px-3 py-1.5 text-sm font-medium text-sky-700 hover:bg-fg/10 dark:text-sky-300"
						onclick={() => (tab = 'dias')}
					>
						Ver los {days.length} días
					</button>
				</div>

				{#if gauges}<Gauges g={gauges} u={units} />{/if}

				<div class="card">
					<h2 class="card-title">Más condiciones</h2>
					<div class="grid grid-cols-2 gap-x-4 gap-y-4">
						{@render cond('cloudy', 'Nubosidad', `${cur.cloud_cover}%`, 'clouds', cur.cloud_cover)}
						{@render cond(
							'eye',
							'Visibilidad',
							`${(cur.visibility / 1000).toFixed(0)} km`,
							'visibility',
							cur.visibility / 1000
						)}
						{@render cond(
							'raindrop',
							'Precipitación (últimos 15 min)',
							`${cur.precipitation} mm`,
							'precipitation',
							cur.precipitation
						)}
						{@render cond(
							'thermometer-colder',
							'Punto de rocío',
							deg(units, cur.dew_point_2m),
							'dew',
							cur.dew_point_2m
						)}
					</div>
				</div>

				{#if aq}
					{@const lvl = aqiLevel(aq.us_aqi)}
					<div class="card">
						<div class="flex items-start justify-between gap-2">
							<h2 class="card-title">Calidad del aire</h2>
							<InfoButton topic="aqi" value={aq.us_aqi} />
						</div>
						<div class="flex flex-wrap items-center justify-around gap-4">
							<svg
								viewBox="0 0 120 120"
								class="size-36"
								role="img"
								aria-label="ICA {aq.us_aqi}, {lvl.label}"
							>
								<circle
									cx="60"
									cy="60"
									r="50"
									fill="none"
									stroke="currentColor"
									stroke-opacity=".15"
									stroke-width="10"
								/>
								<circle
									cx="60"
									cy="60"
									r="50"
									fill="none"
									stroke={lvl.color}
									stroke-width="10"
									stroke-linecap="round"
									pathLength="100"
									stroke-dasharray="{Math.min(aq.us_aqi / AQI_MAX, 1) * 100} 100"
									transform="rotate(-90 60 60)"
								/>
								<text x="60" y="58" text-anchor="middle" class="fill-fg text-3xl">{aq.us_aqi}</text>
								<text x="60" y="78" text-anchor="middle" class="fill-fg/60 text-[9px]">
									ICA (EE. UU.)
								</text>
							</svg>
							<div class="space-y-1 text-sm">
								<p class="flex items-center gap-1 font-semibold" style:color={lvl.color}>
									<WeatherIcon name="smoke-particles" class="size-7" />{lvl.label}
								</p>
								<p>PM2.5 <b>{aq.pm2_5}</b> µg/m³</p>
								<p>PM10 <b>{aq.pm10}</b> µg/m³</p>
								<p>Ozono <b>{aq.ozone}</b> µg/m³</p>
								<p>NO₂ <b>{aq.nitrogen_dioxide}</b> µg/m³</p>
							</div>
						</div>
					</div>
				{/if}
			{:else if tab === 'horas'}
				{#each hours as h (h.time)}
					<details class="card">
						<summary class="flex items-center gap-3">
							<span class="w-12 text-sm">{h.time}</span>
							<span class="w-10 text-lg font-medium">{h.temp}°</span>
							<WeatherIcon name={h.sky.icon} class="size-9" />
							<span class="flex-1 truncate text-sm">{h.sky.label}</span>
							<span
								class="flex items-center text-sm {h.prob > 0
									? 'text-sky-700 dark:text-sky-300'
									: 'text-fg/40'}"
								title="Probabilidad de lluvia"
							>
								<WeatherIcon name="raindrop" class="size-6" />{h.prob}%
							</span>
							<ChevronDown size={18} class="chevron text-fg/60 transition" />
						</summary>
						<div class="stats mt-4">
							{@render stat('thermometer', 'Sensación', `${h.feels}°`)}
							{@render stat('eye', 'Visibilidad', `${h.visibility.toFixed(0)} km`)}
							{@render stat('barometer', 'Presión', h.pressure)}
							{@render stat('wind', 'Viento', h.wind)}
							{@render stat('windsock', 'Ráfagas', h.gusts)}
							{@render stat(uvIcon(h.uv), 'Índice UV', `${h.uv.toFixed(0)} ${uvLabel(h.uv)}`)}
							{@render stat('humidity', 'Humedad', `${h.humidity}%`)}
							{@render stat('thermometer-colder', 'Punto de rocío', `${h.dew}°`)}
							{@render stat('raindrop', 'Precipitación', `${h.precip} mm`)}
						</div>
					</details>
				{/each}
			{:else if tab === 'dias'}
				<div class="card">
					<h2 class="card-title">Máximas y mínimas</h2>
					<DailyChart {days} />
				</div>
				{#each days as d, i (d.date)}
					<details class="card" open={i === 0}>
						<summary class="flex items-center gap-3">
							<span class="w-14 text-sm leading-tight capitalize">
								{d.name}<br /><span class="text-fg/60">{d.date}</span>
							</span>
							<WeatherIcon name={d.sky.icon} class="size-10" />
							<span class="flex-1 text-sm">{d.sky.label}</span>
							<span class="font-medium">{d.max}°/{d.min}°</span>
							<span
								class="flex items-center text-sm {d.prob > 0
									? 'text-sky-700 dark:text-sky-300'
									: 'text-fg/40'}"
								title="Probabilidad de lluvia"
							>
								<WeatherIcon name="raindrop" class="size-6" />{d.prob}%
							</span>
							<ChevronDown size={18} class="chevron text-fg/60 transition" />
						</summary>
						<div class="stats mt-4">
							{@render stat('raindrop', 'Precipitación', `${d.precip} mm`)}
							{@render stat('humidity', 'Humedad media', `${d.humidity}%`)}
							{@render stat('wind', 'Viento máx.', d.wind)}
							{@render stat('windsock', 'Ráfagas', d.gusts)}
							{@render stat(uvIcon(d.uv), 'UV máx.', `${d.uv.toFixed(0)} ${uvLabel(d.uv)}`)}
							{@render stat('umbrella', 'Prob. de lluvia', `${d.prob}%`)}
							{@render stat('sunrise', 'Amanecer', d.sunrise)}
							{@render stat('sunset', 'Atardecer', d.sunset)}
						</div>
					</details>
				{/each}
			{:else if tab === 'sol'}
				<SunMoon lat={place.lat} lon={place.lon} timezone={f.timezone} />
			{/if}
		</section>

		<aside
			class="h-[calc(100dvh-8rem)] lg:sticky lg:top-28 lg:block {tab === 'radar'
				? 'block'
				: 'hidden'}"
			aria-label="Radar de precipitación"
		>
			{#key place}<RadarMap lat={place.lat} lon={place.lon} {theme} />{/key}
		</aside>
	</main>

	<footer class="px-4 pb-6 text-center text-xs text-fg/50">
		Datos: <a class="underline" href="https://open-meteo.com/">Open-Meteo</a> (CC BY 4.0) · Radar:
		<a class="underline" href="https://www.rainviewer.com/">RainViewer</a> · Satélite: NASA GIBS / NOAA
		GOES · Capas: OpenWeather (CC BY-SA 4.0) · Mapa: OpenFreeMap · © OpenMapTiles · © colaboradores de
		OpenStreetMap · Iconos: Meteocons, Lucide
	</footer>
</div>

<UnitsDialog bind:this={unitsDialog} bind:units />
<NotificationsDialog
	bind:this={notifications}
	bind:settings={notify}
	realtime={!!consent?.accepted}
	onRealtime={(on: boolean) => void setRealtime(on)}
/>
<PrivacyDrawer bind:this={drawer} bind:open={askConsent} onDecide={decideRealtime} />
