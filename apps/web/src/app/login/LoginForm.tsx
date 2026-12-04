"use client";

import { useEffect, useRef, useState } from "react";
import { useRouter, useSearchParams } from "next/navigation";
import { KeyRound, Loader2, ShieldCheck, Smartphone } from "lucide-react";
import { AuthError, cancelPasskeyAutofill, OtpChallenge, passkeyLogin, passkeysSupported, startOtp, verifyOtp } from "@/lib/auth";

/** Only same-site relative paths are accepted as post-login destinations (no open redirects). */
function safeNext(raw: string | null): string {
  return raw && raw.startsWith("/") && !raw.startsWith("//") ? raw : "/account";
}

export default function LoginForm() {
  const router = useRouter();
  const next = safeNext(useSearchParams().get("next"));
  const [step, setStep] = useState<"phone" | "code">("phone");
  const [phone, setPhone] = useState("");
  const [code, setCode] = useState("");
  const [challenge, setChallenge] = useState<OtpChallenge | null>(null);
  const [resendIn, setResendIn] = useState(0);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [canPasskey, setCanPasskey] = useState(false);
  const autofillStarted = useRef(false);

  const done = () => {
    router.replace(next);
    router.refresh();
  };

  // Passkey autofill: saved passkeys appear in the phone field's suggestions without an extra click.
  useEffect(() => {
    const supported = passkeysSupported();
    setCanPasskey(supported);
    if (!supported || autofillStarted.current) return;
    autofillStarted.current = true;
    (async () => {
      const conditional = await (window.PublicKeyCredential as any)?.isConditionalMediationAvailable?.();
      if (!conditional) return;
      try {
        await passkeyLogin(true);
        done();
      } catch {
        /* user ignored autofill or it was cancelled; OTP remains available */
      }
    })();
    return () => cancelPasskeyAutofill();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    if (resendIn <= 0) return;
    const t = setTimeout(() => setResendIn((s) => s - 1), 1000);
    return () => clearTimeout(t);
  }, [resendIn]);

  const fail = (e: unknown) => {
    if (e instanceof AuthError) {
      setError(e.message);
      if (e.retryAfter) setResendIn(e.retryAfter);
    } else setError("خطای غیرمنتظره رخ داد. دوباره تلاش کنید.");
  };

  const requestCode = async () => {
    setBusy(true);
    setError(null);
    try {
      const c = await startOtp(phone);
      setChallenge(c);
      setResendIn(c.resend_after_seconds);
      setCode("");
      setStep("code");
    } catch (e) {
      fail(e);
    } finally {
      setBusy(false);
    }
  };

  const submitCode = async () => {
    if (!challenge) return;
    setBusy(true);
    setError(null);
    try {
      await verifyOtp(challenge.challenge_id, phone, code);
      done();
    } catch (e) {
      fail(e);
    } finally {
      setBusy(false);
    }
  };

  const loginWithPasskey = async () => {
    cancelPasskeyAutofill();
    setBusy(true);
    setError(null);
    try {
      await passkeyLogin(false);
      done();
    } catch (e) {
      fail(e);
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="w-full max-w-md bg-slate-900/80 border border-slate-800 rounded-2xl p-7 shadow-2xl space-y-6">
      <div className="space-y-2 text-center">
        <div className="w-12 h-12 mx-auto rounded-xl bg-emerald-500/10 border border-emerald-500/30 flex items-center justify-center">
          <ShieldCheck className="w-6 h-6 text-emerald-400" />
        </div>
        <h1 className="text-xl font-extrabold text-white">ورود یا ثبت‌نام</h1>
        <p className="text-xs text-slate-400">با شماره موبایل وارد شوید؛ اگر حساب ندارید، همین حالا ساخته می‌شود.</p>
      </div>

      {step === "phone" ? (
        <form
          className="space-y-4"
          onSubmit={(e) => {
            e.preventDefault();
            requestCode();
          }}
        >
          <label className="block space-y-1.5">
            <span className="text-xs font-semibold text-slate-300">شماره موبایل</span>
            <div className="relative">
              <Smartphone className="w-4 h-4 text-slate-500 absolute left-3 top-1/2 -translate-y-1/2" />
              <input
                dir="ltr"
                inputMode="tel"
                autoComplete="username webauthn"
                placeholder="09123456789"
                value={phone}
                onChange={(e) => setPhone(e.target.value)}
                className="w-full bg-slate-950 border border-slate-700 rounded-xl pl-9 pr-3 py-3 text-sm text-slate-100 tracking-wider focus:outline-none focus:border-emerald-500"
                required
              />
            </div>
          </label>
          <button
            type="submit"
            disabled={busy || phone.trim().length < 10}
            className="w-full py-3 rounded-xl bg-emerald-600 hover:bg-emerald-500 disabled:opacity-50 text-white text-sm font-bold flex items-center justify-center gap-2 transition"
          >
            {busy && <Loader2 className="w-4 h-4 animate-spin" />}
            دریافت کد تأیید
          </button>
        </form>
      ) : (
        <form
          className="space-y-4"
          onSubmit={(e) => {
            e.preventDefault();
            submitCode();
          }}
        >
          <p className="text-xs text-slate-400">
            کد ۶ رقمی به <span dir="ltr" className="font-bold text-slate-200">{phone}</span> پیامک شد.{" "}
            <button type="button" onClick={() => setStep("phone")} className="text-emerald-400 underline underline-offset-4">
              تغییر شماره
            </button>
          </p>
          <input
            dir="ltr"
            inputMode="numeric"
            autoComplete="one-time-code"
            maxLength={6}
            placeholder="------"
            value={code}
            onChange={(e) => setCode(e.target.value)}
            className="w-full bg-slate-950 border border-slate-700 rounded-xl px-3 py-3 text-center text-2xl tracking-[0.6em] text-slate-100 focus:outline-none focus:border-emerald-500"
            autoFocus
            required
          />
          <button
            type="submit"
            disabled={busy || code.trim().length !== 6}
            className="w-full py-3 rounded-xl bg-emerald-600 hover:bg-emerald-500 disabled:opacity-50 text-white text-sm font-bold flex items-center justify-center gap-2 transition"
          >
            {busy && <Loader2 className="w-4 h-4 animate-spin" />}
            تأیید و ورود
          </button>
          <button
            type="button"
            disabled={busy || resendIn > 0}
            onClick={requestCode}
            className="w-full text-xs text-slate-400 hover:text-white disabled:opacity-60"
          >
            {resendIn > 0 ? `ارسال مجدد کد تا ${resendIn} ثانیه دیگر` : "ارسال مجدد کد"}
          </button>
        </form>
      )}

      {error && (
        <div role="alert" className="p-3 rounded-lg bg-rose-950/60 border border-rose-500/50 text-xs text-rose-200">
          {error}
        </div>
      )}

      {canPasskey && (
        <div className="space-y-3">
          <div className="flex items-center gap-3 text-[11px] text-slate-500">
            <span className="flex-1 h-px bg-slate-800" />
            یا
            <span className="flex-1 h-px bg-slate-800" />
          </div>
          <button
            type="button"
            onClick={loginWithPasskey}
            disabled={busy}
            className="w-full py-3 rounded-xl bg-slate-800 hover:bg-slate-700 border border-slate-700 text-slate-100 text-sm font-semibold flex items-center justify-center gap-2 transition"
          >
            <KeyRound className="w-4 h-4 text-emerald-400" />
            ورود با کلید عبور (Passkey)
          </button>
        </div>
      )}
    </div>
  );
}
