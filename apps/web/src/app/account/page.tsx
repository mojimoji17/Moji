"use client";

import { useCallback, useEffect, useState } from "react";
import { useRouter } from "next/navigation";
import { KeyRound, Loader2, LogOut, Plus, Trash2, UserRound } from "lucide-react";
import {
  AuthError,
  deletePasskey,
  getSession,
  listPasskeys,
  logout,
  passkeysSupported,
  PasskeySummary,
  registerPasskey,
  ROLE_LABELS,
  UserProfile,
} from "@/lib/auth";

const dateFmt = new Intl.DateTimeFormat("fa-IR", { dateStyle: "medium", timeStyle: "short" });

export default function AccountPage() {
  const router = useRouter();
  const [user, setUser] = useState<UserProfile | null>(null);
  const [passkeys, setPasskeys] = useState<PasskeySummary[]>([]);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [supported, setSupported] = useState(false);

  const load = useCallback(async () => {
    const u = await getSession();
    if (!u) {
      router.replace("/login?next=/account");
      return;
    }
    setUser(u);
    setPasskeys(await listPasskeys().catch(() => []));
    setLoading(false);
  }, [router]);

  useEffect(() => {
    setSupported(passkeysSupported());
    load();
  }, [load]);

  const run = async (fn: () => Promise<void>) => {
    setBusy(true);
    setError(null);
    try {
      await fn();
    } catch (e) {
      setError(e instanceof AuthError ? e.message : "عملیات ناموفق بود.");
    } finally {
      setBusy(false);
    }
  };

  if (loading || !user) {
    return (
      <div className="py-24 flex justify-center">
        <Loader2 className="w-6 h-6 text-emerald-400 animate-spin" />
      </div>
    );
  }

  return (
    <div className="max-w-2xl mx-auto px-4 py-12 space-y-8">
      <section className="bg-slate-900/80 border border-slate-800 rounded-2xl p-6 flex items-center justify-between gap-4">
        <div className="flex items-center gap-4">
          <div className="w-12 h-12 rounded-xl bg-emerald-500/10 border border-emerald-500/30 flex items-center justify-center">
            <UserRound className="w-6 h-6 text-emerald-400" />
          </div>
          <div className="space-y-1">
            <p dir="ltr" className="text-lg font-bold text-white text-right">{user.phone}</p>
            <div className="flex gap-1.5">
              {user.roles.map((r) => (
                <span key={r} className="px-2 py-0.5 rounded-full text-[11px] font-semibold bg-slate-800 text-slate-200 border border-slate-700">
                  {ROLE_LABELS[r]}
                </span>
              ))}
            </div>
          </div>
        </div>
        <button
          onClick={() =>
            run(async () => {
              await logout();
              router.replace("/");
              router.refresh();
            })
          }
          disabled={busy}
          className="inline-flex items-center gap-1.5 px-3 py-2 rounded-lg text-xs text-slate-300 bg-slate-800 hover:bg-slate-700 border border-slate-700"
        >
          <LogOut className="w-4 h-4" />
          خروج
        </button>
      </section>

      <section className="bg-slate-900/80 border border-slate-800 rounded-2xl p-6 space-y-5">
        <div className="flex items-center justify-between gap-4">
          <div>
            <h2 className="text-base font-bold text-white flex items-center gap-2">
              <KeyRound className="w-5 h-5 text-emerald-400" />
              کلیدهای عبور (Passkey)
            </h2>
            <p className="text-xs text-slate-400 mt-1">ورود با اثر انگشت، چهره یا قفل صفحه؛ بدون پیامک و مقاوم در برابر فیشینگ.</p>
          </div>
          {supported && (
            <button
              onClick={() =>
                run(async () => {
                  const created = await registerPasskey(navigator.platform ? `کلید ${navigator.platform}` : "کلید عبور");
                  setPasskeys((p) => [...p, created]);
                })
              }
              disabled={busy}
              className="shrink-0 inline-flex items-center gap-1.5 px-3 py-2 rounded-lg text-xs font-bold bg-emerald-600 hover:bg-emerald-500 disabled:opacity-50 text-white"
            >
              {busy ? <Loader2 className="w-4 h-4 animate-spin" /> : <Plus className="w-4 h-4" />}
              افزودن
            </button>
          )}
        </div>

        {!supported && <p className="text-xs text-amber-300">این مرورگر از کلید عبور پشتیبانی نمی‌کند.</p>}

        {passkeys.length === 0 ? (
          <p className="text-xs text-slate-500 py-4 text-center border border-dashed border-slate-800 rounded-xl">
            هنوز کلید عبوری ثبت نکرده‌اید.
          </p>
        ) : (
          <ul className="divide-y divide-slate-800">
            {passkeys.map((pk) => (
              <li key={pk.id} className="py-3 flex items-center justify-between gap-4">
                <div>
                  <p className="text-sm font-semibold text-slate-100">{pk.name}</p>
                  <p className="text-[11px] text-slate-500">
                    ثبت: {dateFmt.format(new Date(pk.created_at))}
                    {pk.last_used_at && ` • آخرین استفاده: ${dateFmt.format(new Date(pk.last_used_at))}`}
                  </p>
                </div>
                <button
                  aria-label={`حذف ${pk.name}`}
                  onClick={() =>
                    run(async () => {
                      await deletePasskey(pk.id);
                      setPasskeys((p) => p.filter((x) => x.id !== pk.id));
                    })
                  }
                  disabled={busy}
                  className="p-2 rounded-lg text-slate-400 hover:text-rose-300 hover:bg-rose-950/40"
                >
                  <Trash2 className="w-4 h-4" />
                </button>
              </li>
            ))}
          </ul>
        )}

        {error && (
          <div role="alert" className="p-3 rounded-lg bg-rose-950/60 border border-rose-500/50 text-xs text-rose-200">
            {error}
          </div>
        )}
      </section>
    </div>
  );
}
