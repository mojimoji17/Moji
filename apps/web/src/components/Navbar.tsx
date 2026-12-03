import Link from "next/link";
import { ShieldCheck, Compass, FolderKanban, UploadCloud, Sparkles } from "lucide-react";

export default function Navbar() {
  return (
    <header className="sticky top-0 z-50 backdrop-blur-md bg-navy-950/80 border-b border-slate-800">
      <div className="max-w-7xl mx-auto px-4 sm:px-6 lg:px-8 h-16 flex items-center justify-between">
        <Link href="/" className="flex items-center gap-3">
          <div className="w-10 h-10 rounded-xl bg-gradient-to-tr from-brand-600 to-emerald-400 flex items-center justify-center text-navy-950 font-bold shadow-lg shadow-brand-500/20">
            <Sparkles className="w-6 h-6 text-slate-950" />
          </div>
          <div>
            <span className="text-xl font-extrabold tracking-tight text-white">Moji Commerce OS</span>
            <span className="block text-xs text-brand-500 font-medium">پلتفرم هوش تصمیم‌گیری و پروژه‌های خرید</span>
          </div>
        </Link>

        <nav className="hidden md:flex items-center gap-6 text-sm font-medium text-slate-300">
          <Link href="/" className="hover:text-white transition flex items-center gap-1.5">
            <Compass className="w-4 h-4 text-emerald-400" />
            <span>موتور تصمیم</span>
          </Link>
          <Link href="/projects" className="hover:text-white transition flex items-center gap-1.5">
            <FolderKanban className="w-4 h-4 text-brand-400" />
            <span className="font-semibold text-white">پروژه‌های خرید (فاز ۲)</span>
          </Link>
          <Link href="/seller/ingest" className="hover:text-white transition flex items-center gap-1.5">
            <UploadCloud className="w-4 h-4 text-purple-400" />
            <span>نرمال‌ساز فروشنده</span>
          </Link>
          <Link href="/trust" className="hover:text-white transition flex items-center gap-1.5">
            <ShieldCheck className="w-4 h-4 text-blue-400" />
            <span>شاخص اعتماد</span>
          </Link>
        </nav>

        <div className="flex items-center gap-2">
          <span className="inline-flex items-center px-2.5 py-1 rounded-full text-xs font-semibold bg-emerald-500/10 text-emerald-400 border border-emerald-500/20">
            فاز ۲: Project Commerce
          </span>
        </div>
      </div>
    </header>
  );
}
