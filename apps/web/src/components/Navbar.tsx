import Link from "next/link";
import { ShieldCheck, Compass, WalletCards, Sparkles } from "lucide-react";

export default function Navbar() {
  return (
    <header className="sticky top-0 z-50 backdrop-blur-md bg-navy-950/80 border-b border-slate-800">
      <div className="max-w-7xl mx-auto px-4 sm:px-6 lg:px-8 h-16 flex items-center justify-between">
        <div className="flex items-center gap-3">
          <div className="w-10 h-10 rounded-xl bg-gradient-to-tr from-brand-600 to-emerald-400 flex items-center justify-center text-navy-950 font-bold shadow-lg shadow-brand-500/20">
            <Sparkles className="w-6 h-6 text-slate-950" />
          </div>
          <div>
            <span className="text-xl font-extrabold tracking-tight text-white">Moji Commerce OS</span>
            <span className="block text-xs text-brand-500 font-medium">پلتفرم هوش تصمیم‌گیری خرید ایران</span>
          </div>
        </div>

        <nav className="hidden md:flex items-center gap-8 text-sm font-medium text-slate-300">
          <Link href="/" className="hover:text-white transition flex items-center gap-1.5">
            <Compass className="w-4 h-4 text-emerald-400" />
            <span>موتور تصمیم (Decision)</span>
          </Link>
          <Link href="/trust" className="hover:text-white transition flex items-center gap-1.5">
            <ShieldCheck className="w-4 h-4 text-blue-400" />
            <span>شاخص اعتماد فروشندگان (Trust)</span>
          </Link>
          <Link href="/decision" className="hover:text-white transition flex items-center gap-1.5">
            <WalletCards className="w-4 h-4 text-amber-400" />
            <span>بهینه‌ساز بودجه تورمی (Budget)</span>
          </Link>
        </nav>

        <div className="flex items-center gap-3">
          <span className="inline-flex items-center px-2.5 py-1 rounded-full text-xs font-semibold bg-emerald-500/10 text-emerald-400 border border-emerald-500/20">
            فاز ۱: Decision Commerce
          </span>
        </div>
      </div>
    </header>
  );
}
