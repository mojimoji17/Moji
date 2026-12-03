import { ValueScoreBreakdown } from "@/lib/types";
import { Award, TrendingUp, ShieldCheck, CheckCircle2 } from "lucide-react";

interface Props {
  breakdown: ValueScoreBreakdown;
}

export default function ValueScoreBadge({ breakdown }: Props) {
  return (
    <div className="p-4 rounded-xl bg-slate-900/90 border border-slate-800 space-y-3">
      <div className="flex items-center justify-between border-b border-slate-800 pb-2">
        <div className="flex items-center gap-2">
          <Award className="w-5 h-5 text-amber-400" />
          <span className="text-sm font-bold text-white">امتیاز ارزش کل (Value Score)</span>
        </div>
        <div className="text-xl font-black text-emerald-400">
          {breakdown.composite_value_score} <span className="text-xs text-slate-400 font-normal">از ۱۰۰</span>
        </div>
      </div>

      <div className="grid grid-cols-2 sm:grid-cols-3 gap-2 text-xs">
        <div className="bg-slate-800/60 p-2 rounded-lg flex items-center justify-between">
          <span className="text-slate-400 flex items-center gap-1">
            <ShieldCheck className="w-3.5 h-3.5 text-blue-400" /> اعتماد فروشنده:
          </span>
          <span className="font-bold text-slate-200">{breakdown.trust_score}%</span>
        </div>
        <div className="bg-slate-800/60 p-2 rounded-lg flex items-center justify-between">
          <span className="text-slate-400 flex items-center gap-1">
            <TrendingUp className="w-3.5 h-3.5 text-emerald-400" /> ثبات قیمت:
          </span>
          <span className="font-bold text-slate-200">{breakdown.price_stability_score}%</span>
        </div>
        <div className="bg-slate-800/60 p-2 rounded-lg flex items-center justify-between">
          <span className="text-slate-400 flex items-center gap-1">
            <CheckCircle2 className="w-3.5 h-3.5 text-purple-400" /> اصالت و گارانتی:
          </span>
          <span className="font-bold text-slate-200">{breakdown.warranty_score}%</span>
        </div>
      </div>
    </div>
  );
}
