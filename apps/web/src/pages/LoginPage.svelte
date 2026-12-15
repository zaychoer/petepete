<script lang="ts">
  import { apiRequest, ApiClientError, isEmbeddedWebView } from '../lib/api';
  import Icon from '../components/Icon.svelte';

  interface Props {
    onAuthenticated: (needsDisplayName: boolean) => Promise<void>;
    onNavigate: (path: string) => void;
  }
  let { onAuthenticated, onNavigate }: Props = $props();

  const inWebView = $derived(isEmbeddedWebView());
  const urlError = $derived(
    typeof window !== 'undefined'
      ? new URLSearchParams(window.location.search).get('error')
      : null,
  );

  let step = $state<'email' | 'code'>('email');
  let email = $state('');
  let code = $state('');
  let displayName = $state('');
  let submitting = $state(false);
  let cooldown = $state(0);
  let otpError = $state<string | null>(null);
  let otpNotice = $state<string | null>(null);

  let timer: ReturnType<typeof setInterval> | null = null;

  function startCooldown(seconds: number) {
    cooldown = seconds;
    if (timer) clearInterval(timer);
    timer = setInterval(() => {
      cooldown = Math.max(0, cooldown - 1);
      if (cooldown === 0 && timer) {
        clearInterval(timer);
        timer = null;
      }
    }, 1000);
  }

  async function requestOtp(e: Event) {
    e.preventDefault();
    submitting = true;
    otpError = null;
    otpNotice = null;
    try {
      const res = await apiRequest<{ sent: boolean; cooldown_seconds: number }>(
        '/api/auth/email-otp/request',
        {
          method: 'POST',
          body: JSON.stringify({ email }),
        },
      );
      step = 'code';
      otpNotice = `Kode 6 digit sudah dikirim ke ${email.trim()}. Cek kotak masuk atau folder spam.`;
      startCooldown(res.cooldown_seconds || 60);
    } catch (err) {
      otpError = err instanceof ApiClientError ? err.message : 'Gagal mengirim kode OTP.';
    } finally {
      submitting = false;
    }
  }

  async function verifyOtp(e: Event) {
    e.preventDefault();
    const cleanedCode = code.replace(/\D/g, '').slice(0, 6);
    code = cleanedCode;
    if (cleanedCode.length !== 6) {
      otpError = 'Masukkan tepat 6 digit angka kode OTP.';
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
            email,
            code: cleanedCode,
            display_name: displayName.trim() || undefined,
          }),
        },
      );
      await onAuthenticated(res.needs_display_name);
    } catch (err) {
      otpError = err instanceof ApiClientError ? err.message : 'Verifikasi kode OTP gagal.';
    } finally {
      submitting = false;
    }
  }
</script>

<section class="mx-auto max-w-md py-6">
  <div class="card card-border bg-base-100">
    <div class="card-body gap-4">
      <div class="flex items-center gap-3">
        <img
          src="/icons/icon-192.png"
          alt="Petepete"
          width="48"
          height="48"
          class="h-12 w-12 shrink-0 rounded-2xl object-cover shadow-sm"
          decoding="async"
        />
        <div>
          <h1 class="card-title text-2xl">Masuk sebagai Host</h1>
          <p class="mt-0.5 text-sm text-base-content/70">
            Peserta cukup buka tautan yang Anda bagikan tanpa perlu login. Login hanya untuk pengelola grup.
          </p>
        </div>
      </div>

      {#if urlError}
        <div role="alert" class="alert alert-error alert-soft text-sm">
          <Icon name="alert" size={16} />
          <span>Login Google dibatalkan atau gagal ({urlError}). Silakan coba lagi atau pakai Kode Email.</span>
        </div>
      {/if}

      {#if inWebView}
        <div role="alert" class="alert alert-warning alert-soft text-sm">
          <Icon name="alert" size={18} class="mt-0.5" />
          <div>
            <p class="font-semibold">Terbuka di browser dalam aplikasi</p>
            <p class="mt-1">
              Gunakan <strong>Kode Email (OTP 6 Digit)</strong> di bawah agar langsung masuk tanpa keluar, atau ketuk menu titik tiga lalu pilih <strong>Buka di Chrome / Safari</strong> untuk login Google.
            </p>
          </div>
        </div>
      {:else}
        <a href="/api/auth/google/start" class="btn btn-primary btn-block">
          Masuk dengan Google (1 ketuk)
        </a>
        <div class="divider my-0 text-xs text-base-content/50">atau pakai kode email</div>
      {/if}

      {#if step === 'email'}
        <form class="flex flex-col gap-3" onsubmit={requestOtp}>
          <label class="flex flex-col gap-1 text-sm">
            <span class="font-medium">Alamat Email</span>
            <input
              type="email"
              name="email"
              autocomplete="email"
              spellcheck="false"
              class="input w-full"
              placeholder="nama@gmail.com"
              bind:value={email}
              required
            />
          </label>
          {#if otpError}
            <div role="alert" class="alert alert-error alert-soft text-sm">
              <Icon name="alert" size={16} />
              <span>{otpError}</span>
            </div>
          {/if}
          <button
            type="submit"
            class={inWebView ? 'btn btn-primary btn-block gap-1.5' : 'btn btn-outline btn-block gap-1.5'}
            disabled={submitting}
          >
            <Icon name="mail" size={15} />
            <span>{submitting ? 'Mengirim kode…' : 'Kirim Kode OTP 6 Digit'}</span>
          </button>
        </form>
      {:else}
        <form class="flex flex-col gap-3" onsubmit={verifyOtp}>
          {#if otpNotice}
            <div role="alert" class="alert alert-info alert-soft text-sm">
              <Icon name="mail" size={16} />
              <span>{otpNotice}</span>
            </div>
          {/if}
          <label class="flex flex-col gap-1 text-sm">
            <span class="font-medium">Kode OTP 6 Digit</span>
            <input
              type="text"
              name="code"
              inputmode="numeric"
              pattern={'[0-9]{6}'}
              maxlength="6"
              autocomplete="one-time-code"
              spellcheck="false"
              class="input font-mono num w-full text-center text-xl tracking-[0.4em]"
              placeholder="000000"
              bind:value={code}
              oninput={() => {
                code = code.replace(/\D/g, '').slice(0, 6);
              }}
              required
            />
          </label>
          <label class="flex flex-col gap-1 text-sm">
            <span>Nama tampilan (opsional, untuk login pertama)</span>
            <input
              type="text"
              name="display_name"
              autocomplete="name"
              class="input w-full"
              placeholder="Mis. Raka"
              maxlength="60"
              bind:value={displayName}
            />
          </label>
          {#if otpError}
            <div role="alert" class="alert alert-error alert-soft text-sm">
              <Icon name="alert" size={16} />
              <span>{otpError}</span>
            </div>
          {/if}
          <button type="submit" class="btn btn-primary btn-block" disabled={submitting}>
            {submitting ? 'Memverifikasi…' : 'Verifikasi & Masuk'}
          </button>
          <div class="flex items-center justify-between text-xs">
            <button
              type="button"
              class="link"
              onclick={() => {
                step = 'email';
                code = '';
                otpError = null;
              }}
            >
              Ganti email
            </button>
            <button
              type="button"
              class="link"
              disabled={cooldown > 0 || submitting}
              onclick={requestOtp}
            >
              {cooldown > 0 ? `Kirim ulang (${cooldown} dtk)` : 'Kirim ulang kode'}
            </button>
          </div>
        </form>
      {/if}

      {#if inWebView}
        <div class="divider my-0 text-xs text-base-content/50">atau di browser sistem</div>
        <a href="/api/auth/google/start" class="btn btn-outline btn-sm btn-block">
          Masuk dengan Google (Chrome / Safari)
        </a>
      {/if}

      <p class="text-center text-xs text-base-content/65">
        Dengan masuk, Anda menyetujui
        <button type="button" class="link" onclick={() => onNavigate('/terms')}>Syarat &amp; Ketentuan</button>
        dan
        <button type="button" class="link" onclick={() => onNavigate('/privacy')}>Kebijakan Privasi</button>
        Petepete.
      </p>
    </div>
  </div>
</section>
