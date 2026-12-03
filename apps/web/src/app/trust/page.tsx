"use client";

import { useState } from "react";
import { ShieldCheck, CheckCircle2, AlertTriangle, ArrowRight, Activity, Clock, Percent } from "lucide-react";
import Link from "next/link";

export default function TrustPage() {
  const [selectedTier, setSelectedTier] = useState<string>("all");

  const sellers = [
    {
      id: "sel-01",
      name: "بازرگانی امین کالا (تهران)",
      tier: "Tier A (برتر)",
      trustScore: 96.8,
      fulfillmentRate: 99.2,
      onTimeDelivery: 98.0,
      returnRate: 0.8,
      priceStability: 96.0,
      responseTimeHours: 0.4,
      status: "احراز هویت شده • تضمین بازگشت وجه",
    },
    {
      id: "sel-02",
      name: "توزیع مستقیم نوین ابزار (اصفهان)",
      tier: "Tier A (برتر)",
      trustScore: 94.5,
      fulfillmentRate: 98.4,
      onTimeDelivery: 96.5,
      returnRate: 1.2,
      priceStability: 93.5,
      responseTimeHours: 0.8,
      status: "احراز هویت شده • گارانتی رسمی",
    },
    {
      id: "sel-03",
      name: "پخش عمده پایتخت دیجیتال",
      tier: "Tier B (استاندارد)",
      trustScore: 84.0,
      fulfillmentRate: 94.1,
      onTimeDelivery: 91.0,
      returnRate: 3.4,
      priceStability: 87.0,
      responseTimeHours: 2.1,
      status: "تحت ارزیابی دوره‌ای",
    },
  ];

  return (
    <div className="max-w-7xl mx-auto px-4 sm:px-6 lg:px-8 py-10 space-y-10">
      <div className="space-y-3">
        <Link href="/" className="inline-flex items-center gap-1.5 text-xs text-slate-400 hover:text-white transition">
          <ArrowRight className="w-3.5 h-3.5" />
          <span>بازگشت به صفحه اصلی</span>
        </Link>
        <h1 className="text-3xl font-black text-white flex items-center gap-3">
          <ShieldCheck className="w-8 h-8 text-emerald-400" />
          <span>موتور اعتماد رفتاری فروشندگان (Trust Engine)</span>
        </h1>
        <p className="text-slate-400 text-sm max-w-3xl leading-relaxed">
          بزرگ‌ترین معضل تجارت در ایران کمبود اعتماد است. سیستم Moji رتبه‌بندی را بر پایه ستاره‌های نمایشی محاسبه نمی‌کند؛ بلکه شاخص اعتماد از رفتار میدانی و داده‌های عملیاتی فروشنده (تعهد ارسال، نرخ مرجوعی، ثبات قیمت در نوسانات) به‌صورت الگوریتمی استخراج می‌شود.
        </p>
      </div>

      <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
        <div className="p-5 rounded-2xl bg-slate-900 border border-slate-800 space-y-2">
          <div className="flex items-center gap-2 text-xs text-slate-400">
            <Activity className="w-4 h-4 text-emerald-400" />
            <span>معیار ۱: تعهد تأمین و عدم لغو</span>
          </div>
          <div className="text-2xl font-bold text-white">نرخ تحقق بالای ۹۸٪</div>
          <p className="text-xs text-slate-500">فروشندگانی که پس از تغییر قیمت دلار سفارش را لغو می‌کنند به‌سرعت تنزل رتبه می‌یابند.</p>
        </div>

        <div className="p-5 rounded-2xl bg-slate-900 border border-slate-800 space-y-2">
          <div className="flex items-center gap-2 text-xs text-slate-400">
            <Percent className="w-4 h-4 text-blue-400" />
            <span>معیار ۲: نرخ مرجوعی واقعی</span>
          </div>
          <div className="text-2xl font-bold text-white">زیر ۱.۵٪ مرجوعی مجاز</div>
          <p className="text-xs text-slate-500">نرخ مغایرت کالا و نارضایتی مستقیماً امتیاز کل فروشنده را کسر می‌کند.</p>
        </div>

        <div className="p-5 rounded-2xl bg-slate-900 border border-slate-800 space-y-2">
          <div className="flex items-center gap-2 text-xs text-slate-400">
            <Clock className="w-4 h-4 text-amber-400" />
            <span>معیار ۳: سرعت پاسخگویی و رفع اختلاف</span>
          </div>
          <div className="text-2xl font-bold text-white">میانگین زیر ۱ ساعت</div>
          <p className="text-xs text-slate-500">حل سریع مشکل خریدار شرط اصلی ماندن در فهرست فروشندگان برتر است.</p>
        </div>
      </div>

      <div className="space-y-4">
        <h2 className="text-lg font-bold text-white">شفافیت عملکرد فروشندگان در سامانه:</h2>
        <div className="space-y-3">
          {sellers.map((s) => (
            <div key={s.id} className="p-5 rounded-xl bg-slate-900/80 border border-slate-800 flex flex-col md:flex-row md:items-center justify-between gap-4">
              <div className="space-y-1">
                <div className="flex items-center gap-2">
                  <span className="font-bold text-white">{s.name}</span>
                  <span className="text-xs px-2.5 py-0.5 rounded-full bg-slate-800 text-emerald-400 border border-slate-700">
                    {s.tier}
                  </span>
                </div>
                <div className="text-xs text-slate-400">{s.status}</div>
              </div>

              <div className="grid grid-cols-2 sm:grid-cols-4 gap-3 text-xs bg-slate-950/60 p-3 rounded-lg border border-slate-800">
                <div>
                  <span className="text-slate-500 block">تحقق سفارش:</span>
                  <span className="font-bold text-slate-200">{s.fulfillmentRate}%</span>
                </div>
                <div>
                  <span className="text-slate-500 block">ارسال به‌موقع:</span>
                  <span className="font-bold text-slate-200">{s.onTimeDelivery}%</span>
                </div>
                <div>
                  <span className="text-slate-500 block">مرجوعی:</span>
                  <span className="font-bold text-slate-200">{s.returnRate}%</span>
                </div>
                <div>
                  <span className="text-slate-500 block">ثبات قیمت:</span>
                  <span className="font-bold text-slate-200">{s.priceStability}%</span>
                </div>
              </div>

              <div className="text-left md:text-right">
                <span className="text-xs text-slate-400 block">ضریب اعتماد نهایی:</span>
                <span className="text-2xl font-black text-emerald-400">{s.trustScore}</span>
              </div>
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}
