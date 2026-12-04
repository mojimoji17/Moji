import "server-only";
import { cookies } from "next/headers";
import { NextRequest, NextResponse } from "next/server";

/**
 * Backend-for-Frontend session handling.
 * Tokens never reach browser JavaScript: they live in httpOnly, SameSite=Lax cookies set by these route handlers,
 * and the BFF attaches the access token when it forwards calls to the Rust API.
 */
export const API_URL = process.env.API_URL || process.env.NEXT_PUBLIC_API_URL || "http://localhost:8080";
const SECURE = process.env.NODE_ENV === "production";
export const ACCESS_COOKIE = SECURE ? "__Host-cos_at" : "cos_at";
export const REFRESH_COOKIE = SECURE ? "__Host-cos_rt" : "cos_rt";

export type TokenResponse = {
  access_token: string;
  expires_in: number;
  refresh_token: string;
  refresh_expires_in: number;
  user: unknown;
};

export function setSessionCookies(res: NextResponse, t: TokenResponse) {
  const base = { httpOnly: true, secure: SECURE, sameSite: "lax" as const, path: "/" };
  res.cookies.set(ACCESS_COOKIE, t.access_token, { ...base, maxAge: t.expires_in });
  res.cookies.set(REFRESH_COOKIE, t.refresh_token, { ...base, maxAge: t.refresh_expires_in });
}

export function clearSessionCookies(res: NextResponse) {
  const base = { httpOnly: true, secure: SECURE, sameSite: "lax" as const, path: "/", maxAge: 0 };
  res.cookies.set(ACCESS_COOKIE, "", base);
  res.cookies.set(REFRESH_COOKIE, "", base);
}

/** CSRF defence for cookie-authenticated mutations: the Origin must be this site. */
export function isSameOrigin(req: NextRequest): boolean {
  if (["GET", "HEAD", "OPTIONS"].includes(req.method)) return true;
  const origin = req.headers.get("origin");
  if (!origin) return false;
  const host = req.headers.get("x-forwarded-host") ?? req.headers.get("host");
  try {
    return new URL(origin).host === host;
  } catch {
    return false;
  }
}

export function forbiddenOrigin() {
  return problem(403, "درخواست از مبدأ نامعتبر رسید");
}

export function problem(status: number, detail: string) {
  return NextResponse.json(
    { type: "https://commerce-os.ir/problems/bff", status, title: "Request rejected", detail },
    { status, headers: { "content-type": "application/problem+json" } }
  );
}

/** Calls the identity API and relays its JSON body and status. */
export async function callApi(path: string, init: RequestInit & { bearer?: string } = {}) {
  const headers = new Headers(init.headers);
  headers.set("content-type", "application/json");
  if (init.bearer) headers.set("authorization", `Bearer ${init.bearer}`);
  return fetch(`${API_URL}${path}`, { ...init, headers, cache: "no-store" });
}

// Single-flight refresh per Node process: requests that overlap while a rotation is in flight share its result.
// Nothing is cached after it settles (a cached result could outlive a logout); requests racing just after a
// rotation are covered by the API's short reuse-grace window instead.
const inflight = new Map<string, Promise<TokenResponse | null>>();

export function refreshTokens(refreshToken: string): Promise<TokenResponse | null> {
  const existing = inflight.get(refreshToken);
  if (existing) return existing;
  const p = (async () => {
    const res = await callApi("/api/v1/identity/token/refresh", {
      method: "POST",
      body: JSON.stringify({ refresh_token: refreshToken }),
    });
    return res.ok ? ((await res.json()) as TokenResponse) : null;
  })().finally(() => inflight.delete(refreshToken));
  inflight.set(refreshToken, p);
  return p;
}

export function readSession() {
  const jar = cookies();
  return { access: jar.get(ACCESS_COOKIE)?.value, refresh: jar.get(REFRESH_COOKIE)?.value };
}
