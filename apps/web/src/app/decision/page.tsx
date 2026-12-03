import Link from "next/link";
import { ArrowRight, Compass } from "lucide-react";

export default function DecisionPage() {
  return (
    <div className="max-w-7xl mx-auto px-4 sm:px-6 lg:px-8 py-10 space-y-8">
      <Link href="/" className="inline-flex items-center gap-1.5 text-xs text-slate-400 hover:text-white transition">
        <ArrowRight className="w-3.5 h-3.5" />
        <span>بازگشت به تصمیم‌گیری اصلی</span>
      </Link>
      <div className="space-y-3">
        <h1 className="text-3xl font-black text-white flex items-center gap-3">
          <Compass className="w-8 h-8 text-emerald-400" />
          <span>فرمول محاسبه Value Score در موتور تصمیم</span>
        </h1>
        <p className="text-slate-400 text-sm max-w-3xl leading-relaxed">
          الگوریتم تصمیم‌گیری ارزش پیشنهادی را بر اساس فرمول وزن‌دار زیر برای بازار ایران محاسبه می‌کند:
        </p>
      </div>

      <div className="p-6 rounded-2xl bg-slate-900 border border-slate-800 space-y-4">
        <div className="text-sm font-mono text-emerald-400 bg-slate-950 p-4 rounded-xl border border-slate-800">
          Value Score = (Quality × 0.20) + (Price Stability × 0.20) + (Warranty × 0.15) + (Trust × 0.25) + (Availability × 0.10) + (Delivery Time × 0.10)
        </div>
        <p className="text-xs text-slate-400 leading-relaxed">
          در این فرمول، ضریب اعتماد (Trust) بالاترین وزن (۲۵٪) و ثبات قیمت (Price Stability) بیست درصد وزن را تشکیل می‌دهند تا خریدار ایرانی در شرایط تورمی با بیشترین اطمینان و کمترین ریسک ممکن خرید کند.
        </p>
      </div>
    </div>
  );
}
