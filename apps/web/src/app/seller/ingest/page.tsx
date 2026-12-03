"use client";

import { useState } from "react";
import { 
  UploadCloud, 
  FileSpreadsheet, 
  CheckCircle2, 
  AlertCircle, 
  ShieldCheck, 
  Sparkles, 
  RefreshCw,
  SendHorizontal
} from "lucide-react";
import { ingestSellerFeed } from "@/lib/api";
import { IngestionBatchSummary } from "@/lib/types";

const SAMPLE_RAW_DATA = `گوشی سامسونگ گلکسی A54 5G، ۲۲،۵۰۰،۰۰۰ تومان، موجود ۵ عدد، گارانتی ۱۸ ماهه داریا همراه
ماشین لباسشویی پاکشوما ۹ کیلویی - 38 میلیون - موجود 2 عدد - گارانتی ۲۴ ماهه انتخاب
لپ‌تاپ لنوو ThinkPad E14 | 450,000,000 ریال | 1 | گارانتی سازگار ارقام
صندلی اداری نیلپر مدل OCM 850، 12,800,000 تومان، 8، ۳۶ ماه گارانتی نیلپر`;

export default function SellerIngestPage() {
  const [rawText, setRawText] = useState(SAMPLE_RAW_DATA);
  const [loading, setLoading] = useState(false);
  const [summary, setSummary] = useState<IngestionBatchSummary | null>(null);

  const handleNormalize = async () => {
    if (!rawText.trim()) return;
    setLoading(true);
    const result = await ingestSellerFeed(rawText);
    setSummary(result);
    setLoading(false);
  };

  return (
    <div className="min-h-screen py-10 space-y-8">
      {/* Header */}
      <div className="relative overflow-hidden rounded-2xl bg-gradient-to-r from-purple-950/60 via-navy-900 to-slate-900 border border-slate-800 p-8">
        <div className="relative z-10 space-y-3">
          <div className="inline-flex items-center gap-2 px-3 py-1 rounded-full text-xs font-semibold bg-purple-500/10 text-purple-400 border border-purple-500/20">
            <UploadCloud className="w-3.5 h-3.5" />
            خط لوله هوشمند ورودی و نرمال‌سازی فروشندگان (Seller Normalizer Pipeline)
          </div>
          <h1 className="text-2xl sm:text-3xl font-black text-white">
            اتصال فروشندگان اینستاگرام، تلگرام و بازار به کاتالوگ و گراف دانش
          </h1>
          <p className="text-slate-300 text-sm sm:text-base max-w-3xl leading-relaxed">
            بازار ۸۹ همتی فروشگاه‌های شبکه‌های اجتماعی ایران داده‌های ساختاریافته ندارند. خط لوله زیر ورودی‌های متنی، کانال تلگرام، CSV یا اکسل را خوانده، ارقام فارسی/ریال/تومان/میلیون را یکسان‌سازی کرده و با محاسبه امتیاز اعتماد وارد موتور تصمیم می‌کند.
          </p>
        </div>
      </div>

      <div className="grid grid-cols-1 lg:grid-cols-12 gap-8">
        {/* Left Column: Raw Input Area */}
        <div className="lg:col-span-5 space-y-4">
          <div className="flex items-center justify-between">
            <label className="text-sm font-bold text-white flex items-center gap-2">
              <FileSpreadsheet className="w-4 h-4 text-purple-400" />
              ورودی متن خام / شیت اکسل / کاتالوگ فروشنده
            </label>
            <button
              onClick={() => setRawText(SAMPLE_RAW_DATA)}
              className="text-xs text-slate-400 hover:text-white transition flex items-center gap-1"
            >
              <RefreshCw className="w-3 h-3" />
              نمونه پیش‌فرض
            </button>
          </div>

          <div className="relative">
            <textarea
              rows={12}
              value={rawText}
              onChange={(e) => setRawText(e.target.value)}
              placeholder="خطوط متن محصول را وارد کنید (عنوان، قیمت، موجودی، گارانتی)..."
              className="w-full rounded-xl bg-navy-950/70 border border-slate-800 p-4 text-xs font-mono text-slate-200 placeholder:text-slate-600 focus:outline-none focus:border-purple-500 transition leading-relaxed"
            />
          </div>

          <button
            onClick={handleNormalize}
            disabled={loading}
            className="w-full py-3 px-4 rounded-xl font-bold text-xs bg-gradient-to-r from-purple-600 to-brand-600 hover:from-purple-500 hover:to-brand-500 text-white shadow-lg shadow-purple-600/20 transition flex items-center justify-center gap-2"
          >
            {loading ? (
              <>
                <div className="w-4 h-4 border-2 border-white border-t-transparent rounded-full animate-spin" />
                در حال تجزیه و انطباق با گراف دانش...
              </>
            ) : (
              <>
                <SendHorizontal className="w-4 h-4" />
                اجرای خط لوله نرمال‌سازی و ارزیابی اعتماد
              </>
            )}
          </button>
        </div>

        {/* Right Column: Normalized Output */}
        <div className="lg:col-span-7 space-y-4">
          <div className="flex items-center justify-between">
            <h2 className="text-sm font-bold text-white flex items-center gap-2">
              <Sparkles className="w-4 h-4 text-emerald-400" />
              نتایج نرمال‌سازی کاتالوگ استاندارد (Normalized Stream)
            </h2>
            {summary && (
              <span className="text-xs text-slate-400">
                {summary.successfully_normalized} از {summary.total_raw_lines_detected} کالا انطباق یافت
              </span>
            )}
          </div>

          {!summary ? (
            <div className="p-12 rounded-xl bg-navy-950/30 border border-dashed border-slate-800 text-center space-y-3">
              <UploadCloud className="w-8 h-8 text-slate-600 mx-auto" />
              <p className="text-xs text-slate-500">
                با کلیک روی اجرای خط لوله، فرآیند تمیزسازی داده، تبدیل ارز و محاسبه امتیاز اصالت انجام می‌شود.
              </p>
            </div>
          ) : (
            <div className="space-y-4">
              {/* Trust impact badge */}
              <div className="p-4 rounded-xl bg-emerald-500/10 border border-emerald-500/20 flex items-start gap-3">
                <ShieldCheck className="w-5 h-5 text-emerald-400 shrink-0 mt-0.5" />
                <div className="space-y-1">
                  <span className="text-xs font-bold text-emerald-300 block">
                    ارزیابی شفافیت اولیه و تأثیر در Trust Engine:
                  </span>
                  <p className="text-xs text-slate-300 leading-relaxed">
                    {summary.trust_impact_note}
                  </p>
                </div>
              </div>

              {/* Items List */}
              <div className="space-y-3 max-h-[500px] overflow-y-auto pr-1">
                {summary.items.map((item) => (
                  <div
                    key={item.id}
                    className="p-4 rounded-xl bg-navy-900/60 border border-slate-800 space-y-2.5"
                  >
                    <div className="flex items-start justify-between gap-3">
                      <div>
                        <span className="text-[10px] px-2 py-0.5 rounded bg-slate-800 text-brand-400 font-medium">
                          {item.recognized_category}
                        </span>
                        <h3 className="text-sm font-bold text-white mt-1">{item.title}</h3>
                      </div>
                      <div className="text-left shrink-0">
                        <span className="text-sm font-extrabold text-emerald-400 block">
                          {item.standardized_price_tomans.toLocaleString("fa-IR")}
                        </span>
                        <span className="text-[10px] text-slate-400">تومان (یکپارچه شده)</span>
                      </div>
                    </div>

                    <div className="grid grid-cols-2 sm:grid-cols-3 gap-2 text-[11px] text-slate-400 pt-2 border-t border-slate-800/80">
                      <div>
                        <span className="text-slate-500 block">موجودی انبار:</span>
                        <span className="text-slate-200 font-semibold">{item.available_quantity} دستگاه</span>
                      </div>
                      <div>
                        <span className="text-slate-500 block">گارانتی شناسایی‌شده:</span>
                        <span className="text-slate-200 font-semibold truncate block">{item.detected_warranty}</span>
                      </div>
                      <div>
                        <span className="text-slate-500 block">ضریب اطمینان انطباق:</span>
                        <span className="text-emerald-400 font-bold">{(item.confidence_score * 100).toFixed(0)}٪</span>
                      </div>
                    </div>

                    {item.validation_warnings.length > 0 && (
                      <div className="pt-2 text-[10px] text-amber-400 flex items-center gap-1.5">
                        <AlertCircle className="w-3.5 h-3.5 shrink-0" />
                        <span>هشدار: {item.validation_warnings.join("، ")}</span>
                      </div>
                    )}
                  </div>
                ))}
              </div>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
