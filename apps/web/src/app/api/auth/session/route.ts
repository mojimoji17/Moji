import { NextResponse } from "next/server";
import { callApi, clearSessionCookies, readSession, refreshTokens, setSessionCookies } from "@/lib/server/session";

export const dynamic = "force-dynamic";

/** Returns the signed-in user (refreshing the access token if needed) or 401. */
export async function GET() {
  const { access, refresh } = readSession();
  if (access) {
    const res = await callApi("/api/v1/identity/me", { bearer: access });
    if (res.ok) return NextResponse.json({ user: await res.json() }, { headers: { "cache-control": "no-store" } });
  }
  if (refresh) {
    const tokens = await refreshTokens(refresh);
    if (tokens) {
      const out = NextResponse.json({ user: tokens.user }, { headers: { "cache-control": "no-store" } });
      setSessionCookies(out, tokens);
      return out;
    }
  }
  const out = NextResponse.json({ user: null }, { status: 401, headers: { "cache-control": "no-store" } });
  if (access || refresh) clearSessionCookies(out);
  return out;
}
