<script lang="ts">
	// The privacy notice for real-time notifications: what is stored, what for, and what each answer does.
	// Keep it true to the backend (push.rs, migrations/): change PRIVACY_VERSION in notify.ts when it changes.
	import { X } from '@lucide/svelte';

	let dialog: HTMLDialogElement;
	export function open() {
		dialog.showModal();
	}
</script>

<dialog
	bind:this={dialog}
	class="m-auto max-h-[85dvh] w-[min(34rem,92vw)] overflow-y-auto rounded-2xl bg-surface p-5 text-left text-fg shadow-2xl backdrop:bg-black/50"
	aria-labelledby="privacy-notice-title"
	onclick={(e) => e.target === dialog && dialog.close()}
>
	<header class="mb-3 flex items-start justify-between gap-3">
		<div>
			<h2 id="privacy-notice-title" class="text-lg font-semibold text-balance">
				Aviso de privacidad
			</h2>
			<p class="text-xs text-fg/60">
				Notificaciones en tiempo real · actualizado el 19 de diciembre de 2026
			</p>
		</div>
		<button
			class="rounded-full p-1 hover:bg-fg/10"
			onclick={() => dialog.close()}
			aria-label="Cerrar"
		>
			<X size={20} />
		</button>
	</header>

	<div class="space-y-5 text-sm leading-relaxed text-pretty">
		<p>
			Las notificaciones en tiempo real te avisan del clima aunque el sitio esté cerrado. Para eso
			necesitamos guardar algunos datos en nuestro servidor; aquí te explicamos cuáles y por qué.
		</p>

		<section class="space-y-2">
			<h3 class="font-semibold text-sky-700 dark:text-sky-300">Qué datos guardamos</h3>
			<ul class="list-disc space-y-1.5 pl-5 text-fg/80 marker:text-fg/40">
				<li>
					<strong class="font-medium text-fg">
						La dirección de notificaciones de tu navegador
					</strong> y sus llaves de cifrado. Sirven para hacerte llegar los avisos; no revelan quién eres.
				</li>
				<li>
					<strong class="font-medium text-fg">Tu zona aproximada:</strong> las coordenadas redondeadas
					a un cuadro de unos 25 km. Nunca guardamos tu ubicación exacta.
				</li>
				<li>
					<strong class="font-medium text-fg">Qué avisos activaste</strong> y el radio de lluvia que elegiste.
				</li>
				<li>
					<strong class="font-medium text-fg">Fechas y registro de uso:</strong> cuándo te registraste,
					tu última visita y cuántas veces cambias los avisos en poco tiempo, para detectar abusos automatizados.
				</li>
			</ul>
			<p class="text-fg/80">
				No pedimos nombre, correo, teléfono ni contraseña, y no guardamos tu dirección IP en la base
				de datos.
			</p>
		</section>

		<section class="space-y-1">
			<h3 class="font-semibold text-sky-700 dark:text-sky-300">Para qué los usamos</h3>
			<p class="text-fg/80">
				Solo para revisar el pronóstico de tu zona y enviarte los avisos que activaste. No los
				vendemos, no los compartimos para publicidad y no hacemos perfiles. Se guardan en los
				servidores de nuestros proveedores (Koyeb y Neon), y los avisos viajan cifrados por el
				servicio de notificaciones de tu navegador (Google, Mozilla, Apple o Microsoft).
			</p>
		</section>

		<section class="space-y-1">
			<h3 class="font-semibold text-sky-700 dark:text-sky-300">Si aceptas</h3>
			<p class="text-fg/80">
				Registramos tu navegador y te llegan los avisos aunque cierres el sitio. Cuando cambias tus
				avisos o tu zona, o visitas el sitio, actualizamos ese registro.
			</p>
		</section>

		<section class="space-y-1">
			<h3 class="font-semibold text-sky-700 dark:text-sky-300">Si no aceptas o cierras el aviso</h3>
			<p class="text-fg/80">
				No guardamos nada en el servidor. Los avisos siguen funcionando mientras tengas el sitio
				abierto: tu navegador revisa el pronóstico cada 10 minutos y todo se queda en tu equipo.
			</p>
		</section>

		<section class="space-y-1">
			<h3 class="font-semibold text-sky-700 dark:text-sky-300">Cambiar de decisión</h3>
			<p class="text-fg/80">
				En Notificaciones puedes activar o desactivar las notificaciones en tiempo real cuando
				quieras. Al desactivarlas, tu navegador cancela la suscripción, dejamos de actualizar tu
				registro y ya no te llegan avisos; el registro se borra solo después de 60 días sin
				actividad.
			</p>
		</section>
	</div>
</dialog>
