import "server-only";
import { NextRequest, NextResponse } from "next/server";
import { callApi, clearSessionCookies, forbiddenOrigin, isSameOrigin, setSessionCookies, TokenResponse } from "./session";

/** Relays an anonymous identity call (OTP start, passkey options) to the API. */
export async function relayPublic(req: NextRequest, path: string) {
  if (!isSameOrigin(req)) return forbiddenOrigin();
  const res = await callApi(path, { method: "POST", body: await req.text() });
  return new NextResponse(await res.text(), {
    status: res.status,
    headers: { "content-type": res.headers.get("content-type") ?? "application/json", "cache-control": "no-store" },
  });
}

/** Relays a login call; on success stores tokens in cookies and returns only the user profile to the browser. */
export async function relayLogin(req: NextRequest, path: string) {
  if (!isSameOrigin(req)) return forbiddenOrigin();
  const res = await callApi(path, { method: "POST", body: await req.text() });
  const body = await res.json().catch(() => null);
  if (!res.ok) return NextResponse.json(body, { status: res.status, headers: { "cache-control": "no-store" } });
  const tokens = body as TokenResponse;
  const out = NextResponse.json({ user: tokens.user }, { headers: { "cache-control": "no-store" } });
  setSessionCookies(out, tokens);
  return out;
}

export { clearSessionCookies };
