import { NextRequest } from "next/server";
import { relayPublic } from "@/lib/server/relay";

export async function POST(req: NextRequest) {
  return relayPublic(req, "/api/v1/identity/passkeys/authentication/options");
}
