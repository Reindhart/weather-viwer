// Pure helpers over Open-Meteo data. No DOM, so they can be ported 1:1 to Kotlin/Rust.

const WMO: Record<number, [string, string, string?]> = {
	0: ['Despejado', '☀️', '🌙'],
	1: ['Mayormente despejado', '🌤️', '🌙'],
	2: ['Parcialmente nublado', '⛅', '☁️'],
	3: ['Nublado', '☁️'],
	45: ['Niebla', '🌫️'],
	48: ['Niebla con escarcha', '🌫️'],
	51: ['Llovizna ligera', '🌦️', '🌧️'],
	53: ['Llovizna', '🌦️', '🌧️'],
	55: ['Llovizna intensa', '🌧️'],
	56: ['Llovizna helada', '🌧️'],
	57: ['Llovizna helada intensa', '🌧️'],
	61: ['Lluvia ligera', '🌦️', '🌧️'],
	63: ['Lluvia', '🌧️'],
	65: ['Lluvia fuerte', '🌧️'],
	66: ['Lluvia helada', '🌧️'],
	67: ['Lluvia helada fuerte', '🌧️'],
	71: ['Nevada ligera', '🌨️'],
	73: ['Nevada', '🌨️'],
	75: ['Nevada fuerte', '❄️'],
	77: ['Granizo fino', '🌨️'],
	80: ['Chubascos ligeros', '🌦️', '🌧️'],
	81: ['Chubascos', '🌧️'],
	82: ['Chubascos violentos', '⛈️'],
	85: ['Chubascos de nieve', '🌨️'],
	86: ['Chubascos de nieve fuertes', '❄️'],
	95: ['Tormenta', '⛈️'],
	96: ['Tormenta con granizo', '⛈️'],
	99: ['Tormenta con granizo fuerte', '⛈️']
};

export function sky(code: number, isDay = true) {
	const [label, day, night] = WMO[code] ?? ['—', '❔'];
	return { label, icon: isDay ? day : (night ?? day) };
}

const DIRS = ['N', 'NNE', 'NE', 'ENE', 'E', 'ESE', 'SE', 'SSE', 'S', 'SSO', 'SO', 'OSO', 'O', 'ONO', 'NO', 'NNO'];
export const windDir = (deg: number) => DIRS[Math.round(deg / 22.5) % 16];

export function uvLabel(uv: number) {
	if (uv < 3) return 'Bajo';
	if (uv < 6) return 'Moderado';
	if (uv < 8) return 'Alto';
	if (uv < 11) return 'Muy alto';
	return 'Extremo';
}

// US AQI scale.
export function aqiLevel(aqi: number) {
	if (aqi <= 50) return { label: 'Bueno', color: '#4ade80' };
	if (aqi <= 100) return { label: 'Moderado', color: '#facc15' };
	if (aqi <= 150) return { label: 'Dañino para grupos sensibles', color: '#fb923c' };
	if (aqi <= 200) return { label: 'Dañino', color: '#f87171' };
	if (aqi <= 300) return { label: 'Muy dañino', color: '#c084fc' };
	return { label: 'Peligroso', color: '#9f1239' };
}

const SYNODIC = 29.530588853;
const REF_NEW_MOON = Date.UTC(2000, 0, 6, 18, 14);
const DAY = 86_400_000;
const PHASES = ['Luna nueva', 'Luna creciente', 'Cuarto creciente', 'Gibosa creciente', 'Luna llena', 'Gibosa menguante', 'Cuarto menguante', 'Luna menguante'];
const MOONS = ['🌑', '🌒', '🌓', '🌔', '🌕', '🌖', '🌗', '🌘'];

// shortcut: mean synodic month, can be off by ~1 day vs. real ephemeris; swap for an astronomy lib if exact times matter.
export function moon(date: Date) {
	const phase = ((((date.getTime() - REF_NEW_MOON) / DAY / SYNODIC) % 1) + 1) % 1;
	const i = Math.round(phase * 8) % 8;
	const daysTo = (target: number) => (((target - phase + 1) % 1) || 1) * SYNODIC;
	return {
		phase,
		name: PHASES[i],
		icon: MOONS[i],
		illumination: (1 - Math.cos(2 * Math.PI * phase)) / 2,
		nextFull: new Date(date.getTime() + daysTo(0.5) * DAY),
		nextNew: new Date(date.getTime() + daysTo(0) * DAY)
	};
}

export type Nowcast = { inMinutes: number; durationMinutes: number; peakMmH: number; intensity: string } | null;

// Finds the next rain episode in 15-minute precipitation slots (mm per slot).
export function nowcast(times: string[], mm: number[], now: string): Nowcast {
	const start = Math.max(0, times.findIndex((t) => t >= now.slice(0, 16)));
	const slots = mm.slice(start);
	const first = slots.findIndex((v) => v >= 0.1);
	if (first < 0) return null;
	let end = first;
	while (end < slots.length && slots[end] >= 0.1) end++;
	const peakMmH = Math.max(...slots.slice(first, end)) * 4;
	const intensity = peakMmH < 2.5 ? 'ligera' : peakMmH < 7.6 ? 'moderada' : 'fuerte';
	return { inMinutes: first * 15, durationMinutes: (end - first) * 15, peakMmH, intensity };
}
