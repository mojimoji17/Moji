import type { Metadata } from "next";
import "@/styles/globals.css";
import Navbar from "@/components/Navbar";

export const metadata: Metadata = {
  title: "Moji Commerce OS - سیستم هوش تصمیم‌گیری خرید ایران",
  description: "نسل جدید پلتفرم تجارت هوشمند مبتنی بر نیاز و اعتماد، متناسب با رفتار خرید و اقتصاد ایران",
};

export default function RootLayout({
  children,
}: {
  children: React.ReactNode;
}) {
  return (
    <html lang="fa" dir="rtl">
      <body className="min-h-screen flex flex-col bg-[#0b0f19] text-slate-100 antialiased selection:bg-emerald-500 selection:text-navy-950">
        <Navbar />
        <main className="flex-1">{children}</main>
        <footer className="border-t border-slate-800/80 bg-navy-950 py-8 text-center text-xs text-slate-500">
          <div className="max-w-7xl mx-auto px-4 space-y-2">
            <p>معماری مبتنی بر استاندارد مهندسی حاکمیتی CEOS v3 - ما فروشگاه سنتی نیستیم، موتور تصمیم خرید هستیم.</p>
            <p className="text-slate-600">هسته‌های اختصاصی: Decision Engine • Trust Engine • Budget Engine</p>
          </div>
        </footer>
      </body>
    </html>
  );
}
