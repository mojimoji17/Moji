"use client";

import Link from "next/link";
import { useEffect, useState } from "react";
import { LogIn, UserRound } from "lucide-react";
import { getSession, UserProfile } from "@/lib/auth";

export default function AuthStatus() {
  const [user, setUser] = useState<UserProfile | null | undefined>(undefined);

  useEffect(() => {
    getSession().then(setUser);
  }, []);

  if (user === undefined) return <span className="w-20 h-8 rounded-lg bg-slate-800/60 animate-pulse" aria-hidden />;

  if (!user) {
    return (
      <Link
        href="/login"
        className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-bold bg-emerald-600 hover:bg-emerald-500 text-white transition"
      >
        <LogIn className="w-4 h-4" />
        ورود / ثبت‌نام
      </Link>
    );
  }

  return (
    <Link
      href="/account"
      className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-semibold bg-slate-800 hover:bg-slate-700 text-slate-100 border border-slate-700 transition"
    >
      <UserRound className="w-4 h-4 text-emerald-400" />
      <span dir="ltr">{user.display_name ?? user.phone}</span>
    </Link>
  );
}
