"use client";

import React, { useState } from "react";
import { parseNaturalIntent } from "../lib/api";
import { StructuredIntent } from "../lib/types";

interface AIIntentInputProps {
  onIntentResolved: (intent: StructuredIntent) => void;
  isLoading: boolean;
}

const PRESET_INTENTS = [
  {
    title: "دانشجو (سناریوی پایه)",
    text: "دانشجو هستم. بودجه ۲۰ میلیون. دوربین مهم نیست. باتری مهم است.",
  },
  {
    title: "خرید جهیزیه هدفمند",
    text: "برای جهیزیه دنبال وسایل اساسی آشپزخانه هستم. بودجه ۵۰ میلیون، اصالت قطعات و ضمانت شرکتی اولویت اصلیه.",
  },
  {
    title: "لپ‌تاپ مهندسی و کدنویسی",
    text: "برنامه‌نویس هستم، بودجه ۳۰ میلیون، رم و پردازنده برام حیاتیه، وزن و رنگ مهم نیست.",
  },
];

export function AIIntentInput({ onIntentResolved, isLoading }: AIIntentInputProps) {
  const [prompt, setPrompt] = useState("دانشجو هستم. بودجه ۲۰ میلیون. دوربین مهم نیست. باتری مهم است.");
  const [analyzing, setAnalyzing] = useState(false);
  const [lastIntent, setLastIntent] = useState<StructuredIntent | null>(null);

  const handleAnalyze = async (textToAnalyze?: string) => {
    const text = textToAnalyze || prompt;
    if (!text.trim()) return;

    setAnalyzing(true);
    try {
      const structured = await parseNaturalIntent(text);
      setLastIntent(structured);
      onIntentResolved(structured);
    } finally {
      setAnalyzing(false);
    }
  };

  return (
    <div className="bg-slate-900 border border-indigo-500/30 rounded-2xl p-6 shadow-2xl relative overflow-hidden">
      <div className="absolute top-0 right-0 w-64 h-64 bg-indigo-500/10 rounded-full blur-3xl -z-0 pointer-events-none" />

      <div className="flex items-center gap-3 mb-4">
        <span className="inline-flex items-center justify-center w-8 h-8 rounded-lg bg-indigo-600/30 border border-indigo-400 text-indigo-300 font-bold text-sm">
          AI
        </span>
        <div>
          <h3 className="text-lg font-bold text-white">موتور درک نیت و زمینه (AI Intent Orchestrator)</h3>
          <p className="text-xs text-slate-400">به جای نام کالا یا جستجوی سنتی، نیاز و محدودیت‌های واقعی خود را به فارسی بنویسید</p>
        </div>
      </div>

      <div className="flex flex-col md:flex-row gap-3">
        <div className="flex-1 relative">
          <textarea
            rows={2}
            value={prompt}
            onChange={(e) => setPrompt(e.target.value)}
            placeholder="مثال: دانشجو هستم، بودجه ۲۰ میلیون، دوربین مهم نیست، باتری برام حیاتیه..."
            className="w-full bg-slate-950/80 border border-slate-700 focus:border-indigo-500 rounded-xl px-4 py-3 text-slate-100 placeholder-slate-500 text-sm focus:outline-none focus:ring-1 focus:ring-indigo-500"
          />
        </div>
        <button
          onClick={() => handleAnalyze()}
          disabled={analyzing || isLoading}
          className="self-stretch md:self-auto px-6 py-3 bg-gradient-to-r from-indigo-600 to-emerald-600 hover:from-indigo-500 hover:to-emerald-500 text-white font-medium rounded-xl text-sm transition-all duration-200 flex items-center justify-center gap-2 shadow-lg shadow-indigo-600/20 disabled:opacity-50"
        >
          {analyzing ? (
            <>
              <span className="w-4 h-4 border-2 border-white/30 border-t-white rounded-full animate-spin" />
              <span>تحلیل نیت...</span>
            </>
          ) : (
            <>
              <span>تحلیل و تصمیم‌گیری</span>
              <span>←</span>
            </>
          )}
        </button>
      </div>

      {/* Preset suggestions */}
      <div className="mt-4 pt-4 border-t border-slate-800/80 flex flex-wrap items-center gap-2">
        <span className="text-xs text-slate-400">سناریوهای آماده:</span>
        {PRESET_INTENTS.map((preset, i) => (
          <button
            key={i}
            onClick={() => {
              setPrompt(preset.text);
              handleAnalyze(preset.text);
            }}
            className="text-xs bg-slate-800 hover:bg-slate-700 text-slate-300 hover:text-white px-3 py-1.5 rounded-lg border border-slate-700/60 transition-colors"
          >
            {preset.title}
          </button>
        ))}
      </div>

      {/* Structured Extraction Matrix */}
      {lastIntent && (
        <div className="mt-5 p-4 rounded-xl bg-slate-950/90 border border-slate-800">
          <div className="flex items-center justify-between mb-3 text-xs text-slate-400">
            <span className="font-semibold text-slate-300">ماتریس استخراج‌شده از کلام کاربر:</span>
            <span className="font-mono text-emerald-400">استراتژی: {lastIntent.recommended_search_strategy}</span>
          </div>

          <div className="grid grid-cols-1 md:grid-cols-3 gap-3 text-xs">
            <div className="bg-slate-900/90 p-2.5 rounded-lg border border-slate-800">
              <span className="text-slate-400 block mb-1">پرسونا و جایگاه کاربر:</span>
              <span className="font-medium text-indigo-300">{lastIntent.recognized_persona || "عمومی"}</span>
            </div>

            <div className="bg-slate-900/90 p-2.5 rounded-lg border border-slate-800">
              <span className="text-slate-400 block mb-1">سقف بودجه استخراج‌شده:</span>
              <span className="font-bold text-emerald-300 font-mono">
                {lastIntent.extracted_budget
                  ? lastIntent.extracted_budget.amount_in_tomans.toLocaleString("fa-IR") + " تومان"
                  : "تشخیص شناور"}
              </span>
            </div>

            <div className="bg-slate-900/90 p-2.5 rounded-lg border border-slate-800">
              <span className="text-slate-400 block mb-1">دسته نیاز پایه‌ای:</span>
              <span className="font-medium text-amber-300">{lastIntent.primary_need_category}</span>
            </div>
          </div>

          <div className="mt-3 flex flex-wrap gap-2 pt-2 border-t border-slate-800/60">
            {lastIntent.positive_priorities.map((pos, idx) => (
              <span
                key={idx}
                className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-md bg-emerald-950/80 border border-emerald-500/40 text-emerald-300 text-xs"
              >
                <span>✓ اولویت حیاتی:</span>
                <span className="font-medium">{pos.attribute}</span>
              </span>
            ))}
            {lastIntent.negative_priorities.map((neg, idx) => (
              <span
                key={idx}
                className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-md bg-rose-950/80 border border-rose-500/40 text-rose-300 text-xs"
              >
                <span>✕ حذف هزینه غیرضروری:</span>
                <span className="font-medium">{neg.attribute}</span>
              </span>
            ))}
          </div>
        </div>
      )}
    </div>
  );
}
