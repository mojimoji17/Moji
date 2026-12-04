import { NextRequest, NextResponse } from "next/server";
import {
  API_URL,
  clearSessionCookies,
  forbiddenOrigin,
  isSameOrigin,
  problem,
  readSession,
  refreshTokens,
  setSessionCookies,
  TokenResponse,
} from "@/lib/server/session";

export const dynamic = "force-dynamic";

// Token-issuing endpoints are only reachable through /api/auth/*, so tokens never reach browser JS.
const BLOCKED = [
  /^api\/v1\/identity\/(otp|token|logout)(\/|$)/,
  /^api\/v1\/identity\/passkeys\/authentication(\/|$)/,
];
const FORWARD_HEADERS = ["content-type", "idempotency-key", "accept"];

async function forward(req: NextRequest, path: string, body: ArrayBuffer | undefined, access?: string) {
  const headers = new Headers();
  for (const h of FORWARD_HEADERS) {
    const v = req.headers.get(h);
    if (v) headers.set(h, v);
  }
  if (access) headers.set("authorization", `Bearer ${access}`);
  return fetch(`${API_URL}/${path}${req.nextUrl.search}`, { method: req.method, headers, body, cache: "no-store" });
}

async function handle(req: NextRequest, { params }: { params: { path: string[] } }) {
  const path = params.path.join("/");
  if (!path.startsWith("api/v1/") || BLOCKED.some((r) => r.test(path))) return problem(404, "مسیر یافت نشد");
  if (!isSameOrigin(req)) return forbiddenOrigin();

  const body = ["GET", "HEAD"].includes(req.method) ? undefined : await req.arrayBuffer();
  const { access, refresh } = readSession();
  let upstream = await forward(req, path, body, access);
  let rotated: TokenResponse | null = null;

  // Access token expired (or missing) but a refresh token exists: rotate once and retry.
  if (upstream.status === 401 && refresh) {
    rotated = await refreshTokens(refresh);
    if (rotated) upstream = await forward(req, path, body, rotated.access_token);
  }

  const headers = new Headers();
  for (const h of ["content-type", "idempotent-replayed", "retry-after", "cache-control"]) {
    const v = upstream.headers.get(h);
    if (v) headers.set(h, v);
  }
  const res = new NextResponse(upstream.status === 204 ? null : await upstream.arrayBuffer(), { status: upstream.status, headers });
  if (rotated) setSessionCookies(res, rotated);
  else if (upstream.status === 401 && refresh) clearSessionCookies(res);
  return res;
}

export { handle as GET, handle as POST, handle as PUT, handle as DELETE, handle as PATCH };
