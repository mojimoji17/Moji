import { SolutionBundle } from "@/lib/types";
import ValueScoreBadge from "./ValueScoreBadge";
import { PackageCheck, Store, ShieldCheck, ArrowLeft } from "lucide-react";

interface Props {
  bundle: SolutionBundle;
  isAlternative?: boolean;
}

export default function SolutionCard({ bundle, isAlternative = false }: Props) {
  const formattedPrice = new Intl.NumberFormat("fa-IR").format(bundle.total_price.amount_in_tomans);

  return (
    <div
      className={`rounded-2xl p-6 transition-all duration-300 ${
        isAlternative
          ? "bg-slate-900/60 border border-slate-700/60"
          : "bg-slate-900 border-2 border-emerald-500/50 shadow-2xl shadow-emerald-500/10"
      }`}
    >
      <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-4 mb-4">
        <div>
          {isAlternative ? (
            <span className="inline-block px-3 py-1 rounded-full text-xs font-semibold bg-amber-500/10 text-amber-400 border border-amber-500/20 mb-2">
              گزینه محافظت اقتصادی در برابر تورم
            </span>
          ) : (
            <span className="inline-block px-3 py-1 rounded-full text-xs font-semibold bg-emerald-500/10 text-emerald-400 border border-emerald-500/20 mb-2">
              پیشنهاد اول موتور تصمیم (Optimal Solution)
            </span>
          )}
          <h3 className="text-lg font-bold text-white">{bundle.title}</h3>
          <p className="text-sm text-slate-400 mt-1">{bundle.description}</p>
        </div>

        <div className="text-left sm:text-right bg-slate-950/60 px-4 py-3 rounded-xl border border-slate-800">
          <div className="text-xs text-slate-400">قیمت نهایی بسته (تضمین پایداری)</div>
          <div className="text-2xl font-black text-emerald-400 mt-1">
            {formattedPrice} <span className="text-xs text-slate-300 font-normal">تومان</span>
          </div>
        </div>
      </div>

      <div className="mb-5">
        <ValueScoreBadge breakdown={bundle.value_breakdown} />
      </div>

      <div className="space-y-3 mb-6">
        <div className="text-xs font-semibold text-slate-400 uppercase tracking-wider">اقلام موجود در این بسته راه‌حل:</div>
        {bundle.items.map((item, idx) => (
          <div key={idx} className="flex flex-col sm:flex-row sm:items-center justify-between p-3.5 rounded-xl bg-slate-950/50 border border-slate-800/80 gap-3">
            <div className="flex items-start gap-3">
              <PackageCheck className="w-5 h-5 text-emerald-400 mt-0.5 shrink-0" />
              <div>
                <div className="text-sm font-medium text-slate-200">{item.name}</div>
                <div className="flex items-center gap-3 mt-1 text-xs text-slate-400">
                  <span className="flex items-center gap-1">
                    <Store className="w-3.5 h-3.5 text-slate-500" /> {item.seller_name}
                  </span>
                  <span className="flex items-center gap-1 text-blue-400">
                    <ShieldCheck className="w-3.5 h-3.5" /> امتیاز اعتماد: {item.seller_trust_score}%
                  </span>
                </div>
              </div>
            </div>
            <div className="text-xs text-emerald-300 bg-emerald-950/40 px-2.5 py-1 rounded border border-emerald-800/50 self-start sm:self-center">
              {item.warranty_info}
            </div>
          </div>
        ))}
      </div>

      <div className="p-3.5 rounded-xl bg-slate-800/40 border border-slate-800 text-xs text-slate-300 leading-relaxed mb-6">
        <strong className="text-white">منطق تصمیم سیستم: </strong>
        {bundle.decision_rationale}
      </div>

      <button className="w-full py-3.5 px-6 rounded-xl font-bold text-sm bg-gradient-to-r from-emerald-500 to-brand-600 text-slate-950 hover:from-emerald-400 hover:to-brand-500 transition shadow-lg shadow-emerald-500/20 flex items-center justify-center gap-2">
        <span>تأیید و اجرای سفارش یکپارچه این بسته</span>
        <ArrowLeft className="w-4 h-4" />
      </button>
    </div>
  );
}
