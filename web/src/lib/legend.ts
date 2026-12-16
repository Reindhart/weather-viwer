// Map legends. Colors are the providers' own palettes, so the legend matches the tiles exactly.

export type Stop = { value: number; color: string };
export type Level = { label: string; detail: string; color: string };

// RainViewer "Universal Blue" (scheme 2), the only scheme on the free tier (others return the same tiles).
// Source: https://www.rainviewer.com/files/rainviewer_api_colors_table.csv (rain rows 0-127, snow rows 128-255).
// mm/h from Marshall-Palmer (Z = 200·R^1.6), rounded like RainViewer's app.
export const RAIN_LEVELS: Level[] = [
	{ label: 'Llovizna', detail: '10 dBZ · 0.1 mm/h', color: '#cec087' },
	{ label: 'Lluvia ligera', detail: '20 dBZ · 0.5 mm/h', color: '#00a3e0' },
	{ label: 'Lluvia moderada', detail: '30 dBZ · 2.5 mm/h', color: '#005588' },
	{ label: 'Lluvia fuerte', detail: '40 dBZ · 10 mm/h', color: '#ffaa00' },
	{ label: 'Chaparrón', detail: '50 dBZ · 50 mm/h', color: '#c10000' },
	{ label: 'Lluvia extrema', detail: '55 dBZ · 100 mm/h', color: '#ffaaff' },
	{ label: 'Lluvia extrema (posible granizo)', detail: '60+ dBZ · 205 mm/h', color: '#ff77ff' }
];
export const RAIN_GRADIENT: Stop[] = [
	{ value: 5, color: '#928871' },
	{ value: 10, color: '#cec087' },
	{ value: 15, color: '#88ddee' },
	{ value: 20, color: '#00a3e0' },
	{ value: 25, color: '#0077aa' },
	{ value: 30, color: '#005588' },
	{ value: 35, color: '#ffee00' },
	{ value: 40, color: '#ffaa00' },
	{ value: 45, color: '#ff4400' },
	{ value: 50, color: '#c10000' },
	{ value: 55, color: '#ffaaff' },
	{ value: 60, color: '#ff77ff' },
	{ value: 65, color: '#ffffff' }
];
export const SNOW_LEVELS: Level[] = [
	{ label: 'Nevada ligera', detail: '10 dBZ', color: '#bfffff' },
	{ label: 'Nevada moderada', detail: '25 dBZ', color: '#5f9fff' },
	{ label: 'Nevada intensa', detail: '40 dBZ', color: '#2f6fff' },
	{ label: 'Nevada muy intensa', detail: '55+ dBZ', color: '#003fff' }
];
export const SNOW_GRADIENT: Stop[] = SNOW_LEVELS.map((l, i) => ({ value: i, color: l.color }));

// OpenWeather Weather Maps 1.0 palettes (from their layer documentation).
export const OWM_SCALES: Record<string, { title: string; unit: string; stops: Stop[] }> = {
	temp_new: {
		title: 'Temperatura',
		unit: '°C',
		stops: [
			{ value: -40, color: '#821692' },
			{ value: -30, color: '#8257db' },
			{ value: -20, color: '#208cec' },
			{ value: -10, color: '#20c4e8' },
			{ value: 0, color: '#23dddd' },
			{ value: 10, color: '#c2ff28' },
			{ value: 20, color: '#fff028' },
			{ value: 25, color: '#ffc228' },
			{ value: 30, color: '#fc8014' }
		]
	},
	wind_new: {
		title: 'Viento',
		unit: 'km/h',
		// OpenWeather defines it in m/s: 1, 5, 15, 25, 50.
		stops: [
			{ value: 4, color: 'rgba(255,255,255,0)' },
			{ value: 18, color: 'rgba(238,206,206,0.4)' },
			{ value: 54, color: 'rgba(179,100,188,0.7)' },
			{ value: 90, color: 'rgba(63,33,59,0.8)' },
			{ value: 180, color: 'rgba(116,76,172,0.9)' }
		]
	},
	pressure_new: {
		title: 'Presión',
		unit: 'hPa',
		stops: [
			{ value: 940, color: '#0073ff' },
			{ value: 960, color: '#00aaff' },
			{ value: 980, color: '#4bd0d6' },
			{ value: 1000, color: '#8de7c7' },
			{ value: 1010, color: '#b0f720' },
			{ value: 1020, color: '#f0b800' },
			{ value: 1040, color: '#fb5515' },
			{ value: 1060, color: '#f3363b' },
			{ value: 1080, color: '#c60000' }
		]
	},
	clouds_new: {
		title: 'Nubes (modelo)',
		unit: '%',
		stops: [
			{ value: 0, color: 'rgba(255,255,255,0)' },
			{ value: 50, color: 'rgba(250,250,255,0.5)' },
			{ value: 100, color: 'rgba(244,244,255,1)' }
		]
	}
};

export const gradient = (stops: Stop[], dir = 'to top') =>
	`linear-gradient(${dir}, ${stops.map((s) => s.color).join(', ')})`;
