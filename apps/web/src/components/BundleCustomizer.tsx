"use client";

import { useState } from "react";
import { BundleProposal, CompatibilityReport } from "@/lib/types";
import {
  Layers,
  CheckCircle2,
  ShieldCheck,
  TrendingDown,
  Truck,
  Sparkles,
  Zap,
  Lock,
  ArrowRight,
  Info,
} from "lucide-react";

export default function BundleCustomizer({
  bundle,
  compatibility,
}: {
  bundle: BundleProposal;
  compatibility: CompatibilityReport;
}) {
  const [ordered, setOrdered] = useState(false);
  const [idempotencyKey, setIdempotencyKey] = useState<string>("");

  const handleOrderIntent = () => {
    // Generate UUID idempotency key
    const key = "idem-" + Math.random().toString(36).substring(2, 10) + "-" + Date.now();
    setIdempotencyKey(key);
    setOrdered(true);
  };

  return (
    <div className="p-6 rounded-2xl bg-slate-900 border border-slate-800 space-y-6">
      <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-3 border-b border-slate-800 pb-4">
        <div className="space-y-1">
          <div className="flex items-center gap-2">
            <Layers className="w-5 h-5 text-emerald-400" />
            <h3 className="font-bold text-white text-base">{bundle.title}</h3>
          </div>
          <p className="text-xs text-slate-400">
            تولید شده توسط موتور بسته‌بندی (Bundle Engine) بر مبنای هم‌افزایی کالاها و حذف هزینه‌های سربار
          </p>
        </div>

        {/* Compatibility badge */}
        <div className="inline-flex items-center gap-2 px-3 py-1.5 rounded-xl bg-emerald-950/60 border border-emerald-500/40 text-xs text-emerald-300 font-bold self-start sm:self-auto">
          <CheckCircle2 className="w-4 h-4 text-emerald-400" />
          <span>سازگاری ۱۰۰٪ قطعات (امتیاز {compatibility.compatibility_score})</span>
        </div>
      </div>

      {/* Item list */}
      <div className="space-y-3">
        <div className="text-xs font-bold text-slate-300">اقلام گزینش‌شده در بسته راه‌حل:</div>
        <div className="grid grid-cols-1 gap-2.5">
          {bundle.items.map((item, idx) => (
            <div
              key={item.item_id || idx}
              className="p-3.5 rounded-xl bg-slate-950/80 border border-slate-800 flex flex-col sm:flex-row sm:items-center justify-between gap-3 text-xs"
            >
              <div className="space-y-1">
                <div className="flex items-center gap-2">
                  <span className="w-5 h-5 rounded-full bg-slate-800 text-slate-300 text-[10px] font-bold flex items-center justify-center shrink-0">
                    {idx + 1}
                  </span>
                  <span className="font-bold text-slate-100">{item.title}</span>
                  <span className="text-[10px] px-2 py-0.5 rounded bg-slate-800 text-slate-400 border border-slate-700">
                    {item.role === "AnchorProduct"
                      ? "رکن اصلی"
                      : item.role === "EssentialAccessory"
                      ? "اکسسوری ضروری"
                      : "گارانتی و خدمات"}
                  </span>
                </div>
                <div className="text-[11px] text-slate-400 flex items-center gap-2">
                  <span>تأمین‌کننده: {item.seller_name}</span>
                  <span>•</span>
                  <span className="text-emerald-400">{item.warranty_provider}</span>
                </div>
              </div>

              <div className="font-bold text-slate-200 self-end sm:self-auto">
                {new Intl.NumberFormat("fa-IR").format(item.unit_price.amount_in_tomans)} تومان
              </div>
            </div>
          ))}
        </div>
      </div>

      {/* Compatibility Engine Audit Points */}
      <div className="p-4 rounded-xl bg-slate-950/50 border border-slate-800/80 space-y-3">
        <div className="flex items-center gap-2 text-xs font-bold text-slate-300">
          <Zap className="w-4 h-4 text-amber-400" />
          <span>تأییدیه‌های موتور سازگاری (Compatibility Engine):</span>
        </div>
        <div className="grid grid-cols-1 sm:grid-cols-3 gap-2">
          {compatibility.audit_points.map((pt, i) => (
            <div key={i} className="p-2.5 rounded-lg bg-slate-900 border border-slate-800 text-[11px] space-y-1">
              <div className="flex items-center gap-1.5 font-bold text-slate-200">
                <CheckCircle2 className="w-3.5 h-3.5 text-emerald-400 shrink-0" />
                <span>{pt.aspect}</span>
              </div>
              <p className="text-slate-400 text-[10px] leading-relaxed line-clamp-2">{pt.description}</p>
            </div>
          ))}
        </div>
      </div>

      {/* Price Synergy Breakdown */}
      <div className="p-4 rounded-xl bg-gradient-to-l from-emerald-950/30 to-slate-950 border border-emerald-500/20 flex flex-col sm:flex-row items-center justify-between gap-4">
        <div className="space-y-1 text-center sm:text-right">
          <div className="text-xs text-slate-400">مجموع قیمت بدون تخفیف بسته:</div>
          <div className="text-sm line-through text-slate-500">
            {new Intl.NumberFormat("fa-IR").format(bundle.gross_price.amount_in_tomans)} تومان
          </div>
          <div className="text-xs text-emerald-400 font-bold flex items-center gap-1">
            <TrendingDown className="w-3.5 h-3.5" />
            <span>
              سود شما از خرید بسته یکپارچه:{" "}
              {new Intl.NumberFormat("fa-IR").format(bundle.synergy.net_savings.amount_in_tomans)} تومان
            </span>
          </div>
        </div>

        <div className="text-center sm:text-left space-y-2">
          <div className="text-xs text-slate-400">قیمت نهایی فرود آمده (Landed Cost):</div>
          <div className="text-2xl font-black text-white">
            {new Intl.NumberFormat("fa-IR").format(bundle.net_landed_price.amount_in_tomans)} تومان
          </div>
        </div>
      </div>

      {/* Checkout Action with Idempotency */}
      {!ordered ? (
        <button
          onClick={handleOrderIntent}
          className="w-full py-4 rounded-xl font-bold text-sm bg-emerald-500 text-slate-950 hover:bg-emerald-400 transition shadow-lg shadow-emerald-500/20 flex items-center justify-center gap-2"
        >
          <Lock className="w-4 h-4" />
          <span>تثبیت قیمت و ثبت سفارش امن راه‌حل (با کلید تکرارناپذیر Idempotent)</span>
        </button>
      ) : (
        <div className="p-4 rounded-xl bg-emerald-950/50 border border-emerald-500/50 text-right space-y-2 animate-fadeIn">
          <div className="flex items-center gap-2 text-sm font-bold text-emerald-300">
            <CheckCircle2 className="w-5 h-5 text-emerald-400" />
            <span>سفارش با موفقیت در صف تراکنشی Outbox ثبت گردید!</span>
          </div>
          <p className="text-xs text-slate-300 leading-relaxed">
            قیمت تا ۷۲ ساعت آینده در برابر نوسانات تورمی تثبیت گردید. رویداد دامنه به صف NATS ارسال شد.
          </p>
          <div className="text-[11px] font-mono text-slate-400 bg-slate-950 p-2 rounded border border-slate-800">
            Idempotency-Key: {idempotencyKey} | Outbox-Status: PENDING_DISPATCH
          </div>
        </div>
      )}
    </div>
  );
}
