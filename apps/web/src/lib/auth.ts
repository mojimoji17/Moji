"use client";

import { browserSupportsWebAuthn, startAuthentication, startRegistration, WebAuthnAbortService } from "@simplewebauthn/browser";
import { z } from "zod";

export const RoleSchema = z.enum(["buyer", "seller", "admin"]);
export const UserProfileSchema = z.object({
  id: z.string(),
  phone: z.string(),
  display_name: z.string().nullable(),
  roles: z.array(RoleSchema),
  seller_ids: z.array(z.string()),
  created_at: z.string(),
});
export type UserProfile = z.infer<typeof UserProfileSchema>;

export const PasskeySchema = z.object({
  id: z.string(),
  name: z.string(),
  created_at: z.string(),
  last_used_at: z.string().nullable(),
});
export type PasskeySummary = z.infer<typeof PasskeySchema>;

export class AuthError extends Error {
  constructor(public status: number, message: string, public retryAfter?: number) {
    super(message);
    this.name = "AuthError";
  }
}

async function json(path: string, init?: RequestInit) {
  let res: Response;
  try {
    res = await fetch(path, {
      ...init,
      headers: { "content-type": "application/json", ...(init?.headers ?? {}) },
      credentials: "same-origin",
      cache: "no-store",
    });
  } catch {
    throw new AuthError(0, "ارتباط با سرور برقرار نشد. اتصال اینترنت را بررسی کنید.");
  }
  const body = res.status === 204 ? null : await res.json().catch(() => null);
  if (!res.ok) {
    const retry = Number(res.headers.get("retry-after") ?? "") || undefined;
    throw new AuthError(res.status, body?.detail ?? "درخواست ناموفق بود.", retry);
  }
  return body;
}

export const ChallengeSchema = z.object({
  challenge_id: z.string(),
  expires_in_seconds: z.number(),
  resend_after_seconds: z.number(),
});
export type OtpChallenge = z.infer<typeof ChallengeSchema>;

export async function startOtp(phone: string): Promise<OtpChallenge> {
  return ChallengeSchema.parse(await json("/api/auth/otp/start", { method: "POST", body: JSON.stringify({ phone }) }));
}

export async function verifyOtp(challengeId: string, phone: string, code: string): Promise<UserProfile> {
  const body = await json("/api/auth/otp/verify", {
    method: "POST",
    body: JSON.stringify({ challenge_id: challengeId, phone, code }),
  });
  return UserProfileSchema.parse(body.user);
}

export async function getSession(): Promise<UserProfile | null> {
  try {
    const body = await json("/api/auth/session");
    return UserProfileSchema.parse(body.user);
  } catch {
    return null;
  }
}

export async function logout(): Promise<void> {
  await json("/api/auth/logout", { method: "POST" });
}

export const passkeysSupported = () => typeof window !== "undefined" && browserSupportsWebAuthn();

/**
 * Passkey sign-in. With `autofill`, the browser offers saved passkeys in the phone field's suggestions
 * (conditional mediation); otherwise it opens the passkey picker immediately.
 */
export async function passkeyLogin(autofill = false): Promise<UserProfile> {
  const { ceremony_id, options } = await json("/api/auth/passkey/options", { method: "POST" });
  let credential;
  try {
    credential = await startAuthentication({ optionsJSON: options.publicKey, useBrowserAutofill: autofill });
  } catch (e) {
    throw new AuthError(0, (e as Error)?.name === "NotAllowedError" ? "ورود با کلید عبور لغو شد." : "ورود با کلید عبور ممکن نشد.");
  }
  const body = await json("/api/auth/passkey/verify", { method: "POST", body: JSON.stringify({ ceremony_id, credential }) });
  return UserProfileSchema.parse(body.user);
}

export function cancelPasskeyAutofill() {
  WebAuthnAbortService.cancelCeremony();
}

const IDENTITY = "/api/backend/api/v1/identity";

export async function registerPasskey(name: string): Promise<PasskeySummary> {
  const { ceremony_id, options } = await json(`${IDENTITY}/passkeys/registration/options`, { method: "POST" });
  let credential;
  try {
    credential = await startRegistration({ optionsJSON: options.publicKey });
  } catch (e) {
    const n = (e as Error)?.name;
    throw new AuthError(0, n === "InvalidStateError" ? "این دستگاه قبلاً به‌عنوان کلید عبور ثبت شده است." : "ثبت کلید عبور لغو شد یا ممکن نشد.");
  }
  return PasskeySchema.parse(
    await json(`${IDENTITY}/passkeys/registration/verify`, { method: "POST", body: JSON.stringify({ ceremony_id, name, credential }) })
  );
}

export async function listPasskeys(): Promise<PasskeySummary[]> {
  return z.array(PasskeySchema).parse(await json(`${IDENTITY}/passkeys`));
}

export async function deletePasskey(id: string): Promise<void> {
  await json(`${IDENTITY}/passkeys/${id}`, { method: "DELETE" });
}

export const ROLE_LABELS: Record<z.infer<typeof RoleSchema>, string> = {
  buyer: "خریدار",
  seller: "فروشنده",
  admin: "مدیر",
};
