import { NextRequest, NextResponse } from "next/server";
import { callApi, clearSessionCookies, forbiddenOrigin, isSameOrigin, readSession } from "@/lib/server/session";

export async function POST(req: NextRequest) {
  if (!isSameOrigin(req)) return forbiddenOrigin();
  const { refresh } = readSession();
  if (refresh) {
    await callApi("/api/v1/identity/logout", { method: "POST", body: JSON.stringify({ refresh_token: refresh }) }).catch(() => null);
  }
  const res = new NextResponse(null, { status: 204 });
  clearSessionCookies(res);
  return res;
}
