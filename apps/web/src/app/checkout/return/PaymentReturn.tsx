"use client";

import { useCallback, useEffect, useRef, useState } from "react";
import { useSearchParams } from "next/navigation";
import { ApiError, completePayment } from "@/lib/api";
import { PaymentResult } from "@/lib/types";

const MAX_POLLS = 8;

const TONE: Record<string, { icon: string; title: string; box: string }> = {
  CAPTURED: { icon: "✅", title: "پرداخت موفق بود", box: "bg-emerald-950/60 border-emerald-500/50" },
  VERIFYING: { icon: "⏳", title: "در حال تأیید پرداخت", box: "bg-amber-950/50 border-amber-500/50" },
  PENDING: { icon: "⏳", title: "در حال تأیید پرداخت", box: "bg-amber-950/50 border-amber-500/50" },
  REFUND_REQUIRED: { icon: "↩️", title: "مبلغ به شما بازگردانده می‌شود", box: "bg-sky-950/50 border-sky-500/50" },
  NOT_VERIFIED: { icon: "↩️", title: "سفارش قابل تأمین نبود", box: "bg-sky-950/50 border-sky-500/50" },
  FAILED: { icon: "✖️", title: "پرداخت انجام نشد", box: "bg-rose-950/60 border-rose-500/50" },
  EXPIRED: { icon: "✖️", title: "پرداخت تأیید نشد", box: "bg-rose-950/60 border-rose-500/50" },
};

export default function PaymentReturn() {
  const params = useSearchParams();
  // ZarinPal returns ?Authority=...&Status=OK|NOK. Status is a hint only; the server verifies with the bank.
  const authority = params.get("Authority") ?? params.get("authority");
  const hint = params.get("Status") ?? params.get("status");
  const [result, setResult] = useState<PaymentResult | null>(null);
  const [error, setError] = useState<string | null>(null);
  const polls = useRef(0);

  const check = useCallback(async () => {
    if (!authority) return;
    try {
      setError(null);
      const r = await completePayment("zarinpal", authority, hint);
      setResult(r);
      if ((r.status === "VERIFYING" || r.status === "PENDING") && polls.current < MAX_POLLS) {
        polls.current += 1;
        setTimeout(check, Math.min(4000 * polls.current, 15000));
      }
    } catch (e) {
      setError(e instanceof ApiError ? e.message : "بررسی نتیجه پرداخت ناموفق بود.");
    }
  }, [authority, hint]);

  useEffect(() => {
    check();
  }, [check]);

  if (!authority) {
    return <Card icon="⚠️" title="اطلاعات بازگشت از بانک ناقص است" box="bg-rose-950/60 border-rose-500/50" body="اگر مبلغی از حساب شما کسر شده، تأیید نشده و به‌صورت خودکار بازگردانده می‌شود." />;
  }
  if (error) {
    return (
      <Card icon="⚠️" title="نتیجه هنوز مشخص نیست" box="bg-amber-950/50 border-amber-500/50" body={error}>
        <button onClick={check} className="mt-4 px-4 py-2 rounded-lg bg-slate-800 hover:bg-slate-700 text-xs font-semibold">
          بررسی دوباره
        </button>
      </Card>
    );
  }
  if (!result) {
    return <Card icon="⏳" title="در حال بررسی پرداخت با بانک…" box="bg-slate-900 border-slate-700" body="لطفاً این صفحه را نبندید." />;
  }
  const tone = TONE[result.status] ?? TONE.VERIFYING;
  return (
    <Card icon={tone.icon} title={tone.title} box={tone.box} body={result.message}>
      <dl className="mt-4 space-y-1.5 text-xs text-slate-300 text-right">
        <Row k="شماره سفارش" v={result.order_id.slice(0, 8)} mono />
        <Row k="مبلغ" v={`${result.amount_tomans.toLocaleString("fa-IR")} تومان`} />
        {result.ref_id && <Row k="کد پیگیری بانک" v={result.ref_id} mono />}
        {result.card_pan_masked && <Row k="کارت" v={result.card_pan_masked} mono />}
      </dl>
      <a href="/account" className="mt-5 inline-block px-4 py-2 rounded-lg bg-slate-800 hover:bg-slate-700 text-xs font-semibold">
        حساب کاربری من
      </a>
    </Card>
  );
}

function Card({ icon, title, body, box, children }: { icon: string; title: string; body: string; box: string; children?: React.ReactNode }) {
  return (
    <div role="status" aria-live="polite" className={`w-full max-w-md rounded-2xl border p-6 text-center text-slate-100 ${box}`}>
      <span className="text-3xl block mb-2" aria-hidden>{icon}</span>
      <h1 className="text-base font-bold mb-2">{title}</h1>
      <p className="text-xs text-slate-300 leading-6">{body}</p>
      {children}
    </div>
  );
}

function Row({ k, v, mono }: { k: string; v: string; mono?: boolean }) {
  return (
    <div className="flex justify-between gap-4 border-b border-slate-800/60 pb-1">
      <dt className="text-slate-400">{k}</dt>
      <dd className={mono ? "font-mono" : ""} dir={mono ? "ltr" : undefined}>{v}</dd>
    </div>
  );
}
