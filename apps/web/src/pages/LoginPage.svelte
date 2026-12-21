<script lang="ts">
  import { onDestroy, onMount, tick } from 'svelte';
  import { apiRequest, ApiClientError, isEmbeddedWebView } from '../lib/api';
  import Icon from '../components/Icon.svelte';

  interface Props {
    onAuthenticated: (needsDisplayName: boolean) => Promise<void>;
    onNavigate: (path: string) => void;
  }
  let { onAuthenticated, onNavigate }: Props = $props();

  const OTP_STORAGE_KEY = 'petepete_login_otp_state';
  const OTP_TTL_MS = 10 * 60 * 1000;

  const OAUTH_ERROR_MESSAGES: Record<string, string> = {
    access_denied: 'Login Google dibatalkan. Anda bisa coba lagi atau masuk pakai Kode Email di bawah.',
    temporarily_unavailable: 'Layanan login Google sedang sibuk. Silakan coba sebentar lagi atau pakai Kode Email.',
    server_error: 'Terjadi gangguan sementara saat menghubungi Google. Gunakan Kode Email sebagai alternatif cepat.',
    oauth_state: 'Sesi verifikasi Google kedaluwarsa. Silakan ulangi login Google atau pakai Kode Email.',
    invalid_request: 'Permintaan login Google tidak dapat diproses. Silakan coba lagi atau pakai Kode Email.',
  };

  function resolveUrlOauthError(): string | null {
    if (typeof window === 'undefined') return null;
    const raw = new URLSearchParams(window.location.search).get('error');
    if (!raw) return null;
    const key = raw.trim().toLowerCase();
    return (
      OAUTH_ERROR_MESSAGES[key] ??
      'Login Google belum berhasil. Silakan coba lagi atau masuk menggunakan Kode Email di bawah.'
    );
  }

  const inWebView = isEmbeddedWebView();
  let oauthErrorMessage = $state<string | null>(resolveUrlOauthError());
  let redirectingGoogle = $state(false);

  let step = $state<'email' | 'code'>('email');
  let email = $state('');
  let code = $state('');
  let cooldown = $state(0);
  let submitting = $state(false);
  let resending = $state(false);
  let otpError = $state<string | null>(null);
  let otpStatus = $state<string | null>(null);

  let emailInputEl = $state<HTMLInputElement | null>(null);
  let codeInputEl = $state<HTMLInputElement | null>(null);
  let timer: ReturnType<typeof setInterval> | null = null;

  function clearCooldownTimer() {
    if (timer) {
      clearInterval(timer);
      timer = null;
    }
  }

  function persistOtpState(nextStep: 'email' | 'code', nextEmail: string, cooldownUntil: number) {
    if (typeof window === 'undefined') return;
    try {
      if (nextStep === 'code' && nextEmail.trim()) {
        sessionStorage.setItem(
          OTP_STORAGE_KEY,
          JSON.stringify({
            step: 'code',
            email: nextEmail.trim(),
            cooldownUntil,
            expiresAt: Date.now() + OTP_TTL_MS,
          }),
        );
      } else {
        sessionStorage.removeItem(OTP_STORAGE_KEY);
      }
    } catch {
      // Abaikan jika storage dibatasi WebView/mode privat
    }
  }

  function clearPersistedOtpState() {
    if (typeof window === 'undefined') return;
    try {
      sessionStorage.removeItem(OTP_STORAGE_KEY);
    } catch {
      // Abaikan
    }
  }

  function startCooldown(seconds: number) {
    clearCooldownTimer();
    const safeSecs = Math.max(0, Math.ceil(seconds));
    cooldown = safeSecs;
    if (safeSecs <= 0) return;

    const endsAt = Date.now() + safeSecs * 1000;
    persistOtpState('code', email, endsAt);
    timer = setInterval(() => {
      const rem = Math.max(0, Math.ceil((endsAt - Date.now()) / 1000));
      cooldown = rem;
      if (rem <= 0) {
        clearCooldownTimer();
      }
    }, 1000);
  }

  async function focusEmailField() {
    await tick();
    emailInputEl?.focus({ preventScroll: true });
  }

  async function focusCodeField() {
    await tick();
    codeInputEl?.focus({ preventScroll: true });
  }

  function goBackToEmailStep(fromPopState = false) {
    clearCooldownTimer();
    clearPersistedOtpState();
    step = 'email';
    code = '';
    cooldown = 0;
    otpError = null;
    otpStatus = null;
    if (!fromPopState && typeof window !== 'undefined' && window.history.state?.loginStep === 'code') {
      window.history.replaceState({}, '', '/login');
    }
    void focusEmailField();
  }

  onMount(() => {
    // Pulihkan state OTP bila pengguna sempat pindah ke aplikasi email di HP dan tab me-reload
    try {
      const raw = sessionStorage.getItem(OTP_STORAGE_KEY);
      if (raw) {
        const parsed = JSON.parse(raw) as {
          step?: string;
          email?: string;
          cooldownUntil?: number;
          expiresAt?: number;
        };
        if (
          parsed.step === 'code' &&
          typeof parsed.email === 'string' &&
          parsed.email.trim() &&
          typeof parsed.expiresAt === 'number' &&
          parsed.expiresAt > Date.now()
        ) {
          email = parsed.email.trim();
          step = 'code';
          const rem =
            typeof parsed.cooldownUntil === 'number'
              ? Math.max(0, Math.ceil((parsed.cooldownUntil - Date.now()) / 1000))
              : 0;
          if (rem > 0) startCooldown(rem);
          void focusCodeField();
        } else {
          clearPersistedOtpState();
        }
      }
    } catch {
      clearPersistedOtpState();
    }

    const onPopState = () => {
      if (step === 'code' && window.location.pathname === '/login' && window.history.state?.loginStep !== 'code') {
        goBackToEmailStep(true);
      }
    };
    window.addEventListener('popstate', onPopState);
    return () => {
      window.removeEventListener('popstate', onPopState);
    };
  });

  onDestroy(() => {
    clearCooldownTimer();
  });

  function sanitizeOtpValue(raw: string): string {
    return raw.replace(/\D/g, '').slice(0, 6);
  }

  function handleOtpInput(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const cleaned = sanitizeOtpValue(input.value);
    code = cleaned;
    if (input.value !== cleaned) {
      input.value = cleaned;
    }
    if (otpError) otpError = null;
  }

  function handleOtpPaste(e: ClipboardEvent) {
    const pasted = e.clipboardData?.getData('text') ?? '';
    const cleaned = sanitizeOtpValue(pasted);
    if (!cleaned) return;
    e.preventDefault();
    code = cleaned;
    if (codeInputEl) codeInputEl.value = cleaned;
    if (otpError) otpError = null;
  }

  async function requestOtp(e?: Event) {
    e?.preventDefault();
    const trimmedEmail = email.trim();
    email = trimmedEmail;
    otpError = null;
    oauthErrorMessage = null;

    if (!trimmedEmail || !/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(trimmedEmail)) {
      otpError = 'Masukkan alamat email yang valid (mis. nama@email.com).';
      void focusEmailField();
      return;
    }

    const isResend = step === 'code';
    if (isResend) resending = true;
    else submitting = true;

    try {
      const res = await apiRequest<{ sent: boolean; cooldown_seconds: number }>(
        '/api/auth/email-otp/request',
        {
          method: 'POST',
          body: JSON.stringify({ email: trimmedEmail }),
        },
      );
      const secs = res.cooldown_seconds || 60;
      step = 'code';
      otpStatus = isResend
        ? 'Kode baru sudah dikirim. Cek kotak masuk atau folder spam.'
        : 'Kode 6 digit sudah dikirim. Cek kotak masuk atau folder spam.';
      startCooldown(secs);
      if (!isResend && typeof window !== 'undefined') {
        window.history.pushState({ loginStep: 'code' }, '', '/login');
      }
      void focusCodeField();
    } catch (err) {
      otpError = err instanceof ApiClientError ? err.message : 'Gagal mengirim kode OTP. Coba ulangi sebentar lagi.';
    } finally {
      submitting = false;
      resending = false;
    }
  }

  async function verifyOtp(e: Event) {
    e.preventDefault();
    const cleanedCode = sanitizeOtpValue(code);
    const trimmedEmail = email.trim();
    code = cleanedCode;
    email = trimmedEmail;

    if (cleanedCode.length !== 6) {
      otpError = 'Masukkan tepat 6 digit angka kode OTP dari email Anda.';
      void focusCodeField();
      return;
    }

    submitting = true;
    otpError = null;
    try {
      const res = await apiRequest<{ authenticated: boolean; needs_display_name: boolean }>(
        '/api/auth/email-otp/verify',
        {
          method: 'POST',
          body: JSON.stringify({
            email: trimmedEmail,
            code: cleanedCode,
          }),
        },
      );
      clearCooldownTimer();
      clearPersistedOtpState();
      await onAuthenticated(res.needs_display_name);
    } catch (err) {
      otpError =
        err instanceof ApiClientError
          ? err.message
          : 'Verifikasi kode OTP gagal. Pastikan kode 6 digit sesuai email terbaru.';
      void focusCodeField();
    } finally {
      submitting = false;
    }
  }

  function handleGoogleClick() {
    redirectingGoogle = true;
  }
</script>

<section class="mx-auto my-auto flex w-full max-w-md flex-col gap-3 py-4 sm:py-8">
  <div class="flex items-center justify-between">
    {#if step === 'code'}
      <button
        type="button"
        class="btn btn-ghost min-h-11 rounded-xl px-3 text-xs font-semibold gap-1.5 text-base-content/80"
        onclick={() => goBackToEmailStep(false)}
      >
        <Icon name="arrow-left" size={14} />
        <span>Ganti Email</span>
      </button>
    {:else}
      <button
        type="button"
        class="btn btn-ghost min-h-11 rounded-xl px-3 text-xs font-semibold gap-1.5 text-base-content/80"
        onclick={() => onNavigate('/')}
      >
        <Icon name="arrow-left" size={14} />
        <span>Kembali ke Beranda</span>
      </button>
    {/if}
    <span class="text-xs font-medium text-base-content/70 num">
      Langkah {step === 'email' ? '1' : '2'} dari 2
    </span>
  </div>

  <div class="pt-surface overflow-hidden">
    {#if step === 'email'}
      <div class="pt-piko-banner flex items-center gap-3.5 border-b border-base-300/70 px-6 py-4 sm:px-7">
        <img
          src="/brand/piko.webp"
          alt="Maskot Piko"
          width="56"
          height="56"
          class="h-14 w-14 shrink-0 object-contain"
          decoding="async"
        />
        <div class="min-w-0">
          <div class="flex items-center gap-1.5">
            <img src="/brand/logo.webp" alt="" width="18" height="18" class="h-4.5 w-4.5 object-contain" />
            <span class="font-display text-sm font-extrabold text-[var(--pt-piko-ink)]">petepete</span>
          </div>
          <p class="mt-0.5 text-xs leading-relaxed text-[var(--pt-piko-ink)]/85">
            Halo! Masuk sebagai Host untuk buat grup, catat biaya, dan kelola Buku Kas.
          </p>
        </div>
      </div>

      <div class="flex flex-col gap-5 p-6 sm:p-7">
        <div class="flex flex-col gap-1.5">
          <h1 class="font-display text-2xl font-bold text-base-content">Masuk sebagai Host</h1>
          <p class="text-sm leading-relaxed text-base-content/75">
            Peserta cukup buka tautan yang kamu bagikan tanpa perlu login. Masuk hanya untuk pengelola grup.
          </p>
        </div>

        {#if oauthErrorMessage}
          <div role="alert" class="alert alert-error alert-soft text-sm">
            <Icon name="alert" size={16} class="shrink-0" />
            <span>{oauthErrorMessage}</span>
          </div>
        {/if}

        {#if inWebView}
          <div class="rounded-xl bg-warning/12 p-3.5 text-xs leading-relaxed text-base-content">
            <div class="flex items-start gap-2.5">
              <Icon name="alert" size={16} class="mt-0.5 shrink-0 text-warning" />
              <div>
                <p class="font-semibold text-base-content">Terbuka di browser dalam aplikasi</p>
                <p class="mt-0.5 text-base-content/80">
                  Google memblokir login di dalam WhatsApp, Instagram, atau TikTok. Pakai <strong>Kode Email</strong> di bawah, atau buka halaman ini di Chrome/Safari.
                </p>
              </div>
            </div>
          </div>
        {:else}
          <a
            href="/api/auth/google/start"
            class="btn btn-primary min-h-11 w-full rounded-xl text-sm font-semibold gap-2.5"
            aria-busy={redirectingGoogle}
            onclick={handleGoogleClick}
          >
            <svg width="18" height="18" viewBox="0 0 24 24" aria-hidden="true" class="shrink-0">
              <path
                fill="currentColor"
                d="M21.35 11.1h-9.18v2.98h5.27c-.23 1.48-1.71 4.35-5.27 4.35-3.17 0-5.76-2.63-5.76-5.88s2.59-5.88 5.76-5.88c1.81 0 3.02.77 3.71 1.44l2.53-2.44C16.79 4.15 14.7 3.2 12.17 3.2 7.22 3.2 3.2 7.22 3.2 12.17s4.02 8.97 8.97 8.97c5.18 0 8.62-3.64 8.62-8.77 0-.59-.06-1.04-.14-1.27z"
              />
            </svg>
            <span>{redirectingGoogle ? 'Membuka Google…' : 'Masuk dengan Google'}</span>
          </a>
          <div class="divider my-0 text-xs text-base-content/70">atau pakai kode email</div>
        {/if}

        <form class="flex flex-col gap-3.5" onsubmit={requestOtp} novalidate>
          <label class="flex flex-col gap-1.5 text-sm">
            <span class="font-medium text-base-content">Alamat Email</span>
            <input
              bind:this={emailInputEl}
              type="email"
              name="email"
              autocomplete="email"
              spellcheck="false"
              class={otpError ? 'input input-error min-h-11 w-full rounded-xl' : 'input min-h-11 w-full rounded-xl'}
              placeholder="nama@email.com"
              bind:value={email}
              oninput={() => {
                if (otpError) otpError = null;
              }}
              aria-invalid={Boolean(otpError)}
              aria-describedby={otpError ? 'login-email-error' : undefined}
              required
            />
          </label>

          {#if otpError}
            <div id="login-email-error" role="alert" class="alert alert-error alert-soft text-sm">
              <Icon name="alert" size={16} class="shrink-0" />
              <span>{otpError}</span>
            </div>
          {/if}

          <button
            type="submit"
            class={inWebView
              ? 'btn btn-primary min-h-11 w-full rounded-xl text-sm font-semibold gap-2'
              : 'btn btn-outline min-h-11 w-full rounded-xl text-sm font-semibold gap-2'}
            disabled={submitting}
          >
            <Icon name="mail" size={16} />
            <span>{submitting ? 'Mengirim kode…' : 'Kirim Kode OTP 6 Digit'}</span>
          </button>
        </form>

        {#if inWebView}
          <div class="divider my-0 text-xs text-base-content/70">atau di browser sistem</div>
          <a
            href="/api/auth/google/start"
            class="btn btn-outline min-h-11 w-full rounded-xl text-xs font-semibold gap-2"
            aria-busy={redirectingGoogle}
            onclick={handleGoogleClick}
          >
            <span>{redirectingGoogle ? 'Membuka Google…' : 'Masuk dengan Google (Chrome / Safari)'}</span>
          </a>
        {/if}

        <p class="text-xs leading-relaxed text-base-content/70">
          Login Google dan Kode Email untuk alamat yang sama otomatis terhubung ke akun Host yang sama.
        </p>
      </div>
    {:else}
      <!-- Langkah 2: Layar Verifikasi OTP Satu Fokus -->
      <div class="flex flex-col gap-5 p-6 sm:p-7">
        <div class="flex flex-col gap-1.5">
          <h1 class="font-display text-2xl font-bold text-base-content">Masukkan Kode 6 Digit</h1>
          <p class="text-sm leading-relaxed text-base-content/75">
            Dikirim ke <strong class="text-base-content break-all">{email.trim()}</strong>. Kode berlaku 10 menit.
          </p>
        </div>

        {#if otpStatus}
          <div role="status" aria-live="polite" class="alert alert-info alert-soft text-xs">
            <Icon name="mail" size={15} class="shrink-0" />
            <span>{otpStatus}</span>
          </div>
        {/if}

        <form class="flex flex-col gap-4" onsubmit={verifyOtp} novalidate>
          <label class="flex flex-col gap-1.5 text-sm">
            <span class="font-medium text-base-content">Kode OTP 6 Digit</span>
            <input
              bind:this={codeInputEl}
              type="text"
              name="code"
              inputmode="numeric"
              pattern={'[0-9]{6}'}
              autocomplete="one-time-code"
              spellcheck="false"
              class={otpError
                ? 'input input-error min-h-12 w-full rounded-xl text-center font-mono text-xl font-bold tracking-[0.4em] pl-[calc(0.75rem+0.4em)]'
                : 'input min-h-12 w-full rounded-xl text-center font-mono text-xl font-bold tracking-[0.4em] pl-[calc(0.75rem+0.4em)]'}
              placeholder="······"
              value={code}
              oninput={handleOtpInput}
              onpaste={handleOtpPaste}
              aria-invalid={Boolean(otpError)}
              aria-describedby={otpError ? 'login-code-error' : 'login-code-hint'}
              required
            />
            <span id="login-code-hint" class="text-xs text-base-content/70">
              Bisa langsung tempel (paste) kode dari email, spasi otomatis dibersihkan.
            </span>
          </label>

          {#if otpError}
            <div id="login-code-error" role="alert" class="alert alert-error alert-soft text-sm">
              <Icon name="alert" size={16} class="shrink-0" />
              <span>{otpError}</span>
            </div>
          {/if}

          <button
            type="submit"
            class="btn btn-primary min-h-11 w-full rounded-xl text-sm font-semibold"
            disabled={submitting}
          >
            {submitting ? 'Memverifikasi…' : 'Verifikasi & Masuk'}
          </button>

          <div class="flex items-center justify-center border-t border-base-300/70 pt-2">
            <button
              type="button"
              class={cooldown > 0
                ? 'btn btn-ghost min-h-11 rounded-xl px-4 text-xs font-medium num text-base-content/65 no-underline'
                : 'btn btn-ghost min-h-11 rounded-xl px-4 text-xs font-semibold text-primary'}
              disabled={cooldown > 0 || resending || submitting}
              onclick={() => requestOtp()}
            >
              {#if resending}
                Mengirim ulang…
              {:else if cooldown > 0}
                Kirim ulang kode dalam {cooldown} dtk
              {:else}
                Belum terima email? Kirim ulang kode
              {/if}
            </button>
          </div>
        </form>
      </div>
    {/if}
  </div>

  <p class="px-2 text-center text-xs text-base-content/70">
    Dengan masuk, Anda menyetujui Syarat &amp; Ketentuan serta Kebijakan Privasi Petepete pada tautan di bawah.
  </p>
</section>
