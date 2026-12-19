// Pure helpers over Open-Meteo data. No DOM, so they can be ported 1:1 to Kotlin/Rust.

// WMO code → [label, Meteocons icon (day variant)]. Night variant is derived by swapping "-day" for "-night".
const WMO: Record<number, [string, string]> = {
	0: ['Despejado', 'clear-day'],
	1: ['Mayormente despejado', 'partly-cloudy-day'],
	2: ['Parcialmente nublado', 'overcast-day'],
	3: ['Nublado', 'cloudy'],
	45: ['Niebla', 'fog-day'],
	48: ['Niebla con escarcha', 'fog-day'],
	51: ['Llovizna ligera', 'partly-cloudy-day-drizzle'],
	53: ['Llovizna', 'drizzle'],
	55: ['Llovizna intensa', 'drizzle'],
	56: ['Llovizna helada', 'sleet'],
	57: ['Llovizna helada intensa', 'sleet'],
	61: ['Lluvia ligera', 'partly-cloudy-day-rain'],
	63: ['Lluvia', 'rain'],
	65: ['Lluvia fuerte', 'rain'],
	66: ['Lluvia helada', 'sleet'],
	67: ['Lluvia helada fuerte', 'sleet'],
	71: ['Nevada ligera', 'partly-cloudy-day-snow'],
	73: ['Nevada', 'snow'],
	75: ['Nevada fuerte', 'snow'],
	77: ['Granizo fino', 'hail'],
	80: ['Chubascos ligeros', 'partly-cloudy-day-rain'],
	81: ['Chubascos', 'rain'],
	82: ['Chubascos violentos', 'thunderstorms-rain'],
	85: ['Chubascos de nieve', 'partly-cloudy-day-snow'],
	86: ['Chubascos de nieve fuertes', 'snow'],
	95: ['Tormenta', 'thunderstorms-day'],
	96: ['Tormenta con granizo', 'hail'],
	99: ['Tormenta con granizo fuerte', 'hail']
};

export function sky(code: number, isDay = true) {
	const [label, icon] = WMO[code] ?? ['—', 'not-available'];
	return { label, icon: isDay ? icon : icon.replace('-day', '-night') };
}

const DIRS = [
	'N',
	'NNE',
	'NE',
	'ENE',
	'E',
	'ESE',
	'SE',
	'SSE',
	'S',
	'SSO',
	'SO',
	'OSO',
	'O',
	'ONO',
	'NO',
	'NNO'
];
export const windDir = (deg: number) => DIRS[Math.round(deg / 22.5) % 16];

export function uvLabel(uv: number) {
	if (uv < 3) return 'Bajo';
	if (uv < 6) return 'Moderado';
	if (uv < 8) return 'Alto';
	if (uv < 11) return 'Muy alto';
	return 'Extremo';
}
export const uvIcon = (uv: number) =>
	uv < 0.5 ? 'uv-index' : `uv-index-${Math.min(11, Math.round(uv))}`;

// US AQI scale.
export function aqiLevel(aqi: number) {
	if (aqi <= 50) return { label: 'Bueno', color: '#4ade80' };
	if (aqi <= 100) return { label: 'Moderado', color: '#facc15' };
	if (aqi <= 150) return { label: 'Dañino para grupos sensibles', color: '#fb923c' };
	if (aqi <= 200) return { label: 'Dañino', color: '#f87171' };
	if (aqi <= 300) return { label: 'Muy dañino', color: '#c084fc' };
	return { label: 'Peligroso', color: '#9f1239' };
}

// Moon phase ids from the backend (/api/astro, Solunatus) → [Spanish label, Meteocons icon].
export const MOON_PHASES: Record<string, [string, string]> = {
	new_moon: ['Luna nueva', 'moon-new'],
	waxing_crescent: ['Luna creciente', 'moon-waxing-crescent'],
	first_quarter: ['Cuarto creciente', 'moon-first-quarter'],
	waxing_gibbous: ['Gibosa creciente', 'moon-waxing-gibbous'],
	full_moon: ['Luna llena', 'moon-full'],
	waning_gibbous: ['Gibosa menguante', 'moon-waning-gibbous'],
	last_quarter: ['Cuarto menguante', 'moon-last-quarter'],
	waning_crescent: ['Luna menguante', 'moon-waning-crescent']
};
// Light from 07:00 to 18:29 system time. Keep in sync with the inline script in app.html.
export function themeAt(d: Date): 'light' | 'dark' {
	const m = d.getHours() * 60 + d.getMinutes();
	return m >= 7 * 60 && m < 18 * 60 + 30 ? 'light' : 'dark';
}

export type Nowcast = {
	inMinutes: number;
	durationMinutes: number;
	peakMmH: number;
	intensity: string;
} | null;

// Finds the next rain episode in 15-minute precipitation slots (mm per slot).
export function nowcast(times: string[], mm: number[], now: string): Nowcast {
	const start = Math.max(
		0,
		times.findIndex((t) => t >= now.slice(0, 16))
	);
	const slots = mm.slice(start);
	const first = slots.findIndex((v) => v >= 0.1);
	if (first < 0) return null;
	let end = first;
	while (end < slots.length && slots[end] >= 0.1) end++;
	const peakMmH = Math.max(...slots.slice(first, end)) * 4;
	const intensity = peakMmH < 2.5 ? 'ligera' : peakMmH < 7.6 ? 'moderada' : 'fuerte';
	return { inMinutes: first * 15, durationMinutes: (end - first) * 15, peakMmH, intensity };
}

// Notification text for rain start/end at the user's location (only within the next hour).
export function rainAlert(nc: Nowcast): string | null {
	if (!nc) return null;
	if (nc.inMinutes === 0)
		return `Está lloviendo (${nc.intensity}). Debería terminar en ~${nc.durationMinutes} min.`;
	if (nc.inMinutes <= 60)
		return `Lluvia ${nc.intensity} en ~${nc.inMinutes} min, durante ~${nc.durationMinutes} min.`;
	return null;
}

// "Take an umbrella": first of the next 12 hours (from `start`) with a ≥ 50 % chance of ≥ 0.2 mm, keyed per
// rain day so it goes out once. `now` is the forecast's current time. Same rule in every port (alerts.rs).
export function umbrellaAlert(
	h: { time: string[]; precipitation_probability: number[]; precipitation: number[] },
	start: number,
	now: string
): { key: string; text: string } | null {
	const i = nextHours(h, start, 12).find(
		(i) => h.precipitation_probability[i] >= 50 && h.precipitation[i] >= 0.2
	);
	if (i === undefined) return null;
	const at = h.time[i];
	const chance = Math.round(h.precipitation_probability[i]);
	const text =
		at.slice(0, 13) === now.slice(0, 13)
			? `Lleva paraguas: es probable que llueva en tu zona en esta hora (${chance} %).`
			: `Lleva paraguas: es probable que llueva en tu zona ${at.slice(0, 10) === now.slice(0, 10) ? 'hoy' : 'mañana'} hacia las ${at.slice(11, 16)} (${chance} %).`;
	return { key: `umbrella@${at.slice(0, 10)}`, text };
}

export type Hourly = {
	time: string[];
	temperature_2m: number[];
	apparent_temperature: number[];
	precipitation: number[];
	weather_code: number[];
	wind_gusts_10m: number[];
	uv_index: number[];
};
export type ExtremeAlert = { kind: string; id: string; title: string; detail: string; at: string };
// Alert kind → Meteocons icon.
export const ALERT_ICONS: Record<string, string> = {
	hail: 'hail',
	storm: 'thunderstorms',
	rain: 'rain',
	wind: 'wind',
	heat: 'thermometer-warmer',
	frost: 'thermometer-colder',
	uv: 'uv-index-11',
	cyclone: 'hurricane'
};

// A threshold rule over the hours `idx`: reports its first hour and its worst value, or nothing.
function rulesOver(time: string[], idx: number[]) {
	return (
		id: string,
		title: string,
		hit: (i: number) => boolean,
		detail: (worst: number) => string,
		value: (i: number) => number,
		pick = Math.max
	): ExtremeAlert[] => {
		const hits = idx.filter(hit);
		if (!hits.length) return [];
		const at = time[hits[0]];
		return [
			{
				kind: id,
				id: `${id}@${at.slice(0, 10)}`,
				title,
				detail: detail(pick(...hits.map(value))),
				at
			}
		];
	};
}
const nextHours = (h: { time: string[] }, start: number, hours: number) =>
	[...Array(hours).keys()].map((k) => start + k).filter((i) => i < h.time.length);

// Extreme-weather thresholds over the next `hours` of forecast, starting at index `start`.
// Each rule reports its first hour and its worst value. Derived from the model, not an official warning.
export function extremeAlerts(h: Hourly, start: number, hours = 24): ExtremeAlert[] {
	const rule = rulesOver(h.time, nextHours(h, start, hours));
	const code = (i: number) => h.weather_code[i];
	const hail = rule(
		'hail',
		'Tormenta con granizo',
		(i) => code(i) === 96 || code(i) === 99,
		() => 'Posible granizo y actividad eléctrica.',
		code
	);
	return [
		...hail,
		...(hail.length
			? []
			: rule(
					'storm',
					'Tormenta eléctrica',
					(i) => code(i) === 95,
					() => 'Rayos y lluvia fuerte posibles.',
					code
				)),
		...rule(
			'rain',
			'Lluvia intensa',
			(i) => h.precipitation[i] >= 15,
			(v) => `Hasta ${Math.round(v)} mm en una hora.`,
			(i) => h.precipitation[i]
		),
		...rule(
			'wind',
			'Rachas fuertes',
			(i) => h.wind_gusts_10m[i] >= 70,
			(v) => `Rachas de hasta ${Math.round(v)} km/h.`,
			(i) => h.wind_gusts_10m[i]
		),
		...rule(
			'heat',
			'Calor extremo',
			(i) => h.apparent_temperature[i] >= 40,
			(v) => `Sensación térmica de hasta ${Math.round(v)}°C.`,
			(i) => h.apparent_temperature[i]
		),
		...rule(
			'frost',
			'Helada',
			(i) => h.temperature_2m[i] <= 0,
			(v) => `Temperatura de hasta ${Math.round(v)}°C.`,
			(i) => h.temperature_2m[i],
			Math.min
		),
		...rule(
			'uv',
			'Radiación UV extrema',
			(i) => h.uv_index[i] >= 11,
			(v) => `Índice UV de hasta ${Math.round(v)}. Evita el sol al mediodía.`,
			(i) => h.uv_index[i]
		)
	];
}

// Health indicators the user can be warned about, one switch each (same order and ids in every port).
export const HEALTH_IDS = ['uv', 'wind', 'visibility', 'rain', 'dew', 'humidity', 'air'] as const;
export type HealthId = (typeof HEALTH_IDS)[number];
// Settings switch for each: [title, when it fires].
export const HEALTH_LABELS: Record<HealthId, [string, string]> = {
	uv: ['Índice UV muy alto', 'UV de 8 o más: la piel sin protección se quema en minutos.'],
	wind: ['Viento muy fuerte', 'Viento sostenido de 50 km/h o más.'],
	visibility: ['Baja visibilidad', 'Niebla con menos de 1 km de visibilidad.'],
	rain: ['Precipitación fuerte', '10 mm o más de lluvia en una hora.'],
	dew: ['Bochorno opresivo', 'Punto de rocío de 24 °C o más.'],
	humidity: ['Humedad muy alta', 'Más de 80 % de humedad relativa.'],
	air: ['Mala calidad del aire', 'Índice de calidad del aire mayor a 100.']
};
export type HealthHourly = Hourly & {
	wind_speed_10m: number[];
	visibility: number[]; // m
	dew_point_2m: number[];
	relative_humidity_2m: number[];
};

// Unhealthy ranges over the next `hours`, on the glossary's bands: UV "Muy alto", wind "Muy fuerte",
// visibility "Niebla", rain "Fuerte", dew point "Opresivo", humidity "Muy húmedo", air from "Dañino para
// grupos sensibles" (current value only: the backend has no air forecast).
export function healthAlerts(
	h: HealthHourly,
	start: number,
	aqi: number | null,
	hours = 24
): ExtremeAlert[] {
	const rule = rulesOver(h.time, nextHours(h, start, hours));
	const byId: Record<HealthId, () => ExtremeAlert[]> = {
		uv: () =>
			rule(
				'uv',
				'Índice UV muy alto',
				(i) => h.uv_index[i] >= 8,
				(v) => `Hasta ${Math.round(v)}. Usa protector solar y evita el sol de 11 a 16 h.`,
				(i) => h.uv_index[i]
			),
		wind: () =>
			rule(
				'wind',
				'Viento muy fuerte',
				(i) => h.wind_speed_10m[i] >= 50,
				(v) => `Viento sostenido de hasta ${Math.round(v)} km/h.`,
				(i) => h.wind_speed_10m[i]
			),
		visibility: () =>
			rule(
				'visibility',
				'Baja visibilidad',
				(i) => h.visibility[i] < 1000,
				(v) =>
					`Niebla: se ve a menos de ${Math.max(50, Math.round(v / 50) * 50)} m. Maneja con precaución.`,
				(i) => h.visibility[i],
				Math.min
			),
		rain: () =>
			rule(
				'rain',
				'Precipitación fuerte',
				(i) => h.precipitation[i] >= 10,
				(v) => `Hasta ${Math.round(v)} mm en una hora; posibles encharcamientos.`,
				(i) => h.precipitation[i]
			),
		dew: () =>
			rule(
				'dew',
				'Bochorno opresivo',
				(i) => h.dew_point_2m[i] >= 24,
				(v) => `Punto de rocío de hasta ${Math.round(v)}°C: hidrátate y evita esfuerzos.`,
				(i) => h.dew_point_2m[i]
			),
		humidity: () =>
			rule(
				'humidity',
				'Humedad muy alta',
				(i) => h.relative_humidity_2m[i] > 80,
				(v) => `Hasta ${Math.round(v)} %. Puede sentirse bochorno y formarse niebla.`,
				(i) => h.relative_humidity_2m[i]
			),
		air: () => {
			if (aqi == null || aqi <= 100) return [];
			const at = h.time[start];
			return [
				{
					kind: 'air',
					id: `air@${at.slice(0, 10)}`,
					title: 'Mala calidad del aire',
					detail: `ICA ${Math.round(aqi)}, ${aqiLevel(aqi).label.toLowerCase()}. Reduce la actividad al aire libre, sobre todo si eres sensible.`,
					at
				}
			];
		}
	};
	return HEALTH_IDS.flatMap((id) => byId[id]());
}

// Saffir-Simpson class from maximum sustained wind (km/h).
export function cycloneClass(windKmh: number): string {
	if (windKmh < 63) return 'Depresión tropical';
	if (windKmh < 119) return 'Tormenta tropical';
	const cat = [154, 178, 209, 252].filter((t) => windKmh >= t).length + 1;
	return `Huracán categoría ${cat}`;
}

export type Storm = { name: string | null; alert: string; wind_kmh: number | null; km: number };
export const stormAlert = (s: Storm) =>
	`${s.wind_kmh ? cycloneClass(s.wind_kmh) : 'Ciclón tropical'} ${s.name ?? ''} a ${s.km} km de tu ubicación.`.replace(
		/\s+/g,
		' '
	);

// Eight-point compass name for titles ("Oeste"), where the 16-point code (windDir) is too terse.
const DIR_NAMES = ['Norte', 'Noreste', 'Este', 'Sureste', 'Sur', 'Suroeste', 'Oeste', 'Noroeste'];
export const windName = (deg: number) => DIR_NAMES[((Math.round(deg / 45) % 8) + 8) % 8];

// The mascot's look for the current weather: what the penguin wears and which sky sits behind it.
// Same rules as mobile (Settings.kt) and desktop (weather.rs).
export type Backdrop = 'clear-day' | 'clear-night' | 'cloudy' | 'fog' | 'rain' | 'storm' | 'snow';
export type Mascot = {
	backdrop: Backdrop;
	mask: boolean; // unhealthy air
	umbrella: boolean; // rain, drizzle, showers, storms
	sunglasses: boolean; // clear daytime sky
	beanie: boolean; // cold or snow
	sleepy: boolean; // night without rain
};

export function backdrop(code: number, isDay: boolean): Backdrop {
	if (code <= 1) return isDay ? 'clear-day' : 'clear-night';
	if (code === 45 || code === 48) return 'fog';
	if ((code >= 51 && code <= 67) || (code >= 80 && code <= 82)) return 'rain';
	if ((code >= 71 && code <= 77) || code === 85 || code === 86) return 'snow';
	if (code >= 95 && code <= 99) return 'storm';
	return 'cloudy';
}

export function mascot(code: number, isDay: boolean, tempC: number, aqi?: number | null): Mascot {
	const b = backdrop(code, isDay);
	const wet = b === 'rain' || b === 'storm';
	return {
		backdrop: b,
		mask: (aqi ?? 0) > 150,
		umbrella: wet,
		sunglasses: b === 'clear-day',
		beanie: b === 'snow' || tempC < 12,
		sleepy: !isDay && !wet
	};
}

// Accessible description of the mascot, e.g. "Pingüino con paraguas y gorro".
export function mascotLabel(m: Mascot): string {
	const wears = [
		m.umbrella && 'paraguas',
		m.sunglasses && 'lentes de sol',
		m.beanie && 'gorro',
		m.mask && 'cubrebocas'
	].filter(Boolean);
	const base = m.sleepy ? 'Pingüino dormido' : 'Pingüino';
	return wears.length ? `${base} con ${wears.join(', ').replace(/, ([^,]*)$/, ' y $1')}` : base;
}

// "Se siente más fresco/cálido" when feels-like differs from the air temperature by 2 °C or more.
export function feelsNote(feelsC: number, tempC: number): string {
	const d = feelsC - tempC;
	return d <= -2 ? 'Se siente más fresco' : d >= 2 ? 'Se siente más cálido' : 'Igual que la real';
}

// Pressure trend from the value three hours ahead (hPa).
export function pressureTrend(now: number, later?: number | null): string | null {
	if (later == null) return null;
	const d = later - now;
	return d > 1 ? 'Subiendo' : d < -1 ? 'Bajando' : 'Estable';
}

// Notification text for rain detected on the ring of points around the user.
export function nearbyAlert(points: { bearing: number; mm: number }[], km: number): string | null {
	const wet = points.filter((p) => p.mm >= 0.1);
	if (!wet.length) return null;
	return `Lluvia a ${km} km al ${wet.map((p) => windDir(p.bearing)).join(', ')} de tu ubicación.`;
}
