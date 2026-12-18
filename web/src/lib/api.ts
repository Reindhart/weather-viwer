// Backend base URL. Empty in dev: requests stay relative and Vite proxies /api to localhost:8080.
// Production builds read VITE_API_BASE from web/.env.production.
export const API_BASE = ((import.meta.env.VITE_API_BASE as string | undefined) ?? '').replace(
	/\/+$/,
	''
);
export const api = (path: string) => `${API_BASE}${path}`;
