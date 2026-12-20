// Display units, same choices and rounding as mobile/.../Settings.kt. Data stays metric (°C, km/h, hPa):
// only what the screen shows is converted; alerts, glossary bands and map legends keep metric units.

export const TEMP_UNITS = { C: '°C', F: '°F' } as const;
export const WIND_UNITS = { Kmh: 'km/h', Ms: 'm/s', Mph: 'mph', Kn: 'nudos' } as const;
export const PRESSURE_UNITS = { Hpa: 'hPa', Mbar: 'mbar', InHg: 'inHg', MmHg: 'mmHg' } as const;

export type Units = {
	temp: keyof typeof TEMP_UNITS;
	wind: keyof typeof WIND_UNITS;
	pressure: keyof typeof PRESSURE_UNITS;
};

export const DEFAULT_UNITS: Units = { temp: 'C', wind: 'Kmh', pressure: 'Hpa' };
const KEY = 'units';

const pick = <T extends object>(table: T, v: unknown, d: keyof T) =>
	typeof v === 'string' && v in table ? (v as keyof T) : d;

export function loadUnits(): Units {
	try {
		const s = JSON.parse(localStorage.getItem(KEY) ?? '{}') as Record<string, unknown>;
		return {
			temp: pick(TEMP_UNITS, s.temp, DEFAULT_UNITS.temp),
			wind: pick(WIND_UNITS, s.wind, DEFAULT_UNITS.wind),
			pressure: pick(PRESSURE_UNITS, s.pressure, DEFAULT_UNITS.pressure)
		};
	} catch {
		return DEFAULT_UNITS;
	}
}

export function saveUnits(u: Units) {
	localStorage.setItem(KEY, JSON.stringify(u));
}

/** Whole degrees in the chosen scale. */
export const t = (u: Units, c: number) => Math.round(u.temp === 'F' ? (c * 9) / 5 + 32 : c);
/** "24°", the unit implied by the header and the big reading. */
export const deg = (u: Units, c: number) => `${t(u, c)}°`;

const f1 = (n: number) => String(Math.round(n * 10) / 10);
export function windValue(u: Units, kmh: number) {
	const k = { Kmh: 1, Ms: 3.6, Mph: 1.609344, Kn: 1.852 }[u.wind];
	return f1(kmh / k);
}
// No-break space: the unit never wraps alone.
export const windText = (u: Units, kmh: number) =>
	`${windValue(u, kmh)}\u00a0${WIND_UNITS[u.wind]}`;

export function pressureValue(u: Units, hpa: number) {
	if (u.pressure === 'InHg') return String(Math.round(hpa * 0.02953 * 100) / 100);
	return String(Math.round(u.pressure === 'MmHg' ? hpa * 0.750062 : hpa));
}
export const pressureText = (u: Units, hpa: number) =>
	`${pressureValue(u, hpa)}\u00a0${PRESSURE_UNITS[u.pressure]}`;
