import { NextRequest } from "next/server";
import { relayLogin } from "@/lib/server/relay";

export async function POST(req: NextRequest) {
  return relayLogin(req, "/api/v1/identity/passkeys/authentication/verify");
}
