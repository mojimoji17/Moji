"use client";

import Link from "next/link";
import { useState } from "react";
import { BundleProposal, CompatibilityReport, NeedCategory, SolutionBundle, StructuredIntent } from "@/lib/types";
import { composeSolutionBundle, evaluateIntent, fetchCompatibilityReport } from "@/lib/api";
import SolutionCard from "@/components/SolutionCard";
import BundleCustomizer from "@/components/BundleCustomizer";
import { AIIntentInput } from "@/components/AIIntentInput";
import { CheckoutModal } from "@/components/CheckoutModal";
import {
  GraduationCap,
  HeartHandshake,
  Store,
  Gift,
  Baby,
  Briefcase,
  Sparkles,
  SlidersHorizontal,
  CheckCircle,
  HelpCircle,
  TrendingDown,
  ShieldAlert,
  ShieldCheck,
  FolderKanban,
  UploadCloud,
  ArrowLeft,
} from "lucide-react";

const NEEDS: { id: NeedCategory; label: string; icon: any; desc: string; defaultBudget: number }[] = [
  {
    id: "StudentStudy",
    label: "برای دانشجو / تحصیل",
    icon: GraduationCap,
    desc: "لپ‌تاپ، تبلت یا ابزار کار با دوام شارژ بالا و بودجه معقول",
    defaultBudget: 28000000,
  },
  {
    id: "DowryPreparation",
    label: "برای جهیزیه",
    icon: HeartHandshake,
    desc: "پک هماهنگ و با گارانتی معتبر قطعات ضروری بدون واسطه",
    defaultBudget: 85000000,
  },
  {
    id: "ShopSetup",
    label: "برای مغازه و فروشگاه",
    icon: Store,
    desc: "تجهیزات صندوق، بارکدخوان و سیستم مالی اقتصادی",
    defaultBudget: 42000000,
  },
  {
    id: "BirthdayGift",
    label: "برای هدیه تولد",
    icon: Gift,
    desc: "بهترین انتخاب ماندگار در محدوده بودجه مشخص شما",
    defaultBudget: 15000000,
  },
  {
    id: "BabyArrival",
    label: "برای نوزاد (سیسمونی)",
    icon: Baby,
    desc: "لوازم بهداشتی و ایمنی استاندارد با تأییدیه اصالت",
    defaultBudget: 35000000,
  },
  {
    id: "FreelancerWorkstation",
    label: "برای کار فریلنسری",
    icon: Briefcase,
    desc: "تجهیز محیط کار بهینه، مانیتور و ارگونومی استاندارد",
    defaultBudget: 55000000,
  },
];

export default function HomePage() {
  const [selectedNeed, setSelectedNeed] = useState<NeedCategory>("StudentStudy");
  const [budget, setBudget] = useState<number>(20000000);
  const [contextText, setContextText] = useState<string>("دانشجو هستم. بودجه ۲۰ میلیون. دوربین مهم نیست. باتری مهم است.");
  const [loading, setLoading] = useState<boolean>(false);
  const [isCheckoutOpen, setIsCheckoutOpen] = useState<boolean>(false);
  const [results, setResults] = useState<{
    recommended: SolutionBundle;
    alternative?: SolutionBundle;
    bundleProposal?: BundleProposal;
    compatibilityReport?: CompatibilityReport;
  } | null>(null);

  const handleNeedChange = (need: typeof NEEDS[0]) => {
    setSelectedNeed(need.id);
    setBudget(need.defaultBudget);
  };

  const handleEvaluate = async (overrideBudget?: number, overrideContext?: string) => {
    setLoading(true);
    const targetBudget = overrideBudget || budget;
    const targetContext = overrideContext || contextText;

    try {
      const [res, bundleProp, compatReport] = await Promise.all([
        evaluateIntent({
          maxBudgetTomans: targetBudget,
          primaryNeed: selectedNeed,
          userContext: targetContext,
        }),
        composeSolutionBundle({
          needCategory: selectedNeed,
          budgetTomans: targetBudget,
          userContext: targetContext,
        }),
        fetchCompatibilityReport(["PrimaryDevice", "PowerDelivery", "ErgonomicCarry"]),
      ]);

      setResults({
        recommended: res.recommended_bundles[0],
        alternative: res.economic_alternative,
        bundleProposal: bundleProp,
        compatibilityReport: compatReport,
      });
    } finally {
      setLoading(false);
    }
  };

  const handleIntentResolved = (intent: StructuredIntent) => {
    if (intent.extracted_budget) {
      setBudget(intent.extracted_budget.amount_in_tomans);
    }
    const derivedContext = [
      intent.recognized_persona,
      ...intent.positive_priorities.map((p) => p.attribute),
      ...intent.negative_priorities.map((n) => `بدون ${n.attribute}`),
    ].filter(Boolean).join("، ");

    setContextText(derivedContext);
    handleEvaluate(intent.extracted_budget?.amount_in_tomans, derivedContext);
  };

  return (
    <div className="max-w-7xl mx-auto px-4 sm:px-6 lg:px-8 py-10 space-y-12">
      {/* Hero section */}
      <section className="text-center space-y-4 max-w-3xl mx-auto">
        <div className="inline-flex items-center gap-2 px-3.5 py-1.5 rounded-full bg-slate-900 border border-slate-800 text-xs text-slate-300">
          <Sparkles className="w-4 h-4 text-emerald-400" />
          <span>تغییر الگوی تجارت آنلاین ایران: از جستجوی کالا به سیستم تصمیم‌گیری راه‌حل</span>
        </div>
        <h1 className="text-3xl sm:text-5xl font-black tracking-tight text-white leading-tight">
          امروز دنبال حل چه نیازی هستی؟
        </h1>
        <p className="text-slate-400 text-sm sm:text-base leading-relaxed">
          در پلتفرم Moji، نیازی به جستجو در میان هزاران کالای تکراری نیست. نیاز و بودجه‌تان را مشخص کنید؛ موتور هوشمند بر اساس رفتار واقعی فروشندگان، ثبات قیمت و ضریب اعتماد بهترین بسته راه‌حل را به شما پیشنهاد می‌دهد.
        </p>
      </section>

      {/* AI Intent Orchestrator Input Bar */}
      <section>
        <AIIntentInput onIntentResolved={handleIntentResolved} isLoading={loading} />
      </section>

      {/* Need Selection Grid */}
      <section className="space-y-4">
        <div className="flex items-center gap-2 text-sm font-bold text-slate-200">
          <HelpCircle className="w-4 h-4 text-emerald-400" />
          <span>یا از میان سناریوهای رایج انتخاب کنید:</span>
        </div>

        <div className="grid grid-cols-2 md:grid-cols-3 lg:grid-cols-6 gap-3">
          {NEEDS.map((item) => {
            const Icon = item.icon;
            const isSelected = selectedNeed === item.id;
            return (
              <button
                key={item.id}
                onClick={() => handleNeedChange(item)}
                className={`p-4 rounded-xl text-right transition-all flex flex-col justify-between h-36 ${
                  isSelected
                    ? "bg-emerald-950/40 border-2 border-emerald-500 shadow-lg shadow-emerald-500/10 text-white"
                    : "bg-slate-900/80 border border-slate-800 hover:border-slate-700 text-slate-300"
                }`}
              >
                <div className={`w-9 h-9 rounded-lg flex items-center justify-center ${isSelected ? "bg-emerald-500 text-slate-950 font-bold" : "bg-slate-800 text-slate-400"}`}>
                  <Icon className="w-5 h-5" />
                </div>
                <div>
                  <div className="text-xs font-bold leading-snug">{item.label}</div>
                  <div className="text-[10px] text-slate-400 mt-1 line-clamp-2">{item.desc}</div>
                </div>
              </button>
            );
          })}
        </div>
      </section>

      {/* Budget & Context Engine Panel */}
      <section className="p-6 rounded-2xl bg-slate-900/70 border border-slate-800 space-y-6">
        <div className="flex items-center gap-2 text-sm font-bold text-slate-200">
          <SlidersHorizontal className="w-4 h-4 text-emerald-400" />
          <span>تنظیم دستی بودجه و متغیرهای زمینه (Context):</span>
        </div>

        <div className="grid grid-cols-1 lg:grid-cols-2 gap-8">
          {/* Budget Tuner */}
          <div className="space-y-3 bg-slate-950/50 p-5 rounded-xl border border-slate-800/80">
            <div className="flex items-center justify-between">
              <span className="text-xs text-slate-400">سقف بودجه مدنظر شما:</span>
              <span className="text-xl font-black text-emerald-400">
                {new Intl.NumberFormat("fa-IR").format(budget)} تومان
              </span>
            </div>
            <input
              type="range"
              min="5000000"
              max="150000000"
              step="1000000"
              value={budget}
              onChange={(e) => setBudget(Number(e.target.value))}
              className="w-full accent-emerald-500 cursor-pointer"
            />
            <div className="flex justify-between text-[11px] text-slate-500">
              <span>۵ میلیون تومان</span>
              <span>۱۵۰ میلیون تومان</span>
            </div>
            <div className="flex items-center gap-2 text-xs text-amber-400 bg-amber-950/30 p-2.5 rounded-lg border border-amber-800/30 mt-3">
              <TrendingDown className="w-4 h-4 shrink-0" />
              <span>موتور بودجه نوسان تورمی کالا را محاسبه کرده و پایداری قیمت فروشنده را ملاک قرار می‌دهد.</span>
            </div>
          </div>

          {/* Context Input */}
          <div className="space-y-3 bg-slate-950/50 p-5 rounded-xl border border-slate-800/80">
            <label className="block text-xs text-slate-400">
              شرایط استفاده و اولویت‌ها:
            </label>
            <textarea
              rows={3}
              value={contextText}
              onChange={(e) => setContextText(e.target.value)}
              className="w-full bg-slate-900 border border-slate-800 rounded-lg p-3 text-xs text-slate-200 focus:outline-none focus:border-emerald-500 leading-relaxed"
              placeholder="مثلاً: باتری مهم است، برای کاربری روزانه می‌خواهم، گارانتی معتبر الزامی است..."
            />
          </div>
        </div>

        <div className="text-center pt-2">
          <button
            onClick={() => handleEvaluate()}
            disabled={loading}
            className="w-full sm:w-auto px-10 py-4 rounded-xl font-bold text-sm bg-gradient-to-r from-emerald-500 to-indigo-600 text-white hover:from-emerald-400 hover:to-indigo-500 transition shadow-xl shadow-emerald-500/25 flex items-center justify-center gap-2 mx-auto disabled:opacity-50"
          >
            <Sparkles className="w-5 h-5 text-white" />
            <span>{loading ? "در حال اجرای الگوریتم Value Scorer و موتور تصمیم..." : "استخراج بسته راه‌حل هوشمند"}</span>
          </button>
        </div>
      </section>

      {/* Results Section */}
      {results && (
        <section className="space-y-8 pt-4 animate-fadeIn">
          <div className="flex items-center justify-between border-b border-slate-800 pb-3">
            <div className="flex items-center gap-2">
              <CheckCircle className="w-5 h-5 text-emerald-400" />
              <h2 className="text-lg font-bold text-white">راه‌حل‌های استخراج‌شده توسط موتور تصمیم</h2>
            </div>
            {results.bundleProposal && (
              <button
                onClick={() => setIsCheckoutOpen(true)}
                className="inline-flex items-center gap-2 px-4 py-2 bg-emerald-600 hover:bg-emerald-500 text-white font-bold text-xs rounded-xl shadow-lg shadow-emerald-600/30 transition-all"
              >
                <ShieldCheck className="w-4 h-4" />
                <span>قفل قیمت و تأیید فاکتور ۳۰ دقیقه‌ای</span>
              </button>
            )}
          </div>

          <div className="grid grid-cols-1 lg:grid-cols-2 gap-8 items-start">
            <SolutionCard bundle={results.recommended} isAlternative={false} />
            {results.alternative && (
              <SolutionCard bundle={results.alternative} isAlternative={true} />
            )}
          </div>

          {/* Detailed Bundle & Compatibility Customizer */}
          {results.bundleProposal && results.compatibilityReport && (
            <div className="space-y-4 pt-4">
              <div className="flex items-center justify-between">
                <div className="flex items-center gap-2">
                  <Sparkles className="w-4 h-4 text-emerald-400" />
                  <h3 className="text-base font-bold text-white">
                    هم‌افزایی اقلام، تطابق فنی و بررسی اجزای بسته
                  </h3>
                </div>
                <button
                  onClick={() => setIsCheckoutOpen(true)}
                  className="text-xs text-indigo-400 hover:text-indigo-300 font-medium underline"
                >
                  ثبت سفارش با تضمین Outbox →
                </button>
              </div>
              <BundleCustomizer
                bundle={results.bundleProposal}
                compatibility={results.compatibilityReport}
              />
            </div>
          )}
        </section>
      )}

      {/* Checkout Modal */}
      {results?.bundleProposal && (
        <CheckoutModal
          bundle={results.bundleProposal}
          isOpen={isCheckoutOpen}
          onClose={() => setIsCheckoutOpen(false)}
        />
      )}

      {/* Phase 2: Project Commerce & Seller Ingestion Showcase */}
      <section className="p-8 rounded-2xl bg-gradient-to-r from-navy-900 via-navy-950 to-slate-900 border border-slate-800 space-y-6">
        <div className="flex flex-col md:flex-row md:items-center justify-between gap-4 border-b border-slate-800 pb-5">
          <div>
            <div className="inline-flex items-center gap-2 px-3 py-1 rounded-full text-xs font-semibold bg-brand-500/10 text-brand-400 border border-brand-500/20 mb-2">
              <Sparkles className="w-3.5 h-3.5" />
              توسعه فاز ۲: خرید پروژه‌محور و زیرساخت فروشندگان خرد
            </div>
            <h3 className="text-xl font-bold text-white">
              گذار از خرید مقطعی به پروژه‌های کلان و اتصال بازار اجتماعی
            </h3>
          </div>
          <span className="text-xs text-slate-400">
            طراحی اختصاصی برای حل معضل تورم و خریدهای چندمرحله‌ای
          </span>
        </div>

        <div className="grid grid-cols-1 md:grid-cols-2 gap-6">
          <Link
            href="/projects"
            className="group p-5 rounded-xl bg-navy-950/60 border border-slate-800 hover:border-brand-500/50 transition space-y-3 flex flex-col justify-between"
          >
            <div className="space-y-2">
              <div className="flex items-center justify-between">
                <span className="p-2 rounded-lg bg-brand-500/10 text-brand-400 border border-brand-500/20">
                  <FolderKanban className="w-5 h-5" />
                </span>
                <span className="text-xs text-brand-400 group-hover:translate-x-1 transition-transform flex items-center gap-1 font-semibold">
                  ورود به پنل پروژه‌ها <ArrowLeft className="w-3.5 h-3.5" />
                </span>
              </div>
              <h4 className="text-base font-bold text-white group-hover:text-brand-300 transition">
                پروژه‌های خرید مرحله‌ای (جهیزیه، سیسمونی، تجهیز دفتر)
              </h4>
              <p className="text-xs text-slate-400 leading-relaxed">
                مدیریت جامع اهداف خرید بزرگ همراه با رادار ریسک تورم، هشدار زودهنگام کالاهای حساس به نرخ ارز و شبیه‌ساز اقساط غیرانحصاری.
              </p>
            </div>
            <div className="pt-3 border-t border-slate-800/80 flex items-center gap-3 text-[11px] text-slate-500">
              <span>مدیریت مرحله‌ای</span>
              <span>•</span>
              <span>کاهش ریسک افزایش قیمت</span>
              <span>•</span>
              <span>تسهیلات شفاف</span>
            </div>
          </Link>

          <Link
            href="/seller/ingest"
            className="group p-5 rounded-xl bg-navy-950/60 border border-slate-800 hover:border-purple-500/50 transition space-y-3 flex flex-col justify-between"
          >
            <div className="space-y-2">
              <div className="flex items-center justify-between">
                <span className="p-2 rounded-lg bg-purple-500/10 text-purple-400 border border-purple-500/20">
                  <UploadCloud className="w-5 h-5" />
                </span>
                <span className="text-xs text-purple-400 group-hover:translate-x-1 transition-transform flex items-center gap-1 font-semibold">
                  آزمایش نرمال‌ساز <ArrowLeft className="w-3.5 h-3.5" />
                </span>
              </div>
              <h4 className="text-base font-bold text-white group-hover:text-purple-300 transition">
                خط لوله نرمال‌سازی فروشندگان اینستاگرام و تلگرام
              </h4>
              <p className="text-xs text-slate-400 leading-relaxed">
                تبدیل خودکار لیست‌های نامنظم متنی، قیمت‌های متغیر، واحدهای ریال/تومان و استعلام موجودی به کاتالوگ ساختاریافته و استاندارد.
              </p>
            </div>
            <div className="pt-3 border-t border-slate-800/80 flex items-center gap-3 text-[11px] text-slate-500">
              <span>ورودی انعطاف‌پذیر</span>
              <span>•</span>
              <span>محاسبه ضریب اعتماد</span>
              <span>•</span>
              <span>اتصال به گراف دانش</span>
            </div>
          </Link>
        </div>
      </section>

      {/* Why Moji OS vs Old Category E-commerce */}
      <section className="mt-16 p-8 rounded-2xl bg-gradient-to-b from-slate-900 to-slate-950 border border-slate-800">
        <h3 className="text-xl font-bold text-white text-center mb-8">
          تفاوت اساسی Commerce OS ایران با فروشگاه‌های سنتی
        </h3>
        <div className="grid grid-cols-1 md:grid-cols-2 gap-6">
          <div className="p-5 rounded-xl bg-slate-950/60 border border-red-500/20 space-y-3">
            <div className="flex items-center gap-2 text-red-400 font-bold text-sm">
              <ShieldAlert className="w-5 h-5" />
              <span>مدل سنتی (دیجی‌کالا و سایرین)</span>
            </div>
            <ul className="text-xs text-slate-400 space-y-2 leading-relaxed list-disc list-inside">
              <li>Category → Product: کاربر باید از پیش بداند چه می‌خواهد.</li>
              <li>سرچ بار سنتی با نمایش هزاران نتیجه گیج‌کننده و کالای ناموجود.</li>
              <li>سیستم امتیازدهی بر پایه نظرات سطحی و ستاره‌هایی که به‌راحتی دستکاری می‌شوند.</li>
              <li>نادیده گرفتن نوسان تورمی و عدم پیشنهاد جایگزین اقتصادی.</li>
            </ul>
          </div>

          <div className="p-5 rounded-xl bg-slate-950/60 border border-emerald-500/30 space-y-3">
            <div className="flex items-center gap-2 text-emerald-400 font-bold text-sm">
              <Sparkles className="w-5 h-5" />
              <span>پلتفرم تصمیم‌گیری Moji</span>
            </div>
            <ul className="text-xs text-slate-300 space-y-2 leading-relaxed list-disc list-inside">
              <li>Need → Budget → Context → Solution: فروش راه‌حل به جای فروش کالا.</li>
              <li>Trust Score واقعی مبتنی بر رفتار عملی فروشنده (سرعت ارسال، نرخ مرجوعی، ثبات قیمت).</li>
              <li>Value Score جامع که کیفیت، اصالت، گارانتی و هزینه کل فرود آمده را ترکیب می‌کند.</li>
              <li>طراحی بومی برای اقتصاد تورمی و خرید بسته‌ای بدون سردرگمی.</li>
            </ul>
          </div>
        </div>
      </section>
    </div>
  );
}
