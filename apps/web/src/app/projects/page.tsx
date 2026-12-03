"use client";

import { useEffect, useState } from "react";
import { 
  FolderKanban, 
  TrendingUp, 
  AlertTriangle, 
  ShieldAlert, 
  CheckCircle2, 
  Clock, 
  Coins, 
  Plus, 
  ArrowLeft,
  ChevronDown,
  Sparkles,
  Calculator
} from "lucide-react";
import { fetchProjects, analyzeInflationHedging, simulateInstallments } from "@/lib/api";
import { CommerceProject, InflationHedgingReport, InstallmentSimulationResponse } from "@/lib/types";

export default function ProjectsPage() {
  const [projects, setProjects] = useState<CommerceProject[]>([]);
  const [selectedProject, setSelectedProject] = useState<CommerceProject | null>(null);
  const [hedgingReport, setHedgingReport] = useState<InflationHedgingReport | null>(null);
  const [installmentSim, setInstallmentSim] = useState<InstallmentSimulationResponse | null>(null);
  const [loading, setLoading] = useState(true);
  const [showInstallmentModal, setShowInstallmentModal] = useState(false);

  useEffect(() => {
    async function loadData() {
      setLoading(true);
      const data = await fetchProjects();
      setProjects(data);
      if (data.length > 0) {
        setSelectedProject(data[0]);
        const report = await analyzeInflationHedging(data[0].id);
        setHedgingReport(report);
      }
      setLoading(false);
    }
    loadData();
  }, []);

  const handleSelectProject = async (project: CommerceProject) => {
    setSelectedProject(project);
    const report = await analyzeInflationHedging(project.id);
    setHedgingReport(report);
  };

  const handleOpenInstallments = async (amountTomans: number) => {
    const sim = await simulateInstallments(amountTomans);
    setInstallmentSim(sim);
    setShowInstallmentModal(true);
  };

  if (loading) {
    return (
      <div className="min-h-screen py-16 flex items-center justify-center">
        <div className="text-center space-y-3">
          <div className="w-8 h-8 border-2 border-brand-500 border-t-transparent rounded-full animate-spin mx-auto" />
          <p className="text-slate-400 text-sm">در حال بارگذاری هاب مدیریت پروژه‌های خرید...</p>
        </div>
      </div>
    );
  }

  return (
    <div className="min-h-screen py-10 space-y-8">
      {/* Header Banner */}
      <div className="relative overflow-hidden rounded-2xl bg-gradient-to-r from-navy-900 via-navy-800 to-slate-900 border border-slate-800 p-8">
        <div className="relative z-10 space-y-3">
          <div className="inline-flex items-center gap-2 px-3 py-1 rounded-full text-xs font-semibold bg-brand-500/10 text-brand-400 border border-brand-500/20">
            <FolderKanban className="w-3.5 h-3.5" />
            فاز ۲: Project Commerce در اقتصاد تورمی
          </div>
          <h1 className="text-2xl sm:text-3xl font-black text-white">
            پروژه‌های خرید یکپارچه (نه تک‌سفارش‌های پراکنده)
          </h1>
          <p className="text-slate-300 text-sm sm:text-base max-w-3xl leading-relaxed">
            در بازار ایران خریدهای بزرگ (جهیزیه، سیسمونی، تجهیز دفتر کار) به‌صورت یکباره انجام نمی‌شوند. پلتفرم هوش تجارت، هر هدف خرید را به یک «پروژه چندمرحله‌ای» با رادار ریسک تورم و پیشنهاد خرید بهنگام تبدیل می‌کند.
          </p>
        </div>
      </div>

      {/* Main Grid: Projects List + Selected Project Details */}
      <div className="grid grid-cols-1 lg:grid-cols-12 gap-8">
        {/* Left Column: Project Selector */}
        <div className="lg:col-span-4 space-y-4">
          <div className="flex items-center justify-between">
            <h2 className="text-base font-bold text-white flex items-center gap-2">
              <FolderKanban className="w-4 h-4 text-brand-400" />
              پروژه‌های جاری کاربر
            </h2>
            <button className="text-xs bg-brand-600 hover:bg-brand-500 text-navy-950 font-bold px-3 py-1.5 rounded-lg flex items-center gap-1 transition">
              <Plus className="w-3.5 h-3.5" />
              پروژه جدید
            </button>
          </div>

          <div className="space-y-3">
            {projects.map((p) => {
              const isSelected = selectedProject?.id === p.id;
              return (
                <div
                  key={p.id}
                  onClick={() => handleSelectProject(p)}
                  className={`p-4 rounded-xl border cursor-pointer transition ${
                    isSelected
                      ? "bg-navy-900/90 border-brand-500/50 shadow-lg shadow-brand-500/10"
                      : "bg-navy-950/40 border-slate-800 hover:border-slate-700 hover:bg-navy-900/40"
                  }`}
                >
                  <div className="flex items-start justify-between gap-2 mb-2">
                    <h3 className="text-sm font-bold text-white">{p.title}</h3>
                    <span className="text-[11px] px-2 py-0.5 rounded bg-slate-800 text-slate-300 border border-slate-700">
                      {p.status}
                    </span>
                  </div>
                  <p className="text-xs text-slate-400 line-clamp-2 mb-3 leading-relaxed">
                    {p.description}
                  </p>
                  <div className="space-y-1.5">
                    <div className="flex justify-between text-xs text-slate-300">
                      <span>پیشرفت پروژه</span>
                      <span className="font-semibold text-brand-400">{p.completion_percentage}%</span>
                    </div>
                    <div className="w-full bg-slate-800 rounded-full h-1.5 overflow-hidden">
                      <div
                        className="bg-brand-500 h-1.5 rounded-full transition-all duration-500"
                        style={{ width: `${p.completion_percentage}%` }}
                      />
                    </div>
                  </div>
                  <div className="mt-3 pt-2 border-t border-slate-800/80 flex items-center justify-between text-[11px] text-slate-400">
                    <span>بودجه مصوب:</span>
                    <span className="font-semibold text-white">
                      {p.total_target_budget.amount_in_tomans.toLocaleString("fa-IR")} تومان
                    </span>
                  </div>
                </div>
              );
            })}
          </div>
        </div>

        {/* Right Column: Active Project Details & Inflation Risk Analyzer */}
        <div className="lg:col-span-8 space-y-6">
          {selectedProject && (
            <>
              {/* Project Overview Card */}
              <div className="p-6 rounded-2xl bg-navy-900/60 border border-slate-800 space-y-6">
                <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-4">
                  <div>
                    <h2 className="text-xl font-black text-white">{selectedProject.title}</h2>
                    <p className="text-xs text-slate-400 mt-1">{selectedProject.description}</p>
                  </div>
                  <button
                    onClick={() => handleOpenInstallments(selectedProject.total_target_budget.amount_in_tomans)}
                    className="self-start sm:self-auto px-4 py-2 bg-gradient-to-r from-emerald-500 to-teal-500 hover:from-emerald-400 hover:to-teal-400 text-navy-950 font-bold text-xs rounded-xl flex items-center gap-1.5 shadow-md shadow-emerald-500/20 transition"
                  >
                    <Calculator className="w-4 h-4" />
                    شبیه‌ساز اقساط غیرانحصاری
                  </button>
                </div>

                {/* Metrics bar */}
                <div className="grid grid-cols-2 sm:grid-cols-4 gap-3 pt-2">
                  <div className="p-3 rounded-xl bg-navy-950/70 border border-slate-800/80">
                    <span className="text-[11px] text-slate-400 block mb-1">بودجه هدف کل</span>
                    <span className="text-sm font-bold text-white">
                      {selectedProject.total_target_budget.amount_in_tomans.toLocaleString("fa-IR")}
                    </span>
                    <span className="text-[10px] text-slate-500 mr-1">تومان</span>
                  </div>
                  <div className="p-3 rounded-xl bg-navy-950/70 border border-slate-800/80">
                    <span className="text-[11px] text-slate-400 block mb-1">خریداری شده</span>
                    <span className="text-sm font-bold text-emerald-400">
                      {selectedProject.spent_budget.amount_in_tomans.toLocaleString("fa-IR")}
                    </span>
                    <span className="text-[10px] text-slate-500 mr-1">تومان</span>
                  </div>
                  <div className="p-3 rounded-xl bg-navy-950/70 border border-slate-800/80">
                    <span className="text-[11px] text-slate-400 block mb-1">باقی‌مانده اعتبار</span>
                    <span className="text-sm font-bold text-brand-400">
                      {(selectedProject.total_target_budget.amount_in_tomans - selectedProject.spent_budget.amount_in_tomans).toLocaleString("fa-IR")}
                    </span>
                    <span className="text-[10px] text-slate-500 mr-1">تومان</span>
                  </div>
                  <div className="p-3 rounded-xl bg-navy-950/70 border border-slate-800/80">
                    <span className="text-[11px] text-slate-400 block mb-1">تعداد مراحل پروژه</span>
                    <span className="text-sm font-bold text-blue-400">
                      {selectedProject.stages.length} مرحله
                    </span>
                  </div>
                </div>

                {/* Inflation Hedging Alert Box */}
                {hedgingReport && (
                  <div className="p-4 rounded-xl bg-gradient-to-r from-amber-950/40 via-navy-900 to-amber-950/20 border border-amber-500/30 space-y-3">
                    <div className="flex items-start gap-3">
                      <div className="p-2 rounded-lg bg-amber-500/10 text-amber-400 border border-amber-500/20 shrink-0">
                        <TrendingUp className="w-5 h-5" />
                      </div>
                      <div className="space-y-1">
                        <h4 className="text-sm font-bold text-amber-200 flex items-center gap-2">
                          رادار ریسک تورم و پیشنهاد خرید بهنگام (Hedging Advisor)
                          <span className="text-[10px] px-2 py-0.5 rounded-full bg-amber-500/20 text-amber-300 font-normal">
                            {hedgingReport.high_risk_items_count} قلم حساس به ارز
                          </span>
                        </h4>
                        <p className="text-xs text-slate-300 leading-relaxed">
                          {hedgingReport.strategic_advice}
                        </p>
                      </div>
                    </div>
                    {hedgingReport.recommended_urgent_acquisitions.length > 0 && (
                      <div className="pt-2 border-t border-amber-500/20">
                        <span className="text-[11px] font-semibold text-amber-300 block mb-1.5">
                          اقلام دارای اولویت اقدام فوری در این ماه:
                        </span>
                        <ul className="text-xs text-slate-300 space-y-1">
                          {hedgingReport.recommended_urgent_acquisitions.map((rec, i) => (
                            <li key={i} className="flex items-center gap-1.5">
                              <span className="w-1.5 h-1.5 rounded-full bg-amber-400" />
                              <span>{rec}</span>
                            </li>
                          ))}
                        </ul>
                      </div>
                    )}
                  </div>
                )}
              </div>

              {/* Stages & Milestones Accordion */}
              <div className="space-y-4">
                <h3 className="text-base font-bold text-white flex items-center gap-2">
                  <Clock className="w-4 h-4 text-emerald-400" />
                  مراحل و نیازمندی‌های تدوین‌شده پروژه
                </h3>

                {selectedProject.stages.map((stage) => (
                  <div key={stage.id} className="p-5 rounded-xl bg-navy-900/40 border border-slate-800 space-y-4">
                    <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-2 border-b border-slate-800 pb-3">
                      <div>
                        <span className="text-[11px] text-brand-400 font-bold block">مرحله {stage.stage_order}</span>
                        <h4 className="text-sm font-bold text-white">{stage.title}</h4>
                      </div>
                      <div className="flex items-center gap-3 text-xs text-slate-400">
                        <span>افق زمانی: {stage.target_completion_days} روز</span>
                        <span>•</span>
                        <span className="text-slate-200 font-semibold">
                          بودجه فاز: {stage.allocated_budget.amount_in_tomans.toLocaleString("fa-IR")} تومان
                        </span>
                      </div>
                    </div>

                    {/* Stage Items */}
                    <div className="space-y-2.5">
                      {stage.items.map((item) => (
                        <div
                          key={item.id}
                          className="p-3.5 rounded-lg bg-navy-950/60 border border-slate-800/80 flex flex-col sm:flex-row sm:items-center justify-between gap-3"
                        >
                          <div className="space-y-1">
                            <div className="flex items-center gap-2">
                              {item.is_purchased ? (
                                <CheckCircle2 className="w-4 h-4 text-emerald-400 shrink-0" />
                              ) : (
                                <div className="w-4 h-4 rounded-full border border-slate-600 shrink-0" />
                              )}
                              <span className={`text-sm font-semibold ${item.is_purchased ? "text-slate-400 line-through" : "text-white"}`}>
                                {item.name}
                              </span>
                              {item.inflation_risk === "HIGH" && (
                                <span className="text-[10px] px-1.5 py-0.5 rounded bg-red-500/10 text-red-400 border border-red-500/20 font-medium">
                                  ریسک تورم بالا
                                </span>
                              )}
                            </div>
                            <p className="text-xs text-slate-400 pr-6">{item.description}</p>
                            <p className="text-[11px] text-brand-400/90 pr-6">{item.purchase_priority_reason}</p>
                          </div>

                          <div className="flex sm:flex-col items-center sm:items-end justify-between shrink-0 pr-6 sm:pr-0">
                            <span className="text-xs font-bold text-white">
                              {item.estimated_cost.amount_in_tomans.toLocaleString("fa-IR")} تومان
                            </span>
                            {!item.is_purchased && (
                              <button className="text-[11px] text-emerald-400 hover:text-emerald-300 font-medium mt-1">
                                جستجوی بسته پیشنهادی
                              </button>
                            )}
                          </div>
                        </div>
                      ))}
                    </div>
                  </div>
                ))}
              </div>
            </>
          )}
        </div>
      </div>

      {/* Installment Simulation Modal */}
      {showInstallmentModal && installmentSim && (
        <div className="fixed inset-0 z-50 flex items-center justify-center p-4 bg-navy-950/80 backdrop-blur-sm animate-in fade-in duration-200">
          <div className="bg-navy-900 border border-slate-800 rounded-2xl max-w-2xl w-full p-6 space-y-6 shadow-2xl relative max-h-[90vh] overflow-y-auto">
            <div className="flex items-start justify-between border-b border-slate-800 pb-4">
              <div>
                <h3 className="text-lg font-bold text-white flex items-center gap-2">
                  <Calculator className="w-5 h-5 text-emerald-400" />
                  شبیه‌ساز خرید اقساطی مستقل و شفاف
                </h3>
                <p className="text-xs text-slate-400 mt-1">
                  مستقل از شرکت‌های انحصاری لندتک؛ بدون سود مرکب و کارمزد پنهان
                </p>
              </div>
              <button
                onClick={() => setShowInstallmentModal(false)}
                className="text-slate-400 hover:text-white p-1 rounded-lg"
              >
                ✕
              </button>
            </div>

            <div className="p-3 rounded-xl bg-emerald-500/10 border border-emerald-500/20 text-xs text-emerald-300 leading-relaxed">
              {installmentSim.anti_usury_guarantee}
            </div>

            <div className="space-y-3">
              <h4 className="text-xs font-bold text-slate-300">پلن‌های منعطف پرداخت بر پایه چک صیادی و سفته الکترونیک:</h4>
              <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
                {installmentSim.tiers.map((tier) => (
                  <div key={tier.tenure_months} className="p-4 rounded-xl bg-navy-950/70 border border-slate-800 space-y-3">
                    <div className="flex justify-between items-center">
                      <span className="text-sm font-bold text-white">{tier.tenure_months} ماهه</span>
                      <span className="text-[11px] px-2 py-0.5 rounded bg-slate-800 text-brand-400 font-semibold">
                        کارمزد: {tier.platform_service_fee_pct}٪
                      </span>
                    </div>

                    <div className="space-y-1.5 text-xs">
                      <div className="flex justify-between text-slate-400">
                        <span>پیش‌پرداخت ({tier.down_payment_percentage}٪):</span>
                        <span className="text-slate-200 font-semibold">
                          {tier.down_payment_amount.amount_in_tomans.toLocaleString("fa-IR")} تومان
                        </span>
                      </div>
                      <div className="flex justify-between text-slate-400">
                        <span>قسط ماهیانه:</span>
                        <span className="text-emerald-400 font-bold">
                          {tier.monthly_installment_amount.amount_in_tomans.toLocaleString("fa-IR")} تومان
                        </span>
                      </div>
                      <div className="flex justify-between text-slate-400 border-t border-slate-800 pt-1.5">
                        <span>کل بازپرداخت:</span>
                        <span className="text-white font-semibold">
                          {tier.total_repayable_amount.amount_in_tomans.toLocaleString("fa-IR")} تومان
                        </span>
                      </div>
                    </div>

                    <div className="pt-2 text-[11px] text-slate-400 border-t border-slate-800/80">
                      <span className="block text-slate-500">ضمانت مورد نیاز:</span>
                      <span className="text-slate-300 font-medium">{tier.collateral_type}</span>
                    </div>
                  </div>
                ))}
              </div>
            </div>

            <div className="pt-4 border-t border-slate-800 flex justify-end gap-3">
              <button
                onClick={() => setShowInstallmentModal(false)}
                className="px-4 py-2 rounded-xl text-xs font-semibold bg-slate-800 text-slate-300 hover:text-white"
              >
                بستن
              </button>
              <button
                onClick={() => {
                  alert("درخواست فعال‌سازی تأمین مالی اقساطی برای این پروژه ثبت شد و جهت استعلام اعتباری ارسال گردید.");
                  setShowInstallmentModal(false);
                }}
                className="px-5 py-2 rounded-xl text-xs font-bold bg-brand-600 hover:bg-brand-500 text-navy-950 transition"
              >
                تأیید و درخواست اعتبار
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
