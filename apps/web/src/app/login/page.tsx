import { Suspense } from "react";
import LoginForm from "./LoginForm";

export const metadata = { title: "ورود | Moji Commerce OS" };

export default function LoginPage() {
  return (
    <div className="min-h-[70vh] flex items-center justify-center px-4 py-16">
      <Suspense fallback={null}>
        <LoginForm />
      </Suspense>
    </div>
  );
}
