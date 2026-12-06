"use client";

import React, { useRef, useState } from "react";
import { ApiError, cancelOrder, initiatePayment, placeOrder } from "../lib/api";
import { BundleProposal, OrderCreationResult } from "../lib/types";

interface CheckoutModalProps {
  bundle: BundleProposal;
  isOpen: boolean;
  onClose: () => void;
}

export function CheckoutModal({ bundle, isOpen, onClose }: CheckoutModalProps) {
  const [phone, setPhone] = useState("");
  const [province, setProvince] = useState("");
  const [city, setCity] = useState("");
  const [address, setAddress] = useState("");
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [needsLogin, setNeedsLogin] = useState(false);
  const [orderResult, setOrderResult] = useState<OrderCreationResult | null>(null);
  const [cancelling, setCancelling] = useState(false);
  const [cancelError, setCancelError] = useState<string | null>(null);
  // One key per checkout attempt: retries after a network error reuse it, so the order is never duplicated.
  const idempotencyKey = useRef<string>(crypto.randomUUID());
  const paymentKey = useRef<string>(crypto.randomUUID());
  const [paying, setPaying] = useState(false);
  const [payError, setPayError] = useState<string | null>(null);

  if (!isOpen) return null;

  const handlePlaceOrder = async () => {
    setSubmitting(true);
    setError(null);
    setNeedsLogin(false);
    try {
      const res = await placeOrder(
        {
          lines: bundle.items.map((item) => ({ offer_id: item.item_id, quantity: 1 })),
          customer_phone: phone,
          shipping_province: province,
          shipping_city: city,
          delivery_address: address,
        },
        idempotencyKey.current
      );
      setOrderResult(res);
    } catch (e) {
      setError(e instanceof ApiError ? e.message : "ثبت سفارش ناموفق بود. دوباره تلاش کنید.");
      setNeedsLogin(e instanceof ApiError && e.status === 401);
    } finally {
      setSubmitting(false);
    }
  };

  const handleCancel = async () => {
    if (!orderResult) return;
    setCancelling(true);
    setCancelError(null);
    try {
      const order = await cancelOrder(orderResult.order.id);
      setOrderResult({ ...orderResult, order });
    } catch (e) {
      setCancelError(e instanceof ApiError ? e.message : "لغو سفارش ناموفق بود. دوباره تلاش کنید.");
    } finally {
      setCancelling(false);
    }
  };

  const handlePay = async () => {
    if (!orderResult) return;
    setPaying(true);
    setPayError(null);
    try {
      const session = await initiatePayment(orderResult.order.id, paymentKey.current);
      window.location.assign(session.redirect_url);
    } catch (e) {
      setPayError(e instanceof ApiError ? e.message : "اتصال به درگاه پرداخت ناموفق بود. دوباره تلاش کنید.");
      // A definitive refusal will not change on retry with the same key; a network error might.
      if (e instanceof ApiError && e.status !== 0) paymentKey.current = crypto.randomUUID();
      setPaying(false);
    }
  };

  const isCancelled = orderResult?.order.status === "CANCELLED";
  const isOpenOrder = orderResult?.order.status === "PRICE_LOCKED" || orderResult?.order.status === "PAYMENT_PENDING";

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center p-4 bg-slate-950/80 backdrop-blur-md">
      <div className="relative w-full max-w-xl bg-slate-900 border border-slate-700/80 rounded-2xl shadow-2xl p-6 text-slate-100 overflow-hidden">
        {/* Anti-Inflation Banner */}
        <div className="bg-gradient-to-r from-amber-600/30 via-emerald-600/30 to-indigo-600/30 border border-amber-500/40 rounded-xl p-3 mb-5 flex items-start gap-3">
          <span className="text-xl">🛡️</span>
          <div>
            <h4 className="text-sm font-bold text-amber-300">سپر قفل قیمت تورمی (۳۰ دقیقه تضمین قطعی)</h4>
            <p className="text-xs text-slate-300 mt-0.5">
              قیمت نهایی این بسته تا ۳۰ دقیقه آینده فریز شد. هرگونه جهش لحظه‌ای ارز یا افزایش قیمت توسط فروشندگان توسط پلتفرم جذب می‌شود.
            </p>
          </div>
        </div>

        {orderResult ? (
          <div className="space-y-4">
            {isCancelled ? (
              <div className="p-4 rounded-xl bg-slate-800/60 border border-slate-600 text-center">
                <h3 className="text-base font-bold text-slate-200 mb-1">سفارش لغو شد</h3>
                <p className="text-xs text-slate-400">کالاهای رزروشده دوباره برای فروش آزاد شدند.</p>
              </div>
            ) : (
              <div className="p-4 rounded-xl bg-emerald-950/60 border border-emerald-500/50 text-center">
                <span className="text-3xl block mb-2">✅</span>
                <h3 className="text-base font-bold text-emerald-300 mb-1">سفارش راه‌حل با موفقیت ثبت شد</h3>
                <p className="text-xs text-slate-300">{orderResult.order.price_lock.policy}</p>
                <p className="text-xs text-emerald-200/90 mt-2">
                  کالاها تا پایان مهلت قفل قیمت برای شما رزرو شده‌اند و به خریدار دیگری فروخته نمی‌شوند.
                </p>
              </div>
            )}

            <div className="bg-slate-950 p-4 rounded-xl border border-slate-800 space-y-2 text-xs">
              <div className="flex justify-between text-slate-400">
                <span>شماره سفارش:</span>
                <span className="font-mono text-indigo-400">{orderResult.order.id.slice(0, 8)}</span>
              </div>
              {orderResult.order.lines.map((line) => (
                <div key={line.line_no} className="flex justify-between text-slate-300">
                  <span>{line.title} × {line.quantity.toLocaleString("fa-IR")}</span>
                  <span>{line.line_total_tomans.toLocaleString("fa-IR")} تومان</span>
                </div>
              ))}
              <div className="flex justify-between text-slate-400">
                <span>{isCancelled ? "قفل قیمت (لغوشده) تا:" : "رزرو و قفل قیمت تا:"}</span>
                <span>{new Date(orderResult.order.price_lock.expires_at).toLocaleTimeString("fa-IR")}</span>
              </div>
              <div className="flex justify-between border-t border-slate-800 pt-2 font-bold">
                <span className="text-white">مبلغ نهایی پرداخت:</span>
                <span className="text-emerald-300 text-sm">
                  {orderResult.order.total_tomans.toLocaleString("fa-IR")} تومان
                </span>
              </div>
            </div>

            {isOpenOrder && (
              <button
                onClick={handlePay}
                disabled={paying}
                className="w-full py-3 bg-emerald-600 hover:bg-emerald-500 disabled:opacity-60 rounded-xl text-sm font-bold text-white transition-colors shadow-lg shadow-emerald-600/30"
              >
                {paying ? "در حال انتقال به درگاه بانک…" : `پرداخت آنلاین ${orderResult.order.total_tomans.toLocaleString("fa-IR")} تومان`}
              </button>
            )}

            {payError && (
              <div role="alert" className="p-3 rounded-lg bg-rose-950/60 border border-rose-500/50 text-xs text-rose-200">
                {payError}
              </div>
            )}

            {cancelError && (
              <div role="alert" className="p-3 rounded-lg bg-rose-950/60 border border-rose-500/50 text-xs text-rose-200">
                {cancelError}
              </div>
            )}

            <div className="flex justify-end gap-3 pt-3">
              {isOpenOrder && (
                <button
                  onClick={handleCancel}
                  disabled={cancelling}
                  className="w-full py-2.5 bg-rose-900/60 hover:bg-rose-800/70 disabled:opacity-60 rounded-xl text-xs font-semibold text-rose-100 transition-colors"
                >
                  {cancelling ? "در حال لغو…" : "لغو سفارش و آزادسازی رزرو"}
                </button>
              )}
              <button
                onClick={onClose}
                className="w-full py-2.5 bg-slate-800 hover:bg-slate-700 rounded-xl text-xs font-semibold text-slate-200 transition-colors"
              >
                بازگشت به داشبورد تصمیم
              </button>
            </div>
          </div>
        ) : (
          <div className="space-y-4">
            <div className="border-b border-slate-800 pb-3">
              <h3 className="text-base font-bold text-white mb-1">تأیید و صدور فاکتور نهایی راه‌حل</h3>
              <p className="text-xs text-slate-400">{bundle.title} — شامل {bundle.items.length} قلم هماهنگ‌شده</p>
            </div>

            {/* Landed Cost Breakdown */}
            <div className="bg-slate-950 p-3.5 rounded-xl border border-slate-800 space-y-2 text-xs">
              <div className="flex justify-between text-slate-400">
                <span>جمع قیمت ناخالص فروشندگان:</span>
                <span>{bundle.gross_price.amount_in_tomans.toLocaleString("fa-IR")} تومان</span>
              </div>
              <div className="flex justify-between text-emerald-400">
                <span>تخفیف هوشمند خرید یکپارچه (Synergy):</span>
                <span>- {bundle.synergy.bundle_discount.amount_in_tomans.toLocaleString("fa-IR")} تومان</span>
              </div>
              <div className="flex justify-between text-emerald-400">
                <span>صرفه‌جویی تجمیع ارسال مرسوله‌ها:</span>
                <span>- {bundle.synergy.combined_shipping_savings.amount_in_tomans.toLocaleString("fa-IR")} تومان</span>
              </div>
              <div className="flex justify-between text-slate-200 font-bold border-t border-slate-800 pt-2 text-sm">
                <span>هزینه تمام‌شده واقعی (Landed Cost):</span>
                <span className="text-emerald-400">
                  {bundle.net_landed_price.amount_in_tomans.toLocaleString("fa-IR")} تومان
                </span>
              </div>
            </div>

            {/* Form */}
            <div className="space-y-3 text-xs">
              <div>
                <label className="block text-slate-300 mb-1">شماره تماس (جهت اعتبارسنجی و ارسال پیامک):</label>
                <input
                  type="text"
                  value={phone}
                  inputMode="tel"
                  placeholder="09123456789"
                  onChange={(e) => setPhone(e.target.value)}
                  className="w-full bg-slate-950 border border-slate-700 rounded-lg px-3 py-2 text-slate-100 font-mono text-left text-xs focus:outline-none focus:border-indigo-500"
                />
              </div>

              <div className="grid grid-cols-2 gap-3">
                <div>
                  <label className="block text-slate-300 mb-1">استان:</label>
                  <input
                    type="text"
                    value={province}
                    onChange={(e) => setProvince(e.target.value)}
                    placeholder="تهران"
                    className="w-full bg-slate-950 border border-slate-700 rounded-lg px-3 py-2 text-slate-100 text-xs focus:outline-none focus:border-indigo-500"
                  />
                </div>
                <div>
                  <label className="block text-slate-300 mb-1">شهر:</label>
                  <input
                    type="text"
                    value={city}
                    onChange={(e) => setCity(e.target.value)}
                    placeholder="تهران"
                    className="w-full bg-slate-950 border border-slate-700 rounded-lg px-3 py-2 text-slate-100 text-xs focus:outline-none focus:border-indigo-500"
                  />
                </div>
              </div>

              <div>
                <label className="block text-slate-300 mb-1">آدرس دقیق تحویل بسته:</label>
                <input
                  type="text"
                  value={address}
                  onChange={(e) => setAddress(e.target.value)}
                  className="w-full bg-slate-950 border border-slate-700 rounded-lg px-3 py-2 text-slate-100 text-xs focus:outline-none focus:border-indigo-500"
                />
              </div>
            </div>

            {error && (
              <div role="alert" className="p-3 rounded-lg bg-rose-950/60 border border-rose-500/50 text-xs text-rose-200">
                {error}
                {needsLogin && (
                  <a
                    href={`/login?next=${encodeURIComponent(typeof window !== "undefined" ? window.location.pathname : "/")}`}
                    className="mr-2 font-bold text-emerald-300 underline underline-offset-4"
                  >
                    ورود / ثبت‌نام
                  </a>
                )}
              </div>
            )}

            <div className="flex justify-end gap-3 pt-3 border-t border-slate-800">
              <button
                onClick={onClose}
                className="px-4 py-2.5 bg-slate-800 hover:bg-slate-700 rounded-xl text-xs text-slate-300"
              >
                انصراف
              </button>
              <button
                onClick={handlePlaceOrder}
                disabled={submitting}
                className="flex-1 py-2.5 bg-emerald-600 hover:bg-emerald-500 disabled:opacity-50 text-white font-bold rounded-xl text-xs transition-colors flex items-center justify-center gap-2 shadow-lg shadow-emerald-600/30"
              >
                {submitting ? (
                  <>
                    <span className="w-3.5 h-3.5 border-2 border-white/30 border-t-white rounded-full animate-spin" />
                    <span>در حال ثبت سفارش...</span>
                  </>
                ) : (
                  <span>قفل قیمت و تأیید نهایی سفارش ←</span>
                )}
              </button>
            </div>
          </div>
        )}
      </div>
    </div>
  );
}
